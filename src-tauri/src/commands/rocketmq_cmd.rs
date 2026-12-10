use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::rocketmq_driver::{
    RocketMqCreateTopicRequest, RocketMqMessage, RocketMqPreviewOptions, RocketMqPublishRequest, RocketMqTopicInfo,
};

#[tauri::command]
pub async fn rocketmq_list_topics(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<RocketMqTopicInfo>, String> {
    dbx_core::rocketmq_ops::rocketmq_list_topics_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn rocketmq_preview_messages(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: RocketMqPreviewOptions,
) -> Result<Vec<RocketMqMessage>, String> {
    dbx_core::rocketmq_ops::rocketmq_preview_messages_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn rocketmq_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: RocketMqPublishRequest,
) -> Result<serde_json::Value, String> {
    dbx_core::rocketmq_ops::rocketmq_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn rocketmq_create_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: RocketMqCreateTopicRequest,
) -> Result<(), String> {
    dbx_core::rocketmq_ops::rocketmq_create_topic_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn rocketmq_delete_topic(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    topic: String,
    cluster_name: Option<String>,
) -> Result<(), String> {
    dbx_core::rocketmq_ops::rocketmq_delete_topic_core(&state, &connection_id, &topic, cluster_name.as_deref()).await
}
