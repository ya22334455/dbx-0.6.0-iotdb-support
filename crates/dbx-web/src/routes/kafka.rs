use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::kafka_driver::{
    KafkaClusterHealthOptions, KafkaConsumeOptions, KafkaConsumerGroupLagQuery, KafkaCreateTopicRequest,
    KafkaDescribeAclsRequest, KafkaOffsetResetRequest, KafkaProduceRequest, KafkaReplayRequest,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaTopicRequest {
    pub connection_id: String,
    pub topic: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaConsumeRequest {
    pub connection_id: String,
    pub options: KafkaConsumeOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaProduceRequestBody {
    pub connection_id: String,
    pub request: KafkaProduceRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaCreateTopicRequestBody {
    pub connection_id: String,
    pub request: KafkaCreateTopicRequest,
}

pub async fn list_topics(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_list_topics_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn topic_metadata(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaTopicRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_topic_metadata_core(&state.app, &req.connection_id, &req.topic)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn topic_configs(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaTopicRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_topic_configs_core(&state.app, &req.connection_id, &req.topic)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn consume_preview(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaConsumeRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_consume_preview_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn produce_message(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaProduceRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_produce_message_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaCreateTopicRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::kafka_ops::kafka_create_topic_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_topic(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaTopicRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::kafka_ops::kafka_delete_topic_core(&state.app, &req.connection_id, &req.topic).await.map_err(AppError)?;
    Ok(Json(()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaConsumerGroupLagRequest {
    pub connection_id: String,
    pub query: KafkaConsumerGroupLagQuery,
}

pub async fn list_consumer_groups(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::kafka_ops::kafka_list_consumer_groups_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn consumer_group_lags(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaConsumerGroupLagRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_consumer_group_lags_core(&state.app, &req.connection_id, req.query)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaReplayRequestBody {
    pub connection_id: String,
    pub request: KafkaReplayRequest,
}

pub async fn replay_messages(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaReplayRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_replay_messages_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaOffsetResetRequestBody {
    pub connection_id: String,
    pub request: KafkaOffsetResetRequest,
}

pub async fn reset_consumer_offsets(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaOffsetResetRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_reset_consumer_offsets_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaBrokerConfigsRequest {
    pub connection_id: String,
    pub broker_id: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaClusterHealthRequest {
    pub connection_id: String,
    #[serde(default)]
    pub options: KafkaClusterHealthOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KafkaDescribeAclsHttpRequest {
    pub connection_id: String,
    #[serde(default)]
    pub request: KafkaDescribeAclsRequest,
}

pub async fn list_brokers(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::kafka_ops::kafka_list_brokers_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn broker_configs(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaBrokerConfigsRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_broker_configs_core(&state.app, &req.connection_id, req.broker_id)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn cluster_health(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaClusterHealthRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_cluster_health_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn describe_acls(
    State(state): State<Arc<WebState>>,
    Json(req): Json<KafkaDescribeAclsHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::kafka_ops::kafka_describe_acls_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
