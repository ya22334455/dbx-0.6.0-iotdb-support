use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::{Multipart, Path as AxumPath, State};
use axum::response::sse::{Event, Sse};
use axum::Json;
use dbx_core::sql;
use dbx_core::sql::{SqlFileProgress, SqlFileRequest, SqlFileStatus, SqlFileTextDecoder, SQL_FILE_PREVIEW_BYTE_LIMIT};
use dbx_core::sql_file_import::{
    attach_sql_file_statement_total, begin_sql_file_execution, count_sql_file_statements, execute_sql_file_chunk,
    finish_sql_file_execution, sql_file_error_progress, sql_file_parsing_options,
    sql_file_progress as build_sql_file_progress,
};
use futures::stream::Stream;
use serde::Deserialize;
use tokio::io::AsyncReadExt;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlFileExecuteWrapper {
    pub request: SqlFileRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelSqlFileRequest {
    pub execution_id: String,
}

pub async fn preview_sql_file(
    State(state): State<Arc<WebState>>,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, AppError> {
    let tmp_dir = state.data_dir.join("tmp");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| AppError(e.to_string()))?;

    if let Some(field) = multipart.next_field().await.map_err(|e| AppError(e.to_string()))? {
        let file_name = field.file_name().unwrap_or("upload.sql").to_string();
        let data = field.bytes().await.map_err(|e| AppError(e.to_string()))?;

        let file_path = safe_uploaded_sql_path(&tmp_dir, &file_name)?;
        std::fs::write(&file_path, &data).map_err(|e| AppError(e.to_string()))?;

        let size_bytes = data.len() as u64;
        let preview_len = data.len().min(SQL_FILE_PREVIEW_BYTE_LIMIT);
        let content = sql::decode_sql_file_prefix_bytes(&data[..preview_len]).map_err(AppError)?;
        let preview: String = content.chars().take(20_000).collect();

        return Ok(Json(serde_json::json!({
            "fileName": file_name,
            "filePath": file_path.to_string_lossy(),
            "sizeBytes": size_bytes,
            "preview": preview,
        })));
    }

    Err(AppError("No file uploaded".to_string()))
}

pub async fn execute_sql_file(
    State(state): State<Arc<WebState>>,
    Json(body): Json<SqlFileExecuteWrapper>,
) -> Result<Json<serde_json::Value>, AppError> {
    let req = body.request;
    let execution_id = req.execution_id.clone();
    let file_path = validated_uploaded_sql_path(&state.data_dir, &req.file_path)?;
    let token = CancellationToken::new();

    {
        let mut executions = state.sql_file_executions.write().await;
        if executions.contains_key(&execution_id) {
            return Err(AppError(format!("SQL file execution '{execution_id}' already exists")));
        }
        executions.insert(execution_id.clone(), token.clone());
    }
    let (tx, _) = tokio::sync::broadcast::channel::<String>(256);
    state.sse_channels.write().await.insert(execution_id.clone(), tx.clone());

    let app = state.app.clone();
    let state_clone = state.clone();

    tokio::spawn(async move {
        let started_at = std::time::Instant::now();
        match std::fs::metadata(&file_path) {
            Ok(meta) if meta.len() > 200 * 1024 * 1024 => {
                send_sql_file_progress(
                    &tx,
                    sql_file_error_progress(
                        &req.execution_id,
                        started_at,
                        format!("File too large: {} bytes (max {} bytes)", meta.len(), 200 * 1024 * 1024),
                    ),
                );
                cleanup_sql_file_execution(&state_clone, &req.execution_id).await;
                return;
            }
            Err(e) => {
                send_sql_file_progress(&tx, sql_file_error_progress(&req.execution_id, started_at, e.to_string()));
                cleanup_sql_file_execution(&state_clone, &req.execution_id).await;
                return;
            }
            _ => {}
        }

        let options = sql_file_parsing_options(&app, &req.connection_id).await;
        let statement_total = count_sql_file_statements(&file_path, options).await.ok();

        send_sql_file_progress(
            &tx,
            attach_sql_file_statement_total(
                build_sql_file_progress(&req.execution_id, SqlFileStatus::Started, 0, 0, 0, 0, started_at, "", None),
                statement_total,
            ),
        );

        let mut last_progress_emit_ms = 0;
        let result = execute_uploaded_sql_file_stream(&app, &req, &file_path, token, started_at, |progress| {
            if should_send_sql_file_progress(&progress, &mut last_progress_emit_ms) {
                send_sql_file_progress(&tx, attach_sql_file_statement_total(progress, statement_total));
            }
        })
        .await;

        if let Err(error) = result {
            send_sql_file_progress(&tx, sql_file_error_progress(&req.execution_id, started_at, error));
        }

        cleanup_sql_file_execution(&state_clone, &req.execution_id).await;
    });

    Ok(Json(serde_json::json!({ "executionId": execution_id })))
}

fn send_sql_file_progress(tx: &broadcast::Sender<String>, progress: SqlFileProgress) {
    if let Ok(json) = serde_json::to_string(&progress) {
        let _ = tx.send(json);
    }
}

fn should_send_sql_file_progress(progress: &SqlFileProgress, last_emit_ms: &mut u128) -> bool {
    let always = matches!(
        progress.status,
        SqlFileStatus::Started
            | SqlFileStatus::StatementFailed
            | SqlFileStatus::Done
            | SqlFileStatus::Error
            | SqlFileStatus::Cancelled
    );
    if always || progress.elapsed_ms.saturating_sub(*last_emit_ms) >= 100 {
        *last_emit_ms = progress.elapsed_ms;
        return true;
    }
    false
}

async fn execute_uploaded_sql_file_stream(
    app: &dbx_core::connection::AppState,
    request: &SqlFileRequest,
    file_path: &Path,
    token: CancellationToken,
    started_at: std::time::Instant,
    mut emit: impl FnMut(SqlFileProgress),
) -> Result<(), String> {
    let mut file = tokio::fs::File::open(file_path).await.map_err(|e| e.to_string())?;
    let mut decoder = SqlFileTextDecoder::default();
    let mut execution = begin_sql_file_execution(app, request).await;
    let mut buffer = vec![0_u8; 1024 * 1024];

    loop {
        let read = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
        let last = read == 0;
        let chunk = decoder.push_bytes(&buffer[..read], last)?;

        if !chunk.is_empty()
            && execute_sql_file_chunk(app, request, &token, started_at, &mut execution, &chunk, &mut emit).await?
        {
            return Ok(());
        }

        if last {
            break;
        }
    }

    finish_sql_file_execution(app, request, &token, started_at, &mut execution, &mut emit).await
}

async fn cleanup_sql_file_execution(state: &WebState, execution_id: &str) {
    state.remove_sse_channel(execution_id).await;
    state.sql_file_executions.write().await.remove(execution_id);
}

fn safe_uploaded_sql_path(tmp_dir: &Path, file_name: &str) -> Result<PathBuf, AppError> {
    let base_name = file_name.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("upload.sql").trim();
    if base_name.is_empty() || base_name == "." || base_name == ".." {
        return Err(AppError("Invalid SQL file name".to_string()));
    }
    Ok(tmp_dir.join(base_name))
}

fn validated_uploaded_sql_path(data_dir: &Path, file_path: &str) -> Result<PathBuf, AppError> {
    let path = PathBuf::from(file_path);
    if !path.is_absolute() {
        return Err(AppError("File path must be absolute".to_string()));
    }

    let tmp_dir = data_dir.join("tmp").canonicalize().map_err(|e| AppError(e.to_string()))?;
    let canonical_path = path.canonicalize().map_err(|e| AppError(e.to_string()))?;
    if !canonical_path.starts_with(&tmp_dir) {
        return Err(AppError("File path must be inside the uploaded SQL directory".to_string()));
    }
    Ok(canonical_path)
}

pub async fn sql_file_progress(
    State(state): State<Arc<WebState>>,
    AxumPath(execution_id): AxumPath<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>, AppError> {
    let channels = state.sse_channels.read().await;
    let tx = channels.get(&execution_id).ok_or_else(|| AppError("Execution not found".to_string()))?;
    let rx = tx.subscribe();
    drop(channels);
    Ok(crate::sse::sse_from_channel(rx))
}

pub async fn cancel_sql_file(
    State(state): State<Arc<WebState>>,
    Json(req): Json<CancelSqlFileRequest>,
) -> Json<serde_json::Value> {
    let executions = state.sql_file_executions.read().await;
    if let Some(token) = executions.get(&req.execution_id) {
        token.cancel();
        Json(serde_json::json!({ "cancelled": true }))
    } else {
        Json(serde_json::json!({ "cancelled": false }))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlImportPathRequest {
    pub file_path: String,
    #[serde(default)]
    pub selected_tables: Vec<String>,
}

pub async fn inspect_sql_import(
    Json(req): Json<SqlImportPathRequest>,
) -> Result<Json<dbx_core::sql_dump::SqlImportInspection>, AppError> {
    dbx_core::sql_dump::inspect_sql_import(Path::new(&req.file_path)).map(Json).map_err(AppError)
}

pub async fn materialize_sql_import(Json(req): Json<SqlImportPathRequest>) -> Result<Json<String>, AppError> {
    dbx_core::sql_dump::materialize_sql_import(Path::new(&req.file_path), &req.selected_tables)
        .map(Json)
        .map_err(AppError)
}

#[cfg(test)]
mod tests {
    use super::{safe_uploaded_sql_path, validated_uploaded_sql_path};

    #[test]
    fn uploaded_sql_path_uses_only_the_file_name() {
        let data_dir = std::env::temp_dir().join(format!("dbx-web-sql-file-test-{}", uuid::Uuid::new_v4()));
        let tmp_dir = data_dir.join("tmp");

        let path = match safe_uploaded_sql_path(&tmp_dir, "../outside.sql") {
            Ok(path) => path,
            Err(error) => panic!("{}", error.0),
        };

        assert_eq!(path, tmp_dir.join("outside.sql"));
        let _ = std::fs::remove_dir_all(data_dir);
    }

    #[test]
    fn execution_path_must_stay_inside_uploaded_tmp_dir() {
        let data_dir = std::env::temp_dir().join(format!("dbx-web-sql-file-test-{}", uuid::Uuid::new_v4()));
        let tmp_dir = data_dir.join("tmp");
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let outside = data_dir.join("outside.sql");
        std::fs::write(&outside, "select 1;").unwrap();

        let result = validated_uploaded_sql_path(&data_dir, &outside.to_string_lossy());

        assert!(result.is_err());
        let _ = std::fs::remove_dir_all(data_dir);
    }
}
