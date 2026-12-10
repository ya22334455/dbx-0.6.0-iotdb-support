use crate::connection::{AppState, PoolKind};
use crate::db::kafka_driver::{
    self, KafkaAclBinding, KafkaBrokerInfo, KafkaClusterHealth, KafkaClusterHealthOptions, KafkaConfigEntry,
    KafkaConnection, KafkaConsumeOptions, KafkaConsumerGroupInfo, KafkaConsumerGroupLag, KafkaConsumerGroupLagQuery,
    KafkaCreateTopicRequest, KafkaDescribeAclsRequest, KafkaMessage, KafkaOffsetResetRequest, KafkaOffsetResetResult,
    KafkaProduceRequest, KafkaProduceResult, KafkaReplayRequest, KafkaReplayResult, KafkaTopicConfigEntry,
    KafkaTopicInfo, KafkaTopicMetadata,
};

pub async fn kafka_list_topics_core(state: &AppState, connection_id: &str) -> Result<Vec<KafkaTopicInfo>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::list_topics(&kafka).await
}

pub async fn kafka_topic_metadata_core(
    state: &AppState,
    connection_id: &str,
    topic: &str,
) -> Result<KafkaTopicMetadata, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::topic_metadata(&kafka, topic).await
}

pub async fn kafka_topic_configs_core(
    state: &AppState,
    connection_id: &str,
    topic: &str,
) -> Result<Vec<KafkaTopicConfigEntry>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::topic_configs(&kafka, topic).await
}

pub async fn kafka_list_brokers_core(state: &AppState, connection_id: &str) -> Result<Vec<KafkaBrokerInfo>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::list_brokers(&kafka).await
}

pub async fn kafka_broker_configs_core(
    state: &AppState,
    connection_id: &str,
    broker_id: i32,
) -> Result<Vec<KafkaConfigEntry>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::broker_configs(&kafka, broker_id).await
}

pub async fn kafka_cluster_health_core(
    state: &AppState,
    connection_id: &str,
    options: KafkaClusterHealthOptions,
) -> Result<KafkaClusterHealth, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::cluster_health(&kafka, options).await
}

pub async fn kafka_describe_acls_core(
    state: &AppState,
    connection_id: &str,
    request: KafkaDescribeAclsRequest,
) -> Result<Vec<KafkaAclBinding>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::describe_acls(&kafka, request).await
}

pub async fn kafka_consume_preview_core(
    state: &AppState,
    connection_id: &str,
    options: KafkaConsumeOptions,
) -> Result<Vec<KafkaMessage>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::consume_preview(&kafka, options).await
}

pub async fn kafka_produce_message_core(
    state: &AppState,
    connection_id: &str,
    request: KafkaProduceRequest,
) -> Result<KafkaProduceResult, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::produce_message(&kafka, request).await
}

pub async fn kafka_create_topic_core(
    state: &AppState,
    connection_id: &str,
    request: KafkaCreateTopicRequest,
) -> Result<(), String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::create_topic(&kafka, request).await
}

pub async fn kafka_delete_topic_core(state: &AppState, connection_id: &str, topic: &str) -> Result<(), String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::delete_topic(&kafka, topic).await
}

pub async fn kafka_list_consumer_groups_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<KafkaConsumerGroupInfo>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::list_consumer_groups(&kafka).await
}

pub async fn kafka_consumer_group_lags_core(
    state: &AppState,
    connection_id: &str,
    query: KafkaConsumerGroupLagQuery,
) -> Result<Vec<KafkaConsumerGroupLag>, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::consumer_group_lags(&kafka, query).await
}

pub async fn kafka_reset_consumer_offsets_core(
    state: &AppState,
    connection_id: &str,
    request: KafkaOffsetResetRequest,
) -> Result<KafkaOffsetResetResult, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::reset_consumer_offsets(&kafka, request).await
}

pub async fn kafka_replay_messages_core(
    state: &AppState,
    connection_id: &str,
    request: KafkaReplayRequest,
) -> Result<KafkaReplayResult, String> {
    let kafka = kafka_connection(state, connection_id).await?;
    kafka_driver::replay_messages(&kafka, request).await
}

async fn kafka_connection(state: &AppState, connection_id: &str) -> Result<KafkaConnection, String> {
    ensure_kafka_connection(state, connection_id).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Kafka(kafka) => Ok(kafka.clone()),
        _ => Err("Not a Kafka connection".to_string()),
    }
}

async fn ensure_kafka_connection(state: &AppState, connection_id: &str) -> Result<(), String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())
}
