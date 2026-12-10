use crate::connection::{AppState, PoolKind};
use crate::db::activemq_driver::{
    self, ActiveMqConnection, ActiveMqCreateDestinationRequest, ActiveMqDestinationInfo, ActiveMqMessage,
    ActiveMqPublishRequest, ActiveMqSubscribeOptions,
};

pub async fn activemq_list_destinations_core(
    state: &AppState,
    connection_id: &str,
    destination_type: &str,
) -> Result<Vec<ActiveMqDestinationInfo>, String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::list_destinations(&activemq, destination_type).await
}

pub async fn activemq_browse_messages_core(
    state: &AppState,
    connection_id: &str,
    destination_type: &str,
    destination: &str,
    limit: usize,
) -> Result<Vec<ActiveMqMessage>, String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::browse_messages(&activemq, destination_type, destination, limit).await
}

pub async fn activemq_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: ActiveMqPublishRequest,
) -> Result<(), String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::publish(&activemq, request).await
}

pub async fn activemq_subscribe_preview_core(
    state: &AppState,
    connection_id: &str,
    options: ActiveMqSubscribeOptions,
) -> Result<Vec<ActiveMqMessage>, String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::subscribe_preview(&activemq, options).await
}

pub async fn activemq_create_destination_core(
    state: &AppState,
    connection_id: &str,
    request: ActiveMqCreateDestinationRequest,
) -> Result<(), String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::create_destination(&activemq, request).await
}

pub async fn activemq_delete_destination_core(
    state: &AppState,
    connection_id: &str,
    destination_type: &str,
    destination: &str,
) -> Result<(), String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::delete_destination(&activemq, destination_type, destination).await
}

pub async fn activemq_purge_queue_core(state: &AppState, connection_id: &str, queue: &str) -> Result<(), String> {
    let activemq = activemq_connection(state, connection_id).await?;
    activemq_driver::purge_queue(&activemq, queue).await
}

async fn activemq_connection(state: &AppState, connection_id: &str) -> Result<ActiveMqConnection, String> {
    ensure_activemq_connection(state, connection_id).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::ActiveMq(activemq) => Ok(activemq.clone()),
        _ => Err("Not an ActiveMQ connection".to_string()),
    }
}

async fn ensure_activemq_connection(state: &AppState, connection_id: &str) -> Result<(), String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())
}
