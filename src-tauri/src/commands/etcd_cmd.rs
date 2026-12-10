use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter, State};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::commands::connection::AppState;
use dbx_core::db::etcd_driver::{
    EtcdDeleteRequest, EtcdDeleteResult, EtcdKv, EtcdListResult, EtcdPutRequest, EtcdWatchEvent, EtcdWatchInfo,
    EtcdWatchRequest,
};

static ETCD_WATCHES: OnceLock<RwLock<HashMap<String, CancellationToken>>> = OnceLock::new();

fn etcd_watches() -> &'static RwLock<HashMap<String, CancellationToken>> {
    ETCD_WATCHES.get_or_init(|| RwLock::new(HashMap::new()))
}

#[tauri::command]
pub async fn etcd_list_keys(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    prefix: String,
) -> Result<EtcdListResult, String> {
    dbx_core::etcd_ops::etcd_list_keys_core(&state, &connection_id, prefix).await
}

#[tauri::command]
pub async fn etcd_get_key(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    key: String,
) -> Result<EtcdKv, String> {
    dbx_core::etcd_ops::etcd_get_key_core(&state, &connection_id, key).await
}

#[tauri::command]
pub async fn etcd_put_key(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: EtcdPutRequest,
) -> Result<(), String> {
    dbx_core::etcd_ops::etcd_put_key_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn etcd_delete_key(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: EtcdDeleteRequest,
) -> Result<EtcdDeleteResult, String> {
    dbx_core::etcd_ops::etcd_delete_key_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn etcd_start_watch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: EtcdWatchRequest,
) -> Result<EtcdWatchInfo, String> {
    let watch_id = request.watch_id.trim().to_string();
    if watch_id.is_empty() {
        return Err("etcd watch id is required".to_string());
    }
    let request = EtcdWatchRequest { watch_id: watch_id.clone(), key: request.key, mode: request.mode };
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
        let result = dbx_core::etcd_ops::etcd_watch_core(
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
                EtcdWatchEvent::error(
                    &request_for_error.watch_id,
                    &connection_for_error,
                    &request_for_error.key,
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
            Err("etcd watch task stopped before startup".to_string())
        }
        Err(_) => {
            token.cancel();
            remove_watch(&watch_id).await;
            Err("etcd watch startup timed out".to_string())
        }
    }
}

#[tauri::command]
pub async fn etcd_stop_watch(watch_id: String) -> Result<bool, String> {
    let watches = etcd_watches().read().await;
    if let Some(token) = watches.get(watch_id.trim()) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

fn emit_watch_event(app: &AppHandle, event: EtcdWatchEvent) {
    let _ = app.emit("etcd-watch-event", event);
}

async fn register_watch(watch_id: &str) -> Result<CancellationToken, String> {
    let token = CancellationToken::new();
    let mut watches = etcd_watches().write().await;
    if watches.contains_key(watch_id) {
        return Err(format!("etcd watch '{watch_id}' already exists"));
    }
    watches.insert(watch_id.to_string(), token.clone());
    Ok(token)
}

async fn remove_watch(watch_id: &str) {
    etcd_watches().write().await.remove(watch_id);
}
