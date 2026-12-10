use crate::connection::{AppState, PoolKind};
use crate::db::rocketmq_driver::{
    self, RocketMqConnection, RocketMqCreateTopicRequest, RocketMqMessage, RocketMqPreviewOptions,
    RocketMqPublishRequest, RocketMqTopicInfo,
};

pub async fn rocketmq_list_topics_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<RocketMqTopicInfo>, String> {
    let rocketmq = rocketmq_connection(state, connection_id).await?;
    rocketmq_driver::list_topics(&rocketmq).await
}

pub async fn rocketmq_preview_messages_core(
    state: &AppState,
    connection_id: &str,
    options: RocketMqPreviewOptions,
) -> Result<Vec<RocketMqMessage>, String> {
    let rocketmq = rocketmq_connection(state, connection_id).await?;
    rocketmq_driver::preview_messages(&rocketmq, options).await
}

pub async fn rocketmq_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: RocketMqPublishRequest,
) -> Result<serde_json::Value, String> {
    let rocketmq = rocketmq_connection(state, connection_id).await?;
    rocketmq_driver::publish(&rocketmq, request).await
}

pub async fn rocketmq_create_topic_core(
    state: &AppState,
    connection_id: &str,
    request: RocketMqCreateTopicRequest,
) -> Result<(), String> {
    let rocketmq = rocketmq_connection(state, connection_id).await?;
    rocketmq_driver::create_topic(&rocketmq, request).await
}

pub async fn rocketmq_delete_topic_core(
    state: &AppState,
    connection_id: &str,
    topic: &str,
    cluster_name: Option<&str>,
) -> Result<(), String> {
    let rocketmq = rocketmq_connection(state, connection_id).await?;
    rocketmq_driver::delete_topic(&rocketmq, topic, cluster_name).await
}

async fn rocketmq_connection(state: &AppState, connection_id: &str) -> Result<RocketMqConnection, String> {
    state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::RocketMq(rocketmq) => Ok(rocketmq.clone()),
        _ => Err("Not a RocketMQ connection".to_string()),
    }
}
