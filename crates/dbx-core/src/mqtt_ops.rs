use crate::connection::{AppState, PoolKind};
use crate::db::mqtt_driver::{
    self, MqttBrokerStatus, MqttClearRetainedRequest, MqttClearRetainedResult, MqttConnection, MqttMessage,
    MqttPublishRequest, MqttSubscribeOptions,
};

pub async fn mqtt_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: MqttPublishRequest,
) -> Result<(), String> {
    let mqtt = mqtt_connection(state, connection_id).await?;
    mqtt_driver::publish(&mqtt, request).await
}

pub async fn mqtt_subscribe_preview_core(
    state: &AppState,
    connection_id: &str,
    options: MqttSubscribeOptions,
) -> Result<Vec<MqttMessage>, String> {
    let mqtt = mqtt_connection(state, connection_id).await?;
    mqtt_driver::subscribe_preview(&mqtt, options).await
}

pub async fn mqtt_clear_retained_core(
    state: &AppState,
    connection_id: &str,
    request: MqttClearRetainedRequest,
) -> Result<MqttClearRetainedResult, String> {
    let mqtt = mqtt_connection(state, connection_id).await?;
    mqtt_driver::clear_retained(&mqtt, request).await
}

pub async fn mqtt_broker_status_core(state: &AppState, connection_id: &str) -> Result<MqttBrokerStatus, String> {
    let mqtt = mqtt_connection(state, connection_id).await?;
    mqtt_driver::broker_status(&mqtt).await
}

async fn mqtt_connection(state: &AppState, connection_id: &str) -> Result<MqttConnection, String> {
    ensure_mqtt_connection(state, connection_id).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Mqtt(mqtt) => Ok(mqtt.clone()),
        _ => Err("Not an MQTT connection".to_string()),
    }
}

async fn ensure_mqtt_connection(state: &AppState, connection_id: &str) -> Result<(), String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())
}
