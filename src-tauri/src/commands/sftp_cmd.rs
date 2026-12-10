use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use dbx_core::db::sftp_driver::{
    SftpDeleteRequest, SftpEntry, SftpFileContent, SftpListOptions, SftpLogContent, SftpPathRequest,
    SftpReadFileOptions, SftpReadLogOptions, SftpRenameRequest, SftpSearchOptions, SftpSearchResult,
    SftpTransferProgress, SftpTransferRequest, SftpTransferSummary, SftpWriteFileRequest,
};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::commands::connection::AppState;

static SFTP_TRANSFERS: OnceLock<RwLock<HashMap<String, CancellationToken>>> = OnceLock::new();
static SFTP_SEARCHES: OnceLock<RwLock<HashMap<String, CancellationToken>>> = OnceLock::new();

fn sftp_transfers() -> &'static RwLock<HashMap<String, CancellationToken>> {
    SFTP_TRANSFERS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn sftp_searches() -> &'static RwLock<HashMap<String, CancellationToken>> {
    SFTP_SEARCHES.get_or_init(|| RwLock::new(HashMap::new()))
}

#[tauri::command]
pub async fn sftp_list(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: SftpListOptions,
) -> Result<Vec<SftpEntry>, String> {
    dbx_core::sftp_ops::sftp_list_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn sftp_read_file(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: SftpReadFileOptions,
) -> Result<SftpFileContent, String> {
    dbx_core::sftp_ops::sftp_read_file_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn sftp_read_log(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: SftpReadLogOptions,
) -> Result<SftpLogContent, String> {
    dbx_core::sftp_ops::sftp_read_log_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn sftp_search(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    search_id: String,
    options: SftpSearchOptions,
) -> Result<SftpSearchResult, String> {
    let token = register_search(&search_id).await?;
    let result = dbx_core::sftp_ops::sftp_search_core(&state, &connection_id, options, token).await;
    remove_search(&search_id).await;
    result
}

#[tauri::command]
pub async fn sftp_cancel_search(search_id: String) -> Result<bool, String> {
    let searches = sftp_searches().read().await;
    if let Some(token) = searches.get(&search_id) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn sftp_write_file(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpWriteFileRequest,
) -> Result<(), String> {
    dbx_core::sftp_ops::sftp_write_file_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn sftp_delete(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpDeleteRequest,
) -> Result<(), String> {
    dbx_core::sftp_ops::sftp_delete_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn sftp_mkdir(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpPathRequest,
) -> Result<(), String> {
    dbx_core::sftp_ops::sftp_mkdir_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn sftp_rename(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpRenameRequest,
) -> Result<(), String> {
    dbx_core::sftp_ops::sftp_rename_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn sftp_download_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpTransferRequest,
) -> Result<SftpTransferSummary, String> {
    let transfer_id = request.transfer_id.clone();
    let token = register_transfer(&transfer_id).await?;
    let result = dbx_core::sftp_ops::sftp_download_file_core(&state, &connection_id, request, token, |progress| {
        emit_transfer_progress(&app, progress)
    })
    .await;
    remove_transfer(&transfer_id).await;
    result
}

#[tauri::command]
pub async fn sftp_upload_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SftpTransferRequest,
) -> Result<SftpTransferSummary, String> {
    let transfer_id = request.transfer_id.clone();
    let token = register_transfer(&transfer_id).await?;
    let result = dbx_core::sftp_ops::sftp_upload_file_core(&state, &connection_id, request, token, |progress| {
        emit_transfer_progress(&app, progress)
    })
    .await;
    remove_transfer(&transfer_id).await;
    result
}

#[tauri::command]
pub async fn sftp_cancel_transfer(transfer_id: String) -> Result<bool, String> {
    let transfers = sftp_transfers().read().await;
    if let Some(token) = transfers.get(&transfer_id) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

fn emit_transfer_progress(app: &AppHandle, progress: SftpTransferProgress) {
    let _ = app.emit("sftp-transfer-progress", progress);
}

async fn register_transfer(transfer_id: &str) -> Result<CancellationToken, String> {
    let transfer_id = transfer_id.trim();
    if transfer_id.is_empty() {
        return Err("SFTP transfer id is required".to_string());
    }
    let token = CancellationToken::new();
    let mut transfers = sftp_transfers().write().await;
    if transfers.contains_key(transfer_id) {
        return Err(format!("SFTP transfer '{transfer_id}' already exists"));
    }
    transfers.insert(transfer_id.to_string(), token.clone());
    Ok(token)
}

async fn remove_transfer(transfer_id: &str) {
    if transfer_id.is_empty() {
        return;
    }
    sftp_transfers().write().await.remove(transfer_id);
}

async fn register_search(search_id: &str) -> Result<CancellationToken, String> {
    let search_id = search_id.trim();
    if search_id.is_empty() {
        return Err("SFTP search id is required".to_string());
    }
    let token = CancellationToken::new();
    let mut searches = sftp_searches().write().await;
    if searches.contains_key(search_id) {
        return Err(format!("SFTP search '{search_id}' already exists"));
    }
    searches.insert(search_id.to_string(), token.clone());
    Ok(token)
}

async fn remove_search(search_id: &str) {
    if search_id.is_empty() {
        return;
    }
    sftp_searches().write().await.remove(search_id);
}
