use crate::connection::{AppState, PoolKind};
use crate::db::rabbitmq_driver::{
    self, RabbitMqConnection, RabbitMqCreateExchangeRequest, RabbitMqCreateQueueRequest, RabbitMqExchangeInfo,
    RabbitMqMessage, RabbitMqPublishRequest, RabbitMqQueueInfo,
};

pub async fn rabbitmq_list_queues_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<RabbitMqQueueInfo>, String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::list_queues(&rabbitmq).await
}

pub async fn rabbitmq_list_exchanges_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<RabbitMqExchangeInfo>, String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::list_exchanges(&rabbitmq).await
}

pub async fn rabbitmq_peek_messages_core(
    state: &AppState,
    connection_id: &str,
    queue: &str,
    count: usize,
    requeue: bool,
) -> Result<Vec<RabbitMqMessage>, String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::peek_messages(&rabbitmq, queue, count, requeue).await
}

pub async fn rabbitmq_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: RabbitMqPublishRequest,
) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::publish(&rabbitmq, request).await
}

pub async fn rabbitmq_create_queue_core(
    state: &AppState,
    connection_id: &str,
    request: RabbitMqCreateQueueRequest,
) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::create_queue(&rabbitmq, request).await
}

pub async fn rabbitmq_delete_queue_core(state: &AppState, connection_id: &str, queue: &str) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::delete_queue(&rabbitmq, queue).await
}

pub async fn rabbitmq_purge_queue_core(state: &AppState, connection_id: &str, queue: &str) -> Result<u32, String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::purge_queue(&rabbitmq, queue).await
}

pub async fn rabbitmq_create_exchange_core(
    state: &AppState,
    connection_id: &str,
    request: RabbitMqCreateExchangeRequest,
) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::create_exchange(&rabbitmq, request).await
}

pub async fn rabbitmq_delete_exchange_core(
    state: &AppState,
    connection_id: &str,
    exchange: &str,
) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::delete_exchange(&rabbitmq, exchange).await
}

pub async fn rabbitmq_bind_queue_core(
    state: &AppState,
    connection_id: &str,
    queue: &str,
    exchange: &str,
    routing_key: &str,
) -> Result<(), String> {
    let rabbitmq = rabbitmq_connection(state, connection_id).await?;
    rabbitmq_driver::bind_queue(&rabbitmq, queue, exchange, routing_key).await
}

async fn rabbitmq_connection(state: &AppState, connection_id: &str) -> Result<RabbitMqConnection, String> {
    ensure_rabbitmq_connection(state, connection_id).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::RabbitMq(rabbitmq) => Ok(rabbitmq.clone()),
        _ => Err("Not a RabbitMQ connection".to_string()),
    }
}

async fn ensure_rabbitmq_connection(state: &AppState, connection_id: &str) -> Result<(), String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())
}
