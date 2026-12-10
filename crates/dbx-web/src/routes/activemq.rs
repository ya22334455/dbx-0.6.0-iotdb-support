use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::activemq_driver::{
    ActiveMqCreateDestinationRequest, ActiveMqPublishRequest, ActiveMqSubscribeOptions,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqListRequest {
    pub connection_id: String,
    pub destination_type: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqBrowseRequest {
    pub connection_id: String,
    pub destination_type: String,
    pub destination: String,
    pub limit: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqPublishRequestBody {
    pub connection_id: String,
    pub request: ActiveMqPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqSubscribeRequest {
    pub connection_id: String,
    pub options: ActiveMqSubscribeOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqCreateDestinationRequestBody {
    pub connection_id: String,
    pub request: ActiveMqCreateDestinationRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqDestinationRequest {
    pub connection_id: String,
    pub destination_type: String,
    pub destination: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveMqPurgeQueueRequest {
    pub connection_id: String,
    pub queue: String,
}

pub async fn list_destinations(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqListRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::activemq_ops::activemq_list_destinations_core(&state.app, &req.connection_id, &req.destination_type)
            .await
            .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn browse_messages(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqBrowseRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::activemq_ops::activemq_browse_messages_core(
        &state.app,
        &req.connection_id,
        &req.destination_type,
        &req.destination,
        req.limit,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqPublishRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::activemq_ops::activemq_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn subscribe_preview(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqSubscribeRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::activemq_ops::activemq_subscribe_preview_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_destination(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqCreateDestinationRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::activemq_ops::activemq_create_destination_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_destination(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqDestinationRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::activemq_ops::activemq_delete_destination_core(
        &state.app,
        &req.connection_id,
        &req.destination_type,
        &req.destination,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn purge_queue(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ActiveMqPurgeQueueRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::activemq_ops::activemq_purge_queue_core(&state.app, &req.connection_id, &req.queue)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}
