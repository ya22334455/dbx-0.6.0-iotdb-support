use crate::connection::{AppState, PoolKind};
use crate::db::pulsar_driver::{
    self, PulsarConnection, PulsarCreateTopicRequest, PulsarMessage, PulsarNamespaceInfo, PulsarPreviewOptions,
    PulsarPublishRequest, PulsarPublishResult, PulsarTopicInfo,
};

pub async fn pulsar_list_namespaces_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<PulsarNamespaceInfo>, String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::list_namespaces(&pulsar).await
}

pub async fn pulsar_list_topics_core(
    state: &AppState,
    connection_id: &str,
    tenant: &str,
    namespace: &str,
) -> Result<Vec<PulsarTopicInfo>, String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::list_topics(&pulsar, tenant, namespace).await
}

pub async fn pulsar_publish_message_core(
    state: &AppState,
    connection_id: &str,
    request: PulsarPublishRequest,
) -> Result<PulsarPublishResult, String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::publish(&pulsar, request).await
}

pub async fn pulsar_preview_messages_core(
    state: &AppState,
    connection_id: &str,
    options: PulsarPreviewOptions,
) -> Result<Vec<PulsarMessage>, String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::preview_messages(&pulsar, options).await
}

pub async fn pulsar_create_topic_core(
    state: &AppState,
    connection_id: &str,
    request: PulsarCreateTopicRequest,
) -> Result<(), String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::create_topic(&pulsar, request).await
}

pub async fn pulsar_delete_topic_core(state: &AppState, connection_id: &str, topic: &str) -> Result<(), String> {
    let pulsar = pulsar_connection(state, connection_id).await?;
    pulsar_driver::delete_topic(&pulsar, topic).await
}

async fn pulsar_connection(state: &AppState, connection_id: &str) -> Result<PulsarConnection, String> {
    state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Pulsar(pulsar) => Ok(pulsar.clone()),
        _ => Err("Not a Pulsar connection".to_string()),
    }
}
