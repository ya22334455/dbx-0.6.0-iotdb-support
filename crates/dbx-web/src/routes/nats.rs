use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::nats_driver::{NatsCreateStreamRequest, NatsPublishRequest, NatsSubscribeOptions};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatsConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatsPublishRequestBody {
    pub connection_id: String,
    pub request: NatsPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatsSubscribeRequest {
    pub connection_id: String,
    pub options: NatsSubscribeOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatsCreateStreamRequestBody {
    pub connection_id: String,
    pub request: NatsCreateStreamRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NatsStreamRequest {
    pub connection_id: String,
    pub stream: String,
}

pub async fn list_streams(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::nats_ops::nats_list_streams_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsPublishRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::nats_ops::nats_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn subscribe_preview(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsSubscribeRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::nats_ops::nats_subscribe_preview_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_stream(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsCreateStreamRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::nats_ops::nats_create_stream_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_stream(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsStreamRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::nats_ops::nats_delete_stream_core(&state.app, &req.connection_id, &req.stream).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn purge_stream(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NatsStreamRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::nats_ops::nats_purge_stream_core(&state.app, &req.connection_id, &req.stream).await.map_err(AppError)?;
    Ok(Json(()))
}
