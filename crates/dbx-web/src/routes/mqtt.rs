use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::mqtt_driver::{MqttClearRetainedRequest, MqttPublishRequest, MqttSubscribeOptions};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttPublishRequestBody {
    pub connection_id: String,
    pub request: MqttPublishRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttSubscribeRequest {
    pub connection_id: String,
    pub options: MqttSubscribeOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttClearRetainedBody {
    pub connection_id: String,
    pub request: MqttClearRetainedRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MqttConnectionIdBody {
    pub connection_id: String,
}

pub async fn publish_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<MqttPublishRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::mqtt_ops::mqtt_publish_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn subscribe_preview(
    State(state): State<Arc<WebState>>,
    Json(req): Json<MqttSubscribeRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::mqtt_ops::mqtt_subscribe_preview_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn clear_retained(
    State(state): State<Arc<WebState>>,
    Json(req): Json<MqttClearRetainedBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::mqtt_ops::mqtt_clear_retained_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn broker_status(
    State(state): State<Arc<WebState>>,
    Json(req): Json<MqttConnectionIdBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::mqtt_ops::mqtt_broker_status_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
