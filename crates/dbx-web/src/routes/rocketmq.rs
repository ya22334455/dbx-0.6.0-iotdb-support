use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::rocketmq_driver::{RocketMqCreateTopicRequest, RocketMqPreviewOptions, RocketMqPublishRequest};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketMqConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketMqPreviewRequest {
    pub connection_id: String,
    pub options: RocketMqPreviewOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketMqPublishRequestBody {
    pub connection_id: String,
    pub request: RocketMqPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketMqCreateTopicRequestBody {
    pub connection_id: String,
    pub request: RocketMqCreateTopicRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RocketMqDeleteTopicRequest {
    pub connection_id: String,
    pub topic: String,
    pub cluster_name: Option<String>,
}

pub async fn list_topics(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RocketMqConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::rocketmq_ops::rocketmq_list_topics_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn preview_messages(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RocketMqPreviewRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::rocketmq_ops::rocketmq_preview_messages_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RocketMqPublishRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::rocketmq_ops::rocketmq_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(result))
}

pub async fn create_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RocketMqCreateTopicRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::rocketmq_ops::rocketmq_create_topic_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RocketMqDeleteTopicRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::rocketmq_ops::rocketmq_delete_topic_core(
        &state.app,
        &req.connection_id,
        &req.topic,
        req.cluster_name.as_deref(),
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}
