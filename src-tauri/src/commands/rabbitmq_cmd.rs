use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::rabbitmq_driver::{
    RabbitMqCreateExchangeRequest, RabbitMqCreateQueueRequest, RabbitMqExchangeInfo, RabbitMqMessage,
    RabbitMqPublishRequest, RabbitMqQueueInfo,
};

#[tauri::command]
pub async fn rabbitmq_list_queues(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<RabbitMqQueueInfo>, String> {
    dbx_core::rabbitmq_ops::rabbitmq_list_queues_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn rabbitmq_list_exchanges(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<RabbitMqExchangeInfo>, String> {
    dbx_core::rabbitmq_ops::rabbitmq_list_exchanges_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn rabbitmq_peek_messages(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    queue: String,
    count: usize,
    requeue: bool,
) -> Result<Vec<RabbitMqMessage>, String> {
    dbx_core::rabbitmq_ops::rabbitmq_peek_messages_core(&state, &connection_id, &queue, count, requeue).await
}

#[tauri::command]
pub async fn rabbitmq_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: RabbitMqPublishRequest,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn rabbitmq_create_queue(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: RabbitMqCreateQueueRequest,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_create_queue_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn rabbitmq_delete_queue(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    queue: String,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_delete_queue_core(&state, &connection_id, &queue).await
}

#[tauri::command]
pub async fn rabbitmq_purge_queue(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    queue: String,
) -> Result<u32, String> {
    dbx_core::rabbitmq_ops::rabbitmq_purge_queue_core(&state, &connection_id, &queue).await
}

#[tauri::command]
pub async fn rabbitmq_create_exchange(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: RabbitMqCreateExchangeRequest,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_create_exchange_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn rabbitmq_delete_exchange(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    exchange: String,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_delete_exchange_core(&state, &connection_id, &exchange).await
}

#[tauri::command]
pub async fn rabbitmq_bind_queue(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    queue: String,
    exchange: String,
    routing_key: String,
) -> Result<(), String> {
    dbx_core::rabbitmq_ops::rabbitmq_bind_queue_core(&state, &connection_id, &queue, &exchange, &routing_key).await
}
