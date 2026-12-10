use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::mqtt_driver::{
    MqttBrokerStatus, MqttClearRetainedRequest, MqttClearRetainedResult, MqttMessage, MqttPublishRequest,
    MqttSubscribeOptions,
};

#[tauri::command]
pub async fn mqtt_publish_message(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: MqttPublishRequest,
) -> Result<(), String> {
    dbx_core::mqtt_ops::mqtt_publish_message_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn mqtt_subscribe_preview(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: MqttSubscribeOptions,
) -> Result<Vec<MqttMessage>, String> {
    dbx_core::mqtt_ops::mqtt_subscribe_preview_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn mqtt_clear_retained(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: MqttClearRetainedRequest,
) -> Result<MqttClearRetainedResult, String> {
    dbx_core::mqtt_ops::mqtt_clear_retained_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn mqtt_broker_status(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<MqttBrokerStatus, String> {
    dbx_core::mqtt_ops::mqtt_broker_status_core(&state, &connection_id).await
}
