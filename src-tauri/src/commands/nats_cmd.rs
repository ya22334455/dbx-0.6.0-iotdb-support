use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::nats_driver::{
    NatsCreateStreamRequest, NatsMessage, NatsPublishRequest, NatsStreamInfo, NatsSubscribeOptions,
};

#[tauri::command]
pub async fn nats_list_streams(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<NatsStreamInfo>, String> {
    dbx_core::nats_ops::nats_list_streams_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn nats_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NatsPublishRequest,
) -> Result<(), String> {
    dbx_core::nats_ops::nats_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nats_subscribe_preview(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: NatsSubscribeOptions,
) -> Result<Vec<NatsMessage>, String> {
    dbx_core::nats_ops::nats_subscribe_preview_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn nats_create_stream(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: NatsCreateStreamRequest,
) -> Result<(), String> {
    dbx_core::nats_ops::nats_create_stream_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn nats_delete_stream(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    stream: String,
) -> Result<(), String> {
    dbx_core::nats_ops::nats_delete_stream_core(&state, &connection_id, &stream).await
}

#[tauri::command]
pub async fn nats_purge_stream(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    stream: String,
) -> Result<(), String> {
    dbx_core::nats_ops::nats_purge_stream_core(&state, &connection_id, &stream).await
}
