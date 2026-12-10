use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::pulsar_driver::{
    PulsarCreateTopicRequest, PulsarMessage, PulsarNamespaceInfo, PulsarPreviewOptions, PulsarPublishRequest,
    PulsarPublishResult, PulsarTopicInfo,
};

#[tauri::command]
pub async fn pulsar_list_namespaces(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<PulsarNamespaceInfo>, String> {
    dbx_core::pulsar_ops::pulsar_list_namespaces_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn pulsar_list_topics(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    tenant: String,
    namespace: String,
) -> Result<Vec<PulsarTopicInfo>, String> {
    dbx_core::pulsar_ops::pulsar_list_topics_core(&state, &connection_id, &tenant, &namespace).await
}

#[tauri::command]
pub async fn pulsar_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: PulsarPublishRequest,
) -> Result<PulsarPublishResult, String> {
    dbx_core::pulsar_ops::pulsar_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn pulsar_preview_messages(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: PulsarPreviewOptions,
) -> Result<Vec<PulsarMessage>, String> {
    dbx_core::pulsar_ops::pulsar_preview_messages_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn pulsar_create_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: PulsarCreateTopicRequest,
) -> Result<(), String> {
    dbx_core::pulsar_ops::pulsar_create_topic_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn pulsar_delete_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    topic: String,
) -> Result<(), String> {
    dbx_core::pulsar_ops::pulsar_delete_topic_core(&state, &connection_id, &topic).await
}
