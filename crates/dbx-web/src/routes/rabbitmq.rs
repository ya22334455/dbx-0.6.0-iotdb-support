use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::rabbitmq_driver::{
    RabbitMqCreateExchangeRequest, RabbitMqCreateQueueRequest, RabbitMqPublishRequest,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqQueueRequest {
    pub connection_id: String,
    pub queue: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqExchangeRequest {
    pub connection_id: String,
    pub exchange: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqPeekRequest {
    pub connection_id: String,
    pub queue: String,
    pub count: usize,
    pub requeue: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqPublishRequestBody {
    pub connection_id: String,
    pub request: RabbitMqPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqCreateQueueRequestBody {
    pub connection_id: String,
    pub request: RabbitMqCreateQueueRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqCreateExchangeRequestBody {
    pub connection_id: String,
    pub request: RabbitMqCreateExchangeRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RabbitMqBindQueueRequest {
    pub connection_id: String,
    pub queue: String,
    pub exchange: String,
    pub routing_key: String,
}

pub async fn list_queues(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::rabbitmq_ops::rabbitmq_list_queues_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_exchanges(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::rabbitmq_ops::rabbitmq_list_exchanges_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn peek_messages(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqPeekRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::rabbitmq_ops::rabbitmq_peek_messages_core(
        &state.app,
        &req.connection_id,
        &req.queue,
        req.count,
        req.requeue,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqPublishRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn create_queue(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqCreateQueueRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_create_queue_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_queue(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqQueueRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_delete_queue_core(&state.app, &req.connection_id, &req.queue)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn purge_queue(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqQueueRequest>,
) -> Result<Json<u32>, AppError> {
    let purged = dbx_core::rabbitmq_ops::rabbitmq_purge_queue_core(&state.app, &req.connection_id, &req.queue)
        .await
        .map_err(AppError)?;
    Ok(Json(purged))
}

pub async fn create_exchange(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqCreateExchangeRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_create_exchange_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_exchange(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqExchangeRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_delete_exchange_core(&state.app, &req.connection_id, &req.exchange)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn bind_queue(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RabbitMqBindQueueRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::rabbitmq_ops::rabbitmq_bind_queue_core(
        &state.app,
        &req.connection_id,
        &req.queue,
        &req.exchange,
        &req.routing_key,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}
