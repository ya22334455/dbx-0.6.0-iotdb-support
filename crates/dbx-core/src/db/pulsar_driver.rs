use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct PulsarConnection {
    pub config: ConnectionConfig,
    pub admin_url: String,
    pub websocket_url: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarNamespaceInfo {
    pub tenant: String,
    pub namespace: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarTopicInfo {
    pub topic: String,
    pub short_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarMessage {
    pub message_id: String,
    pub topic: String,
    pub publish_time: Option<String>,
    pub key: Option<String>,
    pub redelivery_count: Option<i64>,
    pub payload: String,
    pub payload_encoding: String,
    pub properties: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarPublishRequest {
    pub topic: String,
    pub payload: String,
    pub key: Option<String>,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarPublishResult {
    pub message_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarPreviewOptions {
    pub topic: String,
    pub start_message_id: Option<String>,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PulsarCreateTopicRequest {
    pub topic: String,
    pub partitions: Option<u32>,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    connect_timeout: Duration,
) -> Result<PulsarConnection, String> {
    let admin_url = admin_url(config, host);
    let websocket_url = websocket_url(config, host);
    let client = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().clamp(1, 300)))
        .build()
        .map_err(|error| format!("Pulsar HTTP client build failed: {error}"))?;
    let connection = PulsarConnection { config: config.clone(), admin_url, websocket_url, client };
    test_connection(&connection).await?;
    Ok(connection)
}

pub async fn test_connection(connection: &PulsarConnection) -> Result<(), String> {
    let _ = admin_get(connection, "/admin/v2/tenants").await?;
    Ok(())
}

pub async fn list_namespaces(connection: &PulsarConnection) -> Result<Vec<PulsarNamespaceInfo>, String> {
    let tenants = admin_get(connection, "/admin/v2/tenants").await?;
    let tenants = json_string_array(&tenants, "Pulsar tenants")?;
    let mut namespaces = Vec::new();
    for tenant in tenants {
        let value = admin_get(connection, &format!("/admin/v2/namespaces/{}", percent_encode(&tenant))).await?;
        for namespace in json_string_array(&value, "Pulsar namespaces")? {
            let short = namespace.rsplit('/').next().unwrap_or(&namespace).to_string();
            namespaces.push(PulsarNamespaceInfo { tenant: tenant.clone(), namespace: short });
        }
    }
    namespaces.sort_by(|left, right| (&left.tenant, &left.namespace).cmp(&(&right.tenant, &right.namespace)));
    Ok(namespaces)
}

pub async fn list_topics(
    connection: &PulsarConnection,
    tenant: &str,
    namespace: &str,
) -> Result<Vec<PulsarTopicInfo>, String> {
    ensure_name("Pulsar tenant", tenant)?;
    ensure_name("Pulsar namespace", namespace)?;
    let path = format!("/admin/v2/persistent/{}/{}/", percent_encode(tenant), percent_encode(namespace));
    let value = admin_get(connection, &path).await?;
    let mut topics = json_string_array(&value, "Pulsar topics")?
        .into_iter()
        .map(|topic| PulsarTopicInfo { short_name: topic.rsplit('/').next().unwrap_or(&topic).to_string(), topic })
        .collect::<Vec<_>>();
    topics.sort_by(|left, right| {
        left.topic.to_lowercase().cmp(&right.topic.to_lowercase()).then(left.topic.cmp(&right.topic))
    });
    Ok(topics)
}

pub async fn create_topic(connection: &PulsarConnection, request: PulsarCreateTopicRequest) -> Result<(), String> {
    let topic = PulsarTopicParts::parse(&request.topic)?;
    let path = topic.admin_path();
    if let Some(partitions) = request.partitions.filter(|value| *value > 0) {
        admin_put_json(connection, &format!("{path}/partitions"), serde_json::json!(partitions)).await?;
    } else {
        admin_put_empty(connection, &path).await?;
    }
    Ok(())
}

pub async fn delete_topic(connection: &PulsarConnection, topic: &str) -> Result<(), String> {
    let topic = PulsarTopicParts::parse(topic)?;
    admin_delete(connection, &topic.admin_path()).await
}

pub async fn publish(
    connection: &PulsarConnection,
    request: PulsarPublishRequest,
) -> Result<PulsarPublishResult, String> {
    let topic = PulsarTopicParts::parse(&request.topic)?;
    let url = websocket_endpoint(connection, "producer", &topic, None);
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|error| format!("Pulsar producer WebSocket failed: {error}"))?;
    let payload = serde_json::json!({
        "payload": base64::engine::general_purpose::STANDARD.encode(request.payload.as_bytes()),
        "properties": request.properties,
        "key": request.key,
        "context": "dbx",
    });
    socket
        .send(WsMessage::Text(payload.to_string().into()))
        .await
        .map_err(|error| format!("Pulsar WebSocket send failed: {error}"))?;
    let response = socket
        .next()
        .await
        .ok_or_else(|| "Pulsar producer WebSocket closed before ack".to_string())?
        .map_err(|error| format!("Pulsar WebSocket receive failed: {error}"))?;
    let text = response.into_text().map_err(|error| format!("Pulsar producer ack was not text: {error}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("Pulsar producer ack JSON parse failed: {error}"))?;
    let result = json.get("result").and_then(serde_json::Value::as_str).unwrap_or_default();
    if result != "ok" {
        return Err(format!("Pulsar publish failed: {json}"));
    }
    Ok(PulsarPublishResult {
        message_id: json.get("messageId").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
    })
}

pub async fn preview_messages(
    connection: &PulsarConnection,
    options: PulsarPreviewOptions,
) -> Result<Vec<PulsarMessage>, String> {
    let topic = PulsarTopicParts::parse(&options.topic)?;
    let start = options.start_message_id.as_deref().filter(|value| !value.trim().is_empty()).unwrap_or("earliest");
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(3000).clamp(100, 60_000));
    let url = websocket_endpoint(connection, "reader", &topic, Some(&format!("messageId={}", percent_encode(start))));
    let (mut socket, _) = tokio_tungstenite::connect_async(url)
        .await
        .map_err(|error| format!("Pulsar reader WebSocket failed: {error}"))?;
    let deadline = tokio::time::Instant::now() + timeout;
    let mut messages = Vec::with_capacity(limit.min(64));
    while messages.len() < limit {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let Some(message) = tokio::time::timeout(remaining, socket.next())
            .await
            .map_err(|_| "Pulsar reader preview timed out".to_string())?
        else {
            break;
        };
        let message = message.map_err(|error| format!("Pulsar reader receive failed: {error}"))?;
        let text = message.into_text().map_err(|error| format!("Pulsar reader message was not text: {error}"))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| format!("Pulsar reader JSON parse failed: {error}"))?;
        let message_id = json.get("messageId").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
        if !message_id.is_empty() {
            let _ =
                socket.send(WsMessage::Text(serde_json::json!({ "messageId": message_id }).to_string().into())).await;
        }
        messages.push(pulsar_message_to_view(&topic.full_name(), json));
    }
    Ok(messages)
}

async fn admin_get(connection: &PulsarConnection, path: &str) -> Result<serde_json::Value, String> {
    let response = auth(connection, connection.client.get(format!("{}{}", connection.admin_url, path)))
        .send()
        .await
        .map_err(|error| format!("Pulsar admin request failed: {error}"))?;
    admin_response(response).await
}

async fn admin_put_empty(connection: &PulsarConnection, path: &str) -> Result<(), String> {
    let response = auth(connection, connection.client.put(format!("{}{}", connection.admin_url, path)))
        .send()
        .await
        .map_err(|error| format!("Pulsar admin request failed: {error}"))?;
    admin_unit_response(response).await
}

async fn admin_put_json(connection: &PulsarConnection, path: &str, payload: serde_json::Value) -> Result<(), String> {
    let response = auth(connection, connection.client.put(format!("{}{}", connection.admin_url, path)).json(&payload))
        .send()
        .await
        .map_err(|error| format!("Pulsar admin request failed: {error}"))?;
    admin_unit_response(response).await
}

async fn admin_delete(connection: &PulsarConnection, path: &str) -> Result<(), String> {
    let response = auth(connection, connection.client.delete(format!("{}{}", connection.admin_url, path)))
        .send()
        .await
        .map_err(|error| format!("Pulsar admin request failed: {error}"))?;
    admin_unit_response(response).await
}

fn auth(connection: &PulsarConnection, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if !connection.config.password.is_empty() && connection.config.username.is_empty() {
        request.bearer_auth(&connection.config.password)
    } else if !connection.config.username.is_empty() {
        request.basic_auth(&connection.config.username, Some(&connection.config.password))
    } else {
        request
    }
}

async fn admin_response(response: reqwest::Response) -> Result<serde_json::Value, String> {
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!("Pulsar admin API returned {status}. Response: {body}"));
    }
    if body.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&body).map_err(|error| format!("Pulsar admin JSON parse failed: {error}"))
}

async fn admin_unit_response(response: reqwest::Response) -> Result<(), String> {
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if status.is_success() {
        Ok(())
    } else {
        Err(format!("Pulsar admin API returned {status}. Response: {body}"))
    }
}

fn json_string_array(value: &serde_json::Value, label: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{label} response is not an array"))?
        .iter()
        .map(|item| {
            item.as_str().map(ToString::to_string).ok_or_else(|| format!("{label} response contains a non-string item"))
        })
        .collect()
}

fn pulsar_message_to_view(topic: &str, value: serde_json::Value) -> PulsarMessage {
    let payload_base64 = value.get("payload").and_then(serde_json::Value::as_str).unwrap_or_default();
    let bytes = base64::engine::general_purpose::STANDARD.decode(payload_base64).unwrap_or_default();
    PulsarMessage {
        message_id: value.get("messageId").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
        topic: topic.to_string(),
        publish_time: value.get("publishTime").and_then(serde_json::Value::as_str).map(ToString::to_string),
        key: value.get("key").and_then(serde_json::Value::as_str).map(ToString::to_string),
        redelivery_count: value.get("redeliveryCount").and_then(serde_json::Value::as_i64),
        payload: bytes_to_display(&bytes),
        payload_encoding: payload_encoding(&bytes),
        properties: value.get("properties").cloned().unwrap_or(serde_json::Value::Null),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PulsarTopicParts {
    tenant: String,
    namespace: String,
    topic: String,
}

impl PulsarTopicParts {
    fn parse(value: &str) -> Result<Self, String> {
        ensure_name("Pulsar topic", value)?;
        let trimmed = value.trim();
        let stripped = trimmed.strip_prefix("persistent://").unwrap_or(trimmed);
        let mut parts = stripped.split('/');
        let tenant = parts.next().unwrap_or_default();
        let namespace = parts.next().unwrap_or_default();
        let topic = parts.next().unwrap_or_default();
        if tenant.is_empty() || namespace.is_empty() || topic.is_empty() || parts.next().is_some() {
            return Err(
                "Pulsar topic must be persistent://tenant/namespace/topic or tenant/namespace/topic".to_string()
            );
        }
        Ok(Self { tenant: tenant.to_string(), namespace: namespace.to_string(), topic: topic.to_string() })
    }

    fn full_name(&self) -> String {
        format!("persistent://{}/{}/{}", self.tenant, self.namespace, self.topic)
    }

    fn admin_path(&self) -> String {
        format!(
            "/admin/v2/persistent/{}/{}/{}",
            percent_encode(&self.tenant),
            percent_encode(&self.namespace),
            percent_encode(&self.topic)
        )
    }
}

fn websocket_endpoint(
    connection: &PulsarConnection,
    endpoint: &str,
    topic: &PulsarTopicParts,
    query: Option<&str>,
) -> String {
    let token = if connection.config.username.is_empty() && !connection.config.password.is_empty() {
        Some(format!("token={}", percent_encode(&connection.config.password)))
    } else {
        None
    };
    let mut query_parts = Vec::new();
    if let Some(query) = query.filter(|value| !value.is_empty()) {
        query_parts.push(query.to_string());
    }
    if let Some(token) = token {
        query_parts.push(token);
    }
    let suffix = if query_parts.is_empty() { String::new() } else { format!("?{}", query_parts.join("&")) };
    format!(
        "{}/ws/v2/{}/persistent/{}/{}/{}{}",
        connection.websocket_url,
        endpoint,
        percent_encode(&topic.tenant),
        percent_encode(&topic.namespace),
        percent_encode(&topic.topic),
        suffix
    )
}

fn admin_url(config: &ConnectionConfig, host: &str) -> String {
    if let Some(value) = url_param(config, &["admin_url", "adminUrl", "web_url", "webUrl"]) {
        return value.trim_end_matches('/').to_string();
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let port = url_param(config, &["admin_port", "adminPort", "web_port", "webPort"])
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(if config.ssl { 8443 } else { 8080 });
    format!("{scheme}://{host}:{port}")
}

fn websocket_url(config: &ConnectionConfig, host: &str) -> String {
    if let Some(value) = url_param(config, &["websocket_url", "websocketUrl", "ws_url", "wsUrl"]) {
        return value.trim_end_matches('/').to_string();
    }
    let scheme = if config.ssl { "wss" } else { "ws" };
    let port = url_param(config, &["websocket_port", "websocketPort", "ws_port", "wsPort"])
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(if config.ssl { 8443 } else { 8080 });
    format!("{scheme}://{host}:{port}")
}

fn url_param(config: &ConnectionConfig, keys: &[&str]) -> Option<String> {
    let params = config.url_params.as_deref()?.trim().trim_start_matches('?');
    if params.is_empty() {
        return None;
    }
    for item in params.split('&') {
        let Some((key, value)) = item.split_once('=') else {
            continue;
        };
        if keys.iter().any(|candidate| key.eq_ignore_ascii_case(candidate)) {
            return Some(value.to_string());
        }
    }
    None
}

fn payload_encoding(bytes: &[u8]) -> String {
    if std::str::from_utf8(bytes).is_ok() {
        "utf8".to_string()
    } else {
        "hex".to_string()
    }
}

fn bytes_to_display(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(value) => value.to_string(),
        Err(_) => format!("0x{}", crate::db::hex_encode(bytes)),
    }
}

fn percent_encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn ensure_name(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is required"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "pulsar".to_string(),
            name: "Pulsar".to_string(),
            db_type: DatabaseType::Pulsar,
            driver_profile: None,
            driver_label: None,
            url_params: Some("adminUrl=http://pulsar.local:8080&websocketUrl=ws://pulsar.local:8080".to_string()),
            host: "127.0.0.1".to_string(),
            port: 6650,
            username: String::new(),
            password: String::new(),
            database: None,
            visible_databases: None,
            attached_databases: Vec::new(),
            color: None,
            environment: None,
            transport_layers: Vec::new(),
            connect_timeout_secs: 5,
            query_timeout_secs: 30,
            ssl: false,
            ca_cert_path: String::new(),
            sysdba: false,
            oracle_connection_type: None,
            connection_string: None,
            redis_connection_mode: None,
            redis_sentinel_master: String::new(),
            redis_sentinel_nodes: String::new(),
            redis_sentinel_username: String::new(),
            redis_sentinel_password: String::new(),
            redis_sentinel_tls: false,
            redis_cluster_nodes: String::new(),
            external_config: None,
            jdbc_driver_class: None,
            jdbc_driver_paths: Vec::new(),
            one_time: false,
        }
    }

    #[test]
    fn parses_pulsar_topic_names() {
        let topic = PulsarTopicParts::parse("persistent://public/default/orders").unwrap();
        assert_eq!(topic.admin_path(), "/admin/v2/persistent/public/default/orders");
        assert!(PulsarTopicParts::parse("orders").is_err());
    }

    #[test]
    fn url_params_override_admin_and_websocket_urls() {
        let cfg = config();
        assert_eq!(admin_url(&cfg, "ignored"), "http://pulsar.local:8080");
        assert_eq!(websocket_url(&cfg, "ignored"), "ws://pulsar.local:8080");
    }
}
