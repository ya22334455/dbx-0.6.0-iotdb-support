use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter, State};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::commands::connection::AppState;
use dbx_core::db::nacos_driver::{
    NacosConfigHistoryInfo, NacosConfigHistoryQuery, NacosConfigMutation, NacosConfigPage, NacosConfigQuery,
    NacosConfigWatchEvent, NacosConfigWatchInfo, NacosConfigWatchRequest, NacosInstanceInfo, NacosInstanceMutation,
    NacosNamespaceInfo, NacosNamespaceMutation, NacosServiceInfo, NacosServiceMutation,
};

static NACOS_CONFIG_WATCHES: OnceLock<RwLock<HashMap<String, CancellationToken>>> = OnceLock::new();

fn nacos_config_watches() -> &'static RwLock<HashMap<String, CancellationToken>> {
    NACOS_CONFIG_WATCHES.get_or_init(|| RwLock::new(HashMap::new()))
}

#[tauri::command]
pub async fn nacos_reconnect(state: State<'_, Arc<AppState>>, connection_id: String) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_reconnect_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn nacos_list_namespaces(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<NacosNamespaceInfo>, String> {
    dbx_core::nacos_ops::nacos_list_namespaces_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn nacos_create_namespace(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosNamespaceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_create_namespace_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_update_namespace(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosNamespaceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_update_namespace_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_delete_namespace(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: String,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_delete_namespace_core(&state, &connection_id, &namespace_id).await
}

#[tauri::command]
pub async fn nacos_list_services(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    group_name: Option<String>,
) -> Result<Vec<NacosServiceInfo>, String> {
    dbx_core::nacos_ops::nacos_list_services_core(
        &state,
        &connection_id,
        namespace_id.as_deref(),
        group_name.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn nacos_create_service(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosServiceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_create_service_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_get_service(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    group_name: Option<String>,
    service_name: String,
) -> Result<NacosServiceInfo, String> {
    dbx_core::nacos_ops::nacos_get_service_core(
        &state,
        &connection_id,
        namespace_id.as_deref(),
        group_name.as_deref(),
        &service_name,
    )
    .await
}

#[tauri::command]
pub async fn nacos_update_service(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosServiceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_update_service_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_delete_service(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    group_name: Option<String>,
    service_name: String,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_delete_service_core(
        &state,
        &connection_id,
        namespace_id.as_deref(),
        group_name.as_deref(),
        &service_name,
    )
    .await
}

#[tauri::command]
pub async fn nacos_list_instances(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    group_name: Option<String>,
    service_name: String,
) -> Result<Vec<NacosInstanceInfo>, String> {
    dbx_core::nacos_ops::nacos_list_instances_core(
        &state,
        &connection_id,
        namespace_id.as_deref(),
        group_name.as_deref(),
        &service_name,
    )
    .await
}

#[tauri::command]
pub async fn nacos_update_instance(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosInstanceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_update_instance_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_delete_instance(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosInstanceMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_delete_instance_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_list_configs(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    query: NacosConfigQuery,
) -> Result<NacosConfigPage, String> {
    dbx_core::nacos_ops::nacos_list_configs_core(&state, &connection_id, query).await
}

#[tauri::command]
pub async fn nacos_get_config(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    data_id: String,
    group: String,
) -> Result<String, String> {
    dbx_core::nacos_ops::nacos_get_config_core(&state, &connection_id, namespace_id.as_deref(), &data_id, &group).await
}

#[tauri::command]
pub async fn nacos_publish_config(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosConfigMutation,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_publish_config_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nacos_delete_config(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    data_id: String,
    group: String,
) -> Result<(), String> {
    dbx_core::nacos_ops::nacos_delete_config_core(&state, &connection_id, namespace_id.as_deref(), &data_id, &group)
        .await
}

#[tauri::command]
pub async fn nacos_list_config_history(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    query: NacosConfigHistoryQuery,
) -> Result<Vec<NacosConfigHistoryInfo>, String> {
    dbx_core::nacos_ops::nacos_list_config_history_core(&state, &connection_id, query).await
}

#[tauri::command]
pub async fn nacos_get_config_history(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    namespace_id: Option<String>,
    data_id: String,
    group: String,
    history_id: String,
) -> Result<NacosConfigHistoryInfo, String> {
    dbx_core::nacos_ops::nacos_get_config_history_core(
        &state,
        &connection_id,
        namespace_id.as_deref(),
        &data_id,
        &group,
        &history_id,
    )
    .await
}

#[tauri::command]
pub async fn nacos_start_config_watch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NacosConfigWatchRequest,
) -> Result<NacosConfigWatchInfo, String> {
    let watch_id = request.watch_id.trim().to_string();
    if watch_id.is_empty() {
        return Err("Nacos config watch id is required".to_string());
    }
    let request = NacosConfigWatchRequest { watch_id: watch_id.clone(), ..request };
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
        let result = dbx_core::nacos_ops::nacos_config_watch_core(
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
                NacosConfigWatchEvent::error(
                    &request_for_error.watch_id,
                    &connection_for_error,
                    request_for_error.namespace_id.as_deref().unwrap_or_default(),
                    &request_for_error.data_id,
                    &request_for_error.group,
                    error,
                ),
            );
        }
        remove_watch(&remove_id).await;
    });

    match tokio::time::timeout(Duration::from_secs(15), ready_rx).await {
        Ok(Ok(Ok(info))) => Ok(info),
        Ok(Ok(Err(error))) => {
            remove_watch(&watch_id).await;
            Err(error)
        }
        Ok(Err(_)) => {
            remove_watch(&watch_id).await;
            Err("Nacos config watch task stopped before startup".to_string())
        }
        Err(_) => {
            token.cancel();
            remove_watch(&watch_id).await;
            Err("Nacos config watch startup timed out".to_string())
        }
    }
}

#[tauri::command]
pub async fn nacos_stop_config_watch(watch_id: String) -> Result<bool, String> {
    let watches = nacos_config_watches().read().await;
    if let Some(token) = watches.get(watch_id.trim()) {
        token.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

fn emit_watch_event(app: &AppHandle, event: NacosConfigWatchEvent) {
    let _ = app.emit("nacos-config-watch-event", event);
}

async fn register_watch(watch_id: &str) -> Result<CancellationToken, String> {
    let token = CancellationToken::new();
    let mut watches = nacos_config_watches().write().await;
    if watches.contains_key(watch_id) {
        return Err(format!("Nacos config watch '{watch_id}' already exists"));
    }
    watches.insert(watch_id.to_string(), token.clone());
    Ok(token)
}

async fn remove_watch(watch_id: &str) {
    nacos_config_watches().write().await.remove(watch_id);
}
