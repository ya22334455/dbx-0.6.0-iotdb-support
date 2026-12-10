use crate::connection::{AppState, PoolKind};
use crate::db::nats_driver::{
    self, NatsConnection, NatsCreateStreamRequest, NatsMessage, NatsPublishRequest, NatsStreamInfo,
    NatsSubscribeOptions,
};

pub async fn nats_list_streams_core(state: &AppState, connection_id: &str) -> Result<Vec<NatsStreamInfo>, String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::list_streams(&nats).await
}

pub async fn nats_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: NatsPublishRequest,
) -> Result<(), String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::publish(&nats, request).await
}

pub async fn nats_subscribe_preview_core(
    state: &AppState,
    connection_id: &str,
    options: NatsSubscribeOptions,
) -> Result<Vec<NatsMessage>, String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::subscribe_preview(&nats, options).await
}

pub async fn nats_create_stream_core(
    state: &AppState,
    connection_id: &str,
    request: NatsCreateStreamRequest,
) -> Result<(), String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::create_stream(&nats, request).await
}

pub async fn nats_delete_stream_core(state: &AppState, connection_id: &str, stream: &str) -> Result<(), String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::delete_stream(&nats, stream).await
}

pub async fn nats_purge_stream_core(state: &AppState, connection_id: &str, stream: &str) -> Result<(), String> {
    let nats = nats_connection(state, connection_id).await?;
    nats_driver::purge_stream(&nats, stream).await
}

async fn nats_connection(state: &AppState, connection_id: &str) -> Result<NatsConnection, String> {
    state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Nats(nats) => Ok(nats.clone()),
        _ => Err("Not a NATS connection".to_string()),
    }
}
