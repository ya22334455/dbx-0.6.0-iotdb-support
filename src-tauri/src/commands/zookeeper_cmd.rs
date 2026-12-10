use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter, State};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::commands::connection::AppState;
use dbx_core::db::zookeeper_driver::{
    ZooKeeperCreateNodeRequest, ZooKeeperExportPayload, ZooKeeperImportRequest, ZooKeeperImportResult,
    ZooKeeperNodeData, ZooKeeperNodeInfo, ZooKeeperNodeStat, ZooKeeperSetDataRequest, ZooKeeperWatchEvent,
    ZooKeeperWatchInfo, ZooKeeperWatchRequest,
};

static ZOOKEEPER_WATCHES: OnceLock<RwLock<HashMap<String, CancellationToken>>> = OnceLock::new();

fn zookeeper_watches() -> &'static RwLock<HashMap<String, CancellationToken>> {
    ZOOKEEPER_WATCHES.get_or_init(|| RwLock::new(HashMap::new()))
}

#[tauri::command]
pub async fn zookeeper_list_children(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    path: String,
) -> Result<ZooKeeperNodeInfo, String> {
    dbx_core::zookeeper_ops::zookeeper_list_children_core(&state, &connection_id, &path).await
}

#[tauri::command]
pub async fn zookeeper_get_data(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    path: String,
) -> Result<ZooKeeperNodeData, String> {
    dbx_core::zookeeper_ops::zookeeper_get_data_core(&state, &connection_id, &path).await
}

#[tauri::command]
pub async fn zookeeper_set_data(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ZooKeeperSetDataRequest,
) -> Result<ZooKeeperNodeStat, String> {
    dbx_core::zookeeper_ops::zookeeper_set_data_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn zookeeper_create_node(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ZooKeeperCreateNodeRequest,
) -> Result<ZooKeeperNodeStat, String> {
    dbx_core::zookeeper_ops::zookeeper_create_node_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn zookeeper_delete_node(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    path: String,
    expected_version: Option<i32>,
) -> Result<(), String> {
    dbx_core::zookeeper_ops::zookeeper_delete_node_core(&state, &connection_id, &path, expected_version).await
}

#[tauri::command]
pub async fn zookeeper_export_subtree(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    path: String,
) -> Result<ZooKeeperExportPayload, String> {
    dbx_core::zookeeper_ops::zookeeper_export_subtree_core(&state, &connection_id, &path).await
}

#[tauri::command]
pub async fn zookeeper_import_nodes(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ZooKeeperImportRequest,
) -> Result<ZooKeeperImportResult, String> {
    dbx_core::zookeeper_ops::zookeeper_import_nodes_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn zookeeper_start_watch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ZooKeeperWatchRequest,
) -> Result<ZooKeeperWatchInfo, String> {
    let watch_id = request.watch_id.trim().to_string();
    if watch_id.is_empty() {
        return Err("ZooKeeper watch id is required".to_string());
    }
    let request = ZooKeeperWatchRequest { watch_id: watch_id.clone(), path: request.path, mode: request.mode };
    let token = register_watch(&watch_id).await?;
    let app_state = state.inner().clone();
    let app_for_task = app.clone();
    let connection_for_task = connection_id.clone();
    let connection_for_error = connection_id.clone();
    let request_for_task = request.clone();
    let request_for_error = request.clone();
    let token_for_task = token.clone();
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        let remove_id = request_for_task.watch_id.clone();
        let app_for_events = app_for_task.clone();
        let result = dbx_core::zookeeper_ops::zookeeper_watch_core(
            app_state,
            connection_for_task,
            request_for_task,
            token_for_task,
            move |event| emit_watch_event(&app_for_events, event),
            Some(ready_tx),
        )
        .await;
        if let Err(error) = result {
            emit_watch_event(
                &app_for_task,
                ZooKeeperWatchEvent::error(
                    &request_for_error.watch_id,
                    &connection_for_error,
                    &request_for_error.path,
                    request_for_error.mode,
                    error,
                ),
            );
        }
        remove_watch(&remove_id).await;
    });

    match tokio::time::timeout(Duration::from_secs(10), ready_rx).await {
        Ok(Ok(Ok(info))) => Ok(info),
        Ok(Ok(Err(error))) => {
            remove_watch(&watch_id).await;
            Err(error)
        }
        Ok(Err(_)) => {
            remove_watch(&watch_id).await;
            Err("ZooKeeper watch task stopped before startup".to_string())
        }
        Err(_) => {
            token.cancel();
            remove_watch(&watch_id).await;
            Err("ZooKeeper watch startup timed out".to_string())
        }
    }
}

#[tauri::command]
pub async fn zookeeper_stop_watch(watch_id: String) -> Result<bool, String> {
    let watches = zookeeper_watches().read().await;
    if let Some(token) = watches.get(watch_id.trim()) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

fn emit_watch_event(app: &AppHandle, event: ZooKeeperWatchEvent) {
    let _ = app.emit("zookeeper-watch-event", event);
}

async fn register_watch(watch_id: &str) -> Result<CancellationToken, String> {
    let token = CancellationToken::new();
    let mut watches = zookeeper_watches().write().await;
    if watches.contains_key(watch_id) {
        return Err(format!("ZooKeeper watch '{watch_id}' already exists"));
    }
    watches.insert(watch_id.to_string(), token.clone());
    Ok(token)
}

async fn remove_watch(watch_id: &str) {
    zookeeper_watches().write().await.remove(watch_id);
}
