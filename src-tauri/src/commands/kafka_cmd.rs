use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::kafka_driver::{
    KafkaAclBinding, KafkaBrokerInfo, KafkaClusterHealth, KafkaClusterHealthOptions, KafkaConfigEntry,
    KafkaConsumeOptions, KafkaConsumerGroupInfo, KafkaConsumerGroupLag, KafkaConsumerGroupLagQuery,
    KafkaCreateTopicRequest, KafkaDescribeAclsRequest, KafkaMessage, KafkaOffsetResetRequest, KafkaOffsetResetResult,
    KafkaProduceRequest, KafkaProduceResult, KafkaReplayRequest, KafkaReplayResult, KafkaTopicConfigEntry,
    KafkaTopicInfo, KafkaTopicMetadata,
};

#[tauri::command]
pub async fn kafka_list_topics(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<KafkaTopicInfo>, String> {
    dbx_core::kafka_ops::kafka_list_topics_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn kafka_topic_metadata(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    topic: String,
) -> Result<KafkaTopicMetadata, String> {
    dbx_core::kafka_ops::kafka_topic_metadata_core(&state, &connection_id, &topic).await
}

#[tauri::command]
pub async fn kafka_topic_configs(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    topic: String,
) -> Result<Vec<KafkaTopicConfigEntry>, String> {
    dbx_core::kafka_ops::kafka_topic_configs_core(&state, &connection_id, &topic).await
}

#[tauri::command]
pub async fn kafka_consume_preview(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: KafkaConsumeOptions,
) -> Result<Vec<KafkaMessage>, String> {
    dbx_core::kafka_ops::kafka_consume_preview_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn kafka_produce_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: KafkaProduceRequest,
) -> Result<KafkaProduceResult, String> {
    dbx_core::kafka_ops::kafka_produce_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn kafka_create_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: KafkaCreateTopicRequest,
) -> Result<(), String> {
    dbx_core::kafka_ops::kafka_create_topic_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn kafka_delete_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    topic: String,
) -> Result<(), String> {
    dbx_core::kafka_ops::kafka_delete_topic_core(&state, &connection_id, &topic).await
}

#[tauri::command]
pub async fn kafka_list_consumer_groups(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<KafkaConsumerGroupInfo>, String> {
    dbx_core::kafka_ops::kafka_list_consumer_groups_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn kafka_consumer_group_lags(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    query: KafkaConsumerGroupLagQuery,
) -> Result<Vec<KafkaConsumerGroupLag>, String> {
    dbx_core::kafka_ops::kafka_consumer_group_lags_core(&state, &connection_id, query).await
}

#[tauri::command]
pub async fn kafka_replay_messages(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: KafkaReplayRequest,
) -> Result<KafkaReplayResult, String> {
    dbx_core::kafka_ops::kafka_replay_messages_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn kafka_reset_consumer_offsets(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: KafkaOffsetResetRequest,
) -> Result<KafkaOffsetResetResult, String> {
    dbx_core::kafka_ops::kafka_reset_consumer_offsets_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn kafka_list_brokers(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<KafkaBrokerInfo>, String> {
    dbx_core::kafka_ops::kafka_list_brokers_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn kafka_broker_configs(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    broker_id: i32,
) -> Result<Vec<KafkaConfigEntry>, String> {
    dbx_core::kafka_ops::kafka_broker_configs_core(&state, &connection_id, broker_id).await
}

#[tauri::command]
pub async fn kafka_cluster_health(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: KafkaClusterHealthOptions,
) -> Result<KafkaClusterHealth, String> {
    dbx_core::kafka_ops::kafka_cluster_health_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn kafka_describe_acls(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: KafkaDescribeAclsRequest,
) -> Result<Vec<KafkaAclBinding>, String> {
    dbx_core::kafka_ops::kafka_describe_acls_core(&state, &connection_id, request).await
}
