use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::activemq_driver::{
    ActiveMqCreateDestinationRequest, ActiveMqDestinationInfo, ActiveMqMessage, ActiveMqPublishRequest,
    ActiveMqSubscribeOptions,
};

#[tauri::command]
pub async fn activemq_list_destinations(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    destination_type: String,
) -> Result<Vec<ActiveMqDestinationInfo>, String> {
    dbx_core::activemq_ops::activemq_list_destinations_core(&state, &connection_id, &destination_type).await
}

#[tauri::command]
pub async fn activemq_browse_messages(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    destination_type: String,
    destination: String,
    limit: usize,
) -> Result<Vec<ActiveMqMessage>, String> {
    dbx_core::activemq_ops::activemq_browse_messages_core(
        &state,
        &connection_id,
        &destination_type,
        &destination,
        limit,
    )
    .await
}

#[tauri::command]
pub async fn activemq_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ActiveMqPublishRequest,
) -> Result<(), String> {
    dbx_core::activemq_ops::activemq_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn activemq_subscribe_preview(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: ActiveMqSubscribeOptions,
) -> Result<Vec<ActiveMqMessage>, String> {
    dbx_core::activemq_ops::activemq_subscribe_preview_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn activemq_create_destination(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: ActiveMqCreateDestinationRequest,
) -> Result<(), String> {
    dbx_core::activemq_ops::activemq_create_destination_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn activemq_delete_destination(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    destination_type: String,
    destination: String,
) -> Result<(), String> {
    dbx_core::activemq_ops::activemq_delete_destination_core(&state, &connection_id, &destination_type, &destination)
        .await
}

#[tauri::command]
pub async fn activemq_purge_queue(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    queue: String,
) -> Result<(), String> {
    dbx_core::activemq_ops::activemq_purge_queue_core(&state, &connection_id, &queue).await
}
