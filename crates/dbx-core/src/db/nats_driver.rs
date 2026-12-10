use std::time::Duration;

use async_nats::jetstream;
use async_nats::jetstream::stream::RawMessageErrorKind;
use futures::StreamExt;
use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct NatsConnection {
    pub client: async_nats::Client,
    pub config: ConnectionConfig,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsHeader {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsStreamInfo {
    pub name: String,
    pub subjects: Vec<String>,
    pub messages: u64,
    pub bytes: u64,
    pub consumers: usize,
    pub first_sequence: u64,
    pub last_sequence: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsMessage {
    pub sequence: Option<u64>,
    pub subject: String,
    pub reply: Option<String>,
    pub timestamp: Option<String>,
    pub payload: String,
    pub payload_encoding: String,
    pub headers: Vec<NatsHeader>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsPublishRequest {
    pub subject: String,
    pub payload: String,
    pub headers: Vec<NatsHeader>,
    pub jetstream_ack: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsSubscribeOptions {
    pub subject: String,
    pub stream: Option<String>,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NatsCreateStreamRequest {
    pub name: String,
    pub subjects: Vec<String>,
    pub storage: Option<String>,
    pub retention: Option<String>,
    pub max_messages: Option<i64>,
    pub max_bytes: Option<i64>,
    pub replicas: Option<usize>,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<NatsConnection, String> {
    let url = nats_url(config, host, port);
    let mut options = if !config.username.is_empty() {
        async_nats::ConnectOptions::with_user_and_password(config.username.clone(), config.password.clone())
    } else if !config.password.is_empty() {
        async_nats::ConnectOptions::with_token(config.password.clone())
    } else {
        async_nats::ConnectOptions::new()
    };
    options = options.require_tls(config.ssl);
    let client = tokio::time::timeout(connect_timeout, options.connect(url.clone()))
        .await
        .map_err(|_| format!("NATS connection timed out after {}s", connect_timeout.as_secs()))?
        .map_err(|error| format!("NATS connection failed: {error}"))?;
    client.flush().await.map_err(|error| format!("NATS flush failed: {error}"))?;
    Ok(NatsConnection { client, config: config.clone(), url })
}

pub async fn test_connection(connection: &NatsConnection) -> Result<(), String> {
    connection.client.flush().await.map_err(|error| format!("NATS flush failed: {error}"))
}

pub async fn list_streams(connection: &NatsConnection) -> Result<Vec<NatsStreamInfo>, String> {
    let context = jetstream::new(connection.client.clone());
    let mut streams = context.streams();
    let mut items = Vec::new();
    while let Some(info) = streams.next().await {
        let info = info.map_err(|error| format!("NATS JetStream list streams failed: {error}"))?;
        items.push(stream_info_to_view(info));
    }
    items.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(items)
}

pub async fn publish(connection: &NatsConnection, request: NatsPublishRequest) -> Result<(), String> {
    ensure_name("NATS subject", &request.subject)?;
    let headers = header_map(request.headers)?;
    if request.jetstream_ack {
        let context = jetstream::new(connection.client.clone());
        let ack = if headers.is_empty() {
            context.publish(request.subject, request.payload.into()).await
        } else {
            context.publish_with_headers(request.subject, headers, request.payload.into()).await
        }
        .map_err(|error| format!("NATS JetStream publish failed: {error}"))?;
        ack.await.map_err(|error| format!("NATS JetStream publish ack failed: {error}"))?;
    } else if headers.is_empty() {
        connection
            .client
            .publish(request.subject, request.payload.into())
            .await
            .map_err(|error| format!("NATS publish failed: {error}"))?;
        connection.client.flush().await.map_err(|error| format!("NATS flush failed: {error}"))?;
    } else {
        connection
            .client
            .publish_with_headers(request.subject, headers, request.payload.into())
            .await
            .map_err(|error| format!("NATS publish failed: {error}"))?;
        connection.client.flush().await.map_err(|error| format!("NATS flush failed: {error}"))?;
    }
    Ok(())
}

pub async fn subscribe_preview(
    connection: &NatsConnection,
    options: NatsSubscribeOptions,
) -> Result<Vec<NatsMessage>, String> {
    if let Some(stream) = options.stream.as_deref().filter(|value| !value.trim().is_empty()) {
        return stream_messages_preview(connection, stream, &options).await;
    }
    ensure_name("NATS subject", &options.subject)?;
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(3000).clamp(100, 60_000));
    let mut subscriber = connection
        .client
        .subscribe(options.subject)
        .await
        .map_err(|error| format!("NATS subscribe failed: {error}"))?;
    let deadline = tokio::time::Instant::now() + timeout;
    let mut messages = Vec::with_capacity(limit.min(64));
    while messages.len() < limit {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, subscriber.next()).await {
            Ok(Some(message)) => messages.push(message_to_view(message)),
            Ok(None) | Err(_) => break,
        }
    }
    Ok(messages)
}

pub async fn stream_messages_preview(
    connection: &NatsConnection,
    stream_name: &str,
    options: &NatsSubscribeOptions,
) -> Result<Vec<NatsMessage>, String> {
    ensure_name("NATS stream", stream_name)?;
    let subject = options.subject.trim();
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(3000).clamp(100, 60_000));
    let context = jetstream::new(connection.client.clone());
    let mut stream =
        context.get_stream(stream_name).await.map_err(|error| format!("NATS get stream failed: {error}"))?;
    let info = stream.info().await.map_err(|error| format!("NATS stream info failed: {error}"))?.clone();
    if info.state.messages == 0 || info.state.first_sequence == 0 || info.state.last_sequence == 0 {
        return Ok(Vec::new());
    }

    let mut sequence = info.state.first_sequence;
    let mut messages = Vec::with_capacity(limit.min(64));
    let deadline = tokio::time::Instant::now() + timeout;
    while sequence <= info.state.last_sequence && messages.len() < limit {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let read_all_subjects = subject.is_empty() || subject == ">";
        let result = if read_all_subjects {
            tokio::time::timeout(remaining, stream.get_raw_message(sequence)).await
        } else {
            tokio::time::timeout(remaining, stream.get_first_raw_message_by_subject(subject, sequence)).await
        };
        let result = match result {
            Ok(result) => result,
            Err(_) => break,
        };
        match result {
            Ok(message) => {
                sequence = message.sequence.saturating_add(1);
                messages.push(stream_message_to_view(message));
            }
            Err(error) if error.kind() == RawMessageErrorKind::NoMessageFound => {
                if read_all_subjects {
                    sequence = sequence.saturating_add(1);
                } else {
                    break;
                }
            }
            Err(error) => return Err(format!("NATS stream message preview failed: {error}")),
        }
    }
    Ok(messages)
}

pub async fn create_stream(connection: &NatsConnection, request: NatsCreateStreamRequest) -> Result<(), String> {
    ensure_name("NATS stream", &request.name)?;
    if request.subjects.is_empty() {
        return Err("NATS stream subjects are required".to_string());
    }
    for subject in &request.subjects {
        ensure_name("NATS stream subject", subject)?;
    }
    let context = jetstream::new(connection.client.clone());
    let config = jetstream::stream::Config {
        name: request.name,
        subjects: request.subjects,
        storage: storage_type(request.storage.as_deref())?,
        retention: retention_policy(request.retention.as_deref())?,
        max_messages: request.max_messages.unwrap_or(-1),
        max_bytes: request.max_bytes.unwrap_or(-1),
        num_replicas: request.replicas.unwrap_or(1).clamp(1, 5),
        ..Default::default()
    };
    context.create_stream(config).await.map_err(|error| format!("NATS create stream failed: {error}"))?;
    Ok(())
}

pub async fn delete_stream(connection: &NatsConnection, stream: &str) -> Result<(), String> {
    ensure_name("NATS stream", stream)?;
    let context = jetstream::new(connection.client.clone());
    context.delete_stream(stream).await.map_err(|error| format!("NATS delete stream failed: {error}"))?;
    Ok(())
}

pub async fn purge_stream(connection: &NatsConnection, stream: &str) -> Result<(), String> {
    ensure_name("NATS stream", stream)?;
    let context = jetstream::new(connection.client.clone());
    let stream = context.get_stream(stream).await.map_err(|error| format!("NATS get stream failed: {error}"))?;
    stream.purge().await.map_err(|error| format!("NATS purge stream failed: {error}"))?;
    Ok(())
}

fn nats_url(config: &ConnectionConfig, host: &str, port: u16) -> String {
    url_param(config, &["servers", "server", "url", "natsUrl"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{}://{}:{}", if config.ssl { "tls" } else { "nats" }, host, port))
}

fn stream_info_to_view(info: jetstream::stream::Info) -> NatsStreamInfo {
    NatsStreamInfo {
        name: info.config.name,
        subjects: info.config.subjects,
        messages: info.state.messages,
        bytes: info.state.bytes,
        consumers: info.state.consumer_count,
        first_sequence: info.state.first_sequence,
        last_sequence: info.state.last_sequence,
    }
}

fn message_to_view(message: async_nats::Message) -> NatsMessage {
    NatsMessage {
        sequence: None,
        subject: message.subject.to_string(),
        reply: message.reply.map(|reply| reply.to_string()),
        timestamp: None,
        payload: bytes_to_display(&message.payload),
        payload_encoding: payload_encoding(&message.payload),
        headers: headers_to_view(message.headers),
    }
}

fn stream_message_to_view(message: jetstream::message::StreamMessage) -> NatsMessage {
    let headers = headers_to_view(Some(message.headers));
    NatsMessage {
        sequence: Some(message.sequence),
        subject: message.subject.to_string(),
        reply: None,
        timestamp: Some(message.time.to_string()),
        payload: bytes_to_display(&message.payload),
        payload_encoding: payload_encoding(&message.payload),
        headers,
    }
}

fn header_map(headers: Vec<NatsHeader>) -> Result<async_nats::HeaderMap, String> {
    let mut map = async_nats::HeaderMap::new();
    for header in headers {
        ensure_name("NATS header key", &header.key)?;
        map.append(header.key, header.value);
    }
    Ok(map)
}

fn headers_to_view(headers: Option<async_nats::HeaderMap>) -> Vec<NatsHeader> {
    let Some(headers) = headers else {
        return Vec::new();
    };
    let mut values = Vec::new();
    for (key, header_values) in headers.iter() {
        for value in header_values {
            values.push(NatsHeader { key: key.to_string(), value: value.to_string() });
        }
    }
    values
}

fn storage_type(value: Option<&str>) -> Result<jetstream::stream::StorageType, String> {
    match value.unwrap_or("file").trim().to_ascii_lowercase().as_str() {
        "" | "file" => Ok(jetstream::stream::StorageType::File),
        "memory" => Ok(jetstream::stream::StorageType::Memory),
        other => Err(format!("Unsupported NATS stream storage type: {other}")),
    }
}

fn retention_policy(value: Option<&str>) -> Result<jetstream::stream::RetentionPolicy, String> {
    match value.unwrap_or("limits").trim().to_ascii_lowercase().as_str() {
        "" | "limits" => Ok(jetstream::stream::RetentionPolicy::Limits),
        "interest" => Ok(jetstream::stream::RetentionPolicy::Interest),
        "workqueue" | "work_queue" | "work-queue" => Ok(jetstream::stream::RetentionPolicy::WorkQueue),
        other => Err(format!("Unsupported NATS stream retention policy: {other}")),
    }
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
            id: "nats".to_string(),
            name: "NATS".to_string(),
            db_type: DatabaseType::Nats,
            driver_profile: None,
            driver_label: None,
            url_params: Some("servers=nats://a:4222,nats://b:4222".to_string()),
            host: "127.0.0.1".to_string(),
            port: 4222,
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
    fn nats_url_can_use_servers_param() {
        assert_eq!(nats_url(&config(), "ignored", 4222), "nats://a:4222,nats://b:4222");
    }

    #[test]
    fn parses_stream_storage_and_retention() {
        assert_eq!(storage_type(Some("memory")).unwrap(), jetstream::stream::StorageType::Memory);
        assert_eq!(retention_policy(Some("work_queue")).unwrap(), jetstream::stream::RetentionPolicy::WorkQueue);
    }
}
