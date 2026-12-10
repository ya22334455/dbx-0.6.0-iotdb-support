use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::pulsar_driver::{PulsarCreateTopicRequest, PulsarPreviewOptions, PulsarPublishRequest};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarNamespaceRequest {
    pub connection_id: String,
    pub tenant: String,
    pub namespace: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarPublishRequestBody {
    pub connection_id: String,
    pub request: PulsarPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarPreviewRequest {
    pub connection_id: String,
    pub options: PulsarPreviewOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarCreateTopicRequestBody {
    pub connection_id: String,
    pub request: PulsarCreateTopicRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PulsarTopicRequest {
    pub connection_id: String,
    pub topic: String,
}

pub async fn list_namespaces(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::pulsar_ops::pulsar_list_namespaces_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_topics(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarNamespaceRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::pulsar_ops::pulsar_list_topics_core(&state.app, &req.connection_id, &req.tenant, &req.namespace)
            .await
            .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarPublishRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::pulsar_ops::pulsar_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn preview_messages(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarPreviewRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::pulsar_ops::pulsar_preview_messages_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarCreateTopicRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::pulsar_ops::pulsar_create_topic_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PulsarTopicRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::pulsar_ops::pulsar_delete_topic_core(&state.app, &req.connection_id, &req.topic)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}
