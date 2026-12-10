use std::time::Duration;

use futures::{stream, StreamExt, TryStreamExt};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::models::connection::ConnectionConfig;

const ACTIVEMQ_STATS_CONCURRENCY: usize = 4;

#[derive(Clone)]
pub struct ActiveMqConnection {
    pub config: ConnectionConfig,
    pub jolokia_url: String,
    pub broker_name: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMqDestinationInfo {
    pub name: String,
    pub destination_type: String,
    pub queue_size: i64,
    pub consumer_count: i64,
    pub enqueue_count: i64,
    pub dequeue_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMqMessage {
    pub message_id: String,
    pub destination: String,
    pub payload: String,
    pub properties: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMqSubscribeOptions {
    pub destination_type: String,
    pub destination: String,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMqPublishRequest {
    pub destination_type: String,
    pub destination: String,
    pub payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveMqCreateDestinationRequest {
    pub destination_type: String,
    pub destination: String,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    connect_timeout: Duration,
) -> Result<ActiveMqConnection, String> {
    let jolokia_url = jolokia_url(config, host);
    let broker_name = url_param(config, &["broker_name", "brokerName", "broker"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "localhost".to_string());
    let client = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().clamp(1, 300)))
        .build()
        .map_err(|error| format!("ActiveMQ Jolokia client build failed: {error}"))?;
    let connection = ActiveMqConnection { config: config.clone(), jolokia_url, broker_name, client };
    test_connection(&connection).await?;
    Ok(connection)
}

pub async fn test_connection(connection: &ActiveMqConnection) -> Result<(), String> {
    let object = broker_object(connection);
    let payload = serde_json::json!({
        "type": "read",
        "mbean": object,
        "attribute": "BrokerName",
    });
    let value = jolokia_request(connection, payload).await?;
    if value.as_str().unwrap_or_default().is_empty() {
        return Err("ActiveMQ Jolokia did not return BrokerName".to_string());
    }
    Ok(())
}

pub async fn list_destinations(
    connection: &ActiveMqConnection,
    destination_type: &str,
) -> Result<Vec<ActiveMqDestinationInfo>, String> {
    let destination_type = normalize_destination_type(destination_type)?;
    let attribute = if destination_type == "Queue" { "Queues" } else { "Topics" };
    let payload = serde_json::json!({
        "type": "read",
        "mbean": broker_object(connection),
        "attribute": attribute,
    });
    let value = jolokia_request(connection, payload).await?;
    let mut destinations = stream::iter(object_names_from_value(&value).into_iter().map(|object_name| {
        let connection = connection.clone();
        let destination_type = destination_type.to_string();
        async move {
            let name = destination_name_from_object_name(&object_name).unwrap_or(object_name.clone());
            let stats = destination_stats(&connection, &object_name).await?;
            Ok::<ActiveMqDestinationInfo, String>(ActiveMqDestinationInfo {
                name,
                destination_type,
                queue_size: json_i64(&stats, "QueueSize"),
                consumer_count: json_i64(&stats, "ConsumerCount"),
                enqueue_count: json_i64(&stats, "EnqueueCount"),
                dequeue_count: json_i64(&stats, "DequeueCount"),
            })
        }
    }))
    .buffer_unordered(ACTIVEMQ_STATS_CONCURRENCY)
    .try_collect::<Vec<_>>()
    .await?;
    destinations.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(destinations)
}

pub async fn browse_messages(
    connection: &ActiveMqConnection,
    destination_type: &str,
    destination: &str,
    limit: usize,
) -> Result<Vec<ActiveMqMessage>, String> {
    let destination_type = normalize_destination_type(destination_type)?;
    ensure_name("ActiveMQ destination", destination)?;
    let object = destination_object(connection, destination_type, destination);
    let payload = serde_json::json!({
        "type": "exec",
        "mbean": object,
        "operation": "browse()",
        "arguments": [],
    });
    let value = jolokia_request(connection, payload).await?;
    let messages =
        value.as_array().ok_or_else(|| "ActiveMQ Jolokia browse returned a non-array response".to_string())?;
    Ok(messages
        .iter()
        .take(limit.clamp(1, 500))
        .map(|message| ActiveMqMessage {
            message_id: first_string(message, &["JMSMessageID", "MessageId", "messageID"]),
            destination: destination.to_string(),
            payload: active_mq_message_payload(message),
            properties: message.clone(),
        })
        .collect())
}

pub async fn subscribe_preview(
    connection: &ActiveMqConnection,
    options: ActiveMqSubscribeOptions,
) -> Result<Vec<ActiveMqMessage>, String> {
    let destination_type = normalize_destination_type(&options.destination_type)?;
    ensure_name("ActiveMQ destination", &options.destination)?;
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(3000).clamp(100, 60_000));
    let mut stream = stomp_connect(connection).await?;
    let destination = stomp_destination(destination_type, &options.destination);
    let subscribe_frame = format!("SUBSCRIBE\nid:dbx-preview\ndestination:{destination}\nack:auto\n\n\0");
    stream
        .write_all(subscribe_frame.as_bytes())
        .await
        .map_err(|error| format!("ActiveMQ STOMP subscribe failed: {error}"))?;

    let deadline = tokio::time::Instant::now() + timeout;
    let mut messages = Vec::with_capacity(limit.min(64));
    while messages.len() < limit {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let frame = match tokio::time::timeout(remaining, read_stomp_frame(&mut stream)).await {
            Ok(Ok(frame)) => frame,
            Ok(Err(error)) => return Err(error),
            Err(_) => break,
        };
        if frame.command == "MESSAGE" {
            let message_id =
                stomp_header(&frame, "message-id").or_else(|| stomp_header(&frame, "JMSMessageID")).unwrap_or_default();
            let destination = stomp_header(&frame, "destination").unwrap_or_else(|| destination.clone());
            messages.push(ActiveMqMessage {
                message_id,
                destination,
                payload: String::from_utf8_lossy(&frame.body).to_string(),
                properties: serde_json::json!({
                    "headers": frame.headers,
                    "source": "stomp",
                }),
            });
        } else if frame.command == "ERROR" {
            return Err(format!("ActiveMQ STOMP error: {}", String::from_utf8_lossy(&frame.body)));
        }
    }

    let _ = stream.write_all(b"UNSUBSCRIBE\nid:dbx-preview\n\n\0DISCONNECT\n\n\0").await;
    let _ = stream.shutdown().await;
    Ok(messages)
}

pub async fn publish(connection: &ActiveMqConnection, request: ActiveMqPublishRequest) -> Result<(), String> {
    let destination_type = normalize_destination_type(&request.destination_type)?;
    ensure_name("ActiveMQ destination", &request.destination)?;
    if request.payload.is_empty() {
        return Err("ActiveMQ message payload is required".to_string());
    }
    let object = destination_object(connection, destination_type, &request.destination);
    let operations = if destination_type == "Queue" {
        vec!["sendTextMessage(java.lang.String)", "sendTextMessage"]
    } else {
        vec!["sendTextMessage(java.lang.String)", "sendTextMessage"]
    };
    exec_first_supported(connection, &object, operations, vec![serde_json::Value::String(request.payload)]).await
}

pub async fn create_destination(
    connection: &ActiveMqConnection,
    request: ActiveMqCreateDestinationRequest,
) -> Result<(), String> {
    let destination_type = normalize_destination_type(&request.destination_type)?;
    ensure_name("ActiveMQ destination", &request.destination)?;
    let operation =
        if destination_type == "Queue" { "addQueue(java.lang.String)" } else { "addTopic(java.lang.String)" };
    exec_broker(connection, operation, vec![serde_json::Value::String(request.destination)]).await
}

pub async fn delete_destination(
    connection: &ActiveMqConnection,
    destination_type: &str,
    destination: &str,
) -> Result<(), String> {
    let destination_type = normalize_destination_type(destination_type)?;
    ensure_name("ActiveMQ destination", destination)?;
    let operation =
        if destination_type == "Queue" { "removeQueue(java.lang.String)" } else { "removeTopic(java.lang.String)" };
    exec_broker(connection, operation, vec![serde_json::Value::String(destination.to_string())]).await
}

pub async fn purge_queue(connection: &ActiveMqConnection, queue: &str) -> Result<(), String> {
    ensure_name("ActiveMQ queue", queue)?;
    let object = destination_object(connection, "Queue", queue);
    exec_first_supported(connection, &object, vec!["purge()"], vec![]).await
}

async fn destination_stats(connection: &ActiveMqConnection, object_name: &str) -> Result<serde_json::Value, String> {
    let payload = serde_json::json!({
        "type": "read",
        "mbean": object_name,
        "attribute": ["QueueSize", "ConsumerCount", "EnqueueCount", "DequeueCount"],
    });
    jolokia_request(connection, payload).await
}

async fn exec_broker(
    connection: &ActiveMqConnection,
    operation: &str,
    arguments: Vec<serde_json::Value>,
) -> Result<(), String> {
    let payload = serde_json::json!({
        "type": "exec",
        "mbean": broker_object(connection),
        "operation": operation,
        "arguments": arguments,
    });
    jolokia_request(connection, payload).await.map(|_| ())
}

async fn exec_first_supported(
    connection: &ActiveMqConnection,
    object: &str,
    operations: Vec<&str>,
    arguments: Vec<serde_json::Value>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    for operation in operations {
        let payload = serde_json::json!({
            "type": "exec",
            "mbean": object,
            "operation": operation,
            "arguments": arguments,
        });
        match jolokia_request(connection, payload).await {
            Ok(_) => return Ok(()),
            Err(error) => errors.push(format!("{operation}: {error}")),
        }
    }
    Err(errors.join("\n"))
}

async fn jolokia_request(
    connection: &ActiveMqConnection,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut request = connection.client.post(&connection.jolokia_url).json(&payload);
    if let Some((username, password)) = jolokia_auth_credentials(&connection.config) {
        request = request.basic_auth(username, Some(password));
    }
    if let Some(origin) = jolokia_origin(&connection.config, &connection.jolokia_url) {
        request = request.header("Origin", origin.clone()).header("Referer", format!("{origin}/"));
    }
    let response = request.send().await.map_err(|error| format!("ActiveMQ Jolokia request failed: {error}"))?;
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "ActiveMQ Jolokia returned {status}. Configure jolokiaUrl/managementUrl and credentials. Response: {body}"
        ));
    }
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|error| format!("ActiveMQ Jolokia JSON parse failed: {error}"))?;
    if json.get("status").and_then(serde_json::Value::as_i64).unwrap_or(200) >= 400 {
        let message = json
            .get("error")
            .and_then(serde_json::Value::as_str)
            .or_else(|| json.get("message").and_then(serde_json::Value::as_str))
            .unwrap_or("unknown Jolokia error");
        return Err(format!("ActiveMQ Jolokia operation failed: {message}"));
    }
    Ok(json.get("value").cloned().unwrap_or(serde_json::Value::Null))
}

fn jolokia_url(config: &ConnectionConfig, host: &str) -> String {
    if let Some(value) = url_param(config, &["jolokia_url", "jolokiaUrl"]) {
        return normalize_url(&value);
    }
    if let Some(value) = url_param(config, &["management_url", "managementUrl"]) {
        return management_url_to_jolokia_url(&value);
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let port = url_param(config, &["management_port", "managementPort", "jolokia_port", "jolokiaPort"])
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(if config.ssl { 8443 } else { 8161 });
    format!("{scheme}://{host}:{port}/api/jolokia")
}

fn stomp_host(connection: &ActiveMqConnection) -> String {
    url_param(&connection.config, &["stomp_host", "stompHost"]).unwrap_or_else(|| connection.config.host.clone())
}

fn stomp_port(connection: &ActiveMqConnection) -> u16 {
    url_param(&connection.config, &["stomp_port", "stompPort"])
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(61613)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StompEndpoint {
    host: String,
    port: u16,
    secure: bool,
}

fn stomp_endpoint(connection: &ActiveMqConnection) -> Result<StompEndpoint, String> {
    if let Some(value) = url_param(&connection.config, &["stomp_url", "stompUrl"]) {
        return parse_stomp_url(&value);
    }
    Ok(StompEndpoint { host: stomp_host(connection), port: stomp_port(connection), secure: false })
}

fn parse_stomp_url(value: &str) -> Result<StompEndpoint, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("ActiveMQ STOMP URL is empty".to_string());
    }
    let url = if trimmed.contains("://") { trimmed.to_string() } else { format!("stomp://{trimmed}") };
    let parsed = reqwest::Url::parse(&url).map_err(|error| format!("ActiveMQ STOMP URL is invalid: {error}"))?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    let secure = matches!(scheme.as_str(), "stomp+ssl" | "stomps" | "ssl");
    if !matches!(scheme.as_str(), "stomp" | "tcp" | "stomp+tcp" | "stomp+ssl" | "stomps" | "ssl") {
        return Err(format!("Unsupported ActiveMQ STOMP URL scheme: {scheme}"));
    }
    let host = parsed.host_str().ok_or_else(|| "ActiveMQ STOMP URL must include a host".to_string())?.to_string();
    let port = parsed.port().unwrap_or(if secure { 61614 } else { 61613 });
    Ok(StompEndpoint { host, port, secure })
}

async fn stomp_connect(connection: &ActiveMqConnection) -> Result<TcpStream, String> {
    let endpoint = stomp_endpoint(connection)?;
    if connection.config.ssl || endpoint.secure {
        return Err(
            "ActiveMQ STOMP realtime receive currently supports plain stomp:// connections. Configure a plain STOMP connector or set ssl=false for this connection.".to_string(),
        );
    }
    let host = endpoint.host;
    let port = endpoint.port;
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let mut stream = tokio::time::timeout(timeout, TcpStream::connect((host.as_str(), port)))
        .await
        .map_err(|_| format!("ActiveMQ STOMP connection timed out: {host}:{port}"))?
        .map_err(|error| format!("ActiveMQ STOMP connection failed: {host}:{port}: {error}"))?;
    let (username, password) = stomp_auth_credentials(connection);
    let connect_frame = format!(
        "CONNECT\naccept-version:1.2,1.1,1.0\nhost:{}\nlogin:{}\npasscode:{}\nheart-beat:0,0\n\n\0",
        stomp_escape_header(&connection.broker_name),
        stomp_escape_header(&username),
        stomp_escape_header(&password)
    );
    stream
        .write_all(connect_frame.as_bytes())
        .await
        .map_err(|error| format!("ActiveMQ STOMP connect failed: {error}"))?;
    let frame = tokio::time::timeout(timeout, read_stomp_frame(&mut stream))
        .await
        .map_err(|_| format!("ActiveMQ STOMP CONNECT timed out: {host}:{port}"))??;
    match frame.command.as_str() {
        "CONNECTED" => Ok(stream),
        "ERROR" => Err(format!("ActiveMQ STOMP CONNECT failed: {}", String::from_utf8_lossy(&frame.body))),
        other => Err(format!("ActiveMQ STOMP expected CONNECTED, received: {other}")),
    }
}

fn stomp_auth_credentials(connection: &ActiveMqConnection) -> (String, String) {
    let username = url_param(&connection.config, &["stomp_user", "stompUser", "stomp_username", "stompUsername"])
        .unwrap_or_else(|| connection.config.username.clone());
    let password = url_param(&connection.config, &["stomp_password", "stompPassword"]).unwrap_or_else(|| {
        if connection.config.password.is_empty() && username.eq_ignore_ascii_case("admin") {
            "admin".to_string()
        } else {
            connection.config.password.clone()
        }
    });
    (username, password)
}

fn stomp_destination(destination_type: &str, destination: &str) -> String {
    if destination_type == "Queue" {
        format!("/queue/{destination}")
    } else {
        format!("/topic/{destination}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StompFrame {
    command: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

async fn read_stomp_frame(stream: &mut TcpStream) -> Result<StompFrame, String> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = [0u8; 1];
        let n = stream.read(&mut byte).await.map_err(|error| format!("ActiveMQ STOMP read failed: {error}"))?;
        if n == 0 {
            return Err("ActiveMQ STOMP connection closed".to_string());
        }
        if byte[0] == b'\n' && bytes.is_empty() {
            continue;
        }
        bytes.push(byte[0]);
        if find_stomp_header_separator(&bytes).is_some() {
            break;
        }
    }

    let content_length = stomp_content_length(&bytes)?;
    if let Some(content_length) = content_length {
        let separator = find_stomp_header_separator(&bytes)
            .ok_or_else(|| "ActiveMQ STOMP frame missing header/body separator".to_string())?;
        let body_start = separator.0 + separator.1;
        let current_body_len = bytes.len().saturating_sub(body_start);
        if current_body_len < content_length {
            let mut body = vec![0u8; content_length - current_body_len];
            stream.read_exact(&mut body).await.map_err(|error| format!("ActiveMQ STOMP body read failed: {error}"))?;
            bytes.extend(body);
        }
        let mut terminator = [0u8; 1];
        stream
            .read_exact(&mut terminator)
            .await
            .map_err(|error| format!("ActiveMQ STOMP frame terminator read failed: {error}"))?;
        if terminator[0] != 0 {
            return Err("ActiveMQ STOMP frame missing NULL terminator".to_string());
        }
        return parse_stomp_frame(&bytes);
    }

    loop {
        let mut byte = [0u8; 1];
        let n = stream.read(&mut byte).await.map_err(|error| format!("ActiveMQ STOMP read failed: {error}"))?;
        if n == 0 {
            return Err("ActiveMQ STOMP connection closed".to_string());
        }
        if byte[0] == 0 {
            break;
        }
        bytes.push(byte[0]);
    }
    parse_stomp_frame(&bytes)
}

fn parse_stomp_frame(bytes: &[u8]) -> Result<StompFrame, String> {
    let (separator, separator_len) = find_stomp_header_separator(bytes)
        .ok_or_else(|| "ActiveMQ STOMP frame missing header/body separator".to_string())?;
    let header_text = String::from_utf8_lossy(&bytes[..separator]).replace("\r\n", "\n");
    let mut lines = header_text.split('\n');
    let command = lines.next().unwrap_or_default().trim().to_string();
    if command.is_empty() {
        return Err("ActiveMQ STOMP frame missing command".to_string());
    }
    let headers = lines
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            Some((stomp_unescape_header(key), stomp_unescape_header(value)))
        })
        .collect();
    Ok(StompFrame { command, headers, body: bytes[separator + separator_len..].to_vec() })
}

fn find_stomp_header_separator(bytes: &[u8]) -> Option<(usize, usize)> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|index| (index, 4))
        .or_else(|| bytes.windows(2).position(|window| window == b"\n\n").map(|index| (index, 2)))
}

fn stomp_content_length(bytes: &[u8]) -> Result<Option<usize>, String> {
    let Some((separator, _)) = find_stomp_header_separator(bytes) else {
        return Ok(None);
    };
    let header_text = String::from_utf8_lossy(&bytes[..separator]).replace("\r\n", "\n");
    for line in header_text.split('\n').skip(1) {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.eq_ignore_ascii_case("content-length") {
            let length = value
                .trim()
                .parse::<usize>()
                .map_err(|error| format!("ActiveMQ STOMP content-length is invalid: {error}"))?;
            return Ok(Some(length));
        }
    }
    Ok(None)
}

fn stomp_header(frame: &StompFrame, key: &str) -> Option<String> {
    frame.headers.iter().find(|(header_key, _)| header_key.eq_ignore_ascii_case(key)).map(|(_, value)| value.clone())
}

fn stomp_escape_header(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\r', "\\r").replace('\n', "\\n").replace(':', "\\c")
}

fn stomp_unescape_header(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('c') => out.push(':'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn jolokia_auth_credentials(config: &ConnectionConfig) -> Option<(String, String)> {
    let username_override = url_param(
        config,
        &[
            "jolokia_user",
            "jolokiaUser",
            "jolokia_username",
            "jolokiaUsername",
            "management_user",
            "managementUser",
            "management_username",
            "managementUsername",
        ],
    );
    let password_override =
        url_param(config, &["jolokia_password", "jolokiaPassword", "management_password", "managementPassword"]);
    let username = username_override.as_deref().unwrap_or(&config.username).trim();
    if username.is_empty() {
        return None;
    }
    let password = if let Some(password) = password_override.as_deref() {
        password
    } else if config.password.is_empty() && username.eq_ignore_ascii_case("admin") {
        "admin"
    } else {
        config.password.as_str()
    };
    Some((username.to_string(), password.to_string()))
}

fn jolokia_origin(config: &ConnectionConfig, jolokia_url: &str) -> Option<String> {
    if let Some(value) =
        url_param(config, &["jolokia_origin", "jolokiaOrigin", "management_origin", "managementOrigin"])
    {
        return Some(normalize_url(&value));
    }
    let parsed = reqwest::Url::parse(jolokia_url).ok()?;
    let origin = parsed.origin().ascii_serialization();
    if origin == "null" {
        None
    } else {
        Some(origin)
    }
}

fn normalize_url(value: &str) -> String {
    value.trim().trim_end_matches('/').to_string()
}

fn management_url_to_jolokia_url(value: &str) -> String {
    let url = normalize_url(value);
    let lower = url.to_ascii_lowercase();
    if lower.ends_with("/api/jolokia") || lower.ends_with("/jolokia") {
        url
    } else {
        format!("{url}/api/jolokia")
    }
}

fn broker_object(connection: &ActiveMqConnection) -> String {
    format!("org.apache.activemq:type=Broker,brokerName={}", escape_object_name(&connection.broker_name))
}

fn destination_object(connection: &ActiveMqConnection, destination_type: &str, destination: &str) -> String {
    format!(
        "{},destinationType={},destinationName={}",
        broker_object(connection),
        destination_type,
        escape_object_name(destination)
    )
}

fn object_names_from_value(value: &serde_json::Value) -> Vec<String> {
    if let Some(array) = value.as_array() {
        return array.iter().filter_map(object_name_string).collect();
    }
    if let Some(object) = value.as_object() {
        return object.keys().cloned().collect();
    }
    Vec::new()
}

fn object_name_string(value: &serde_json::Value) -> Option<String> {
    value
        .as_str()
        .map(ToString::to_string)
        .or_else(|| value.get("objectName").and_then(serde_json::Value::as_str).map(ToString::to_string))
}

fn destination_name_from_object_name(object_name: &str) -> Option<String> {
    object_name
        .split(',')
        .find_map(|part| part.strip_prefix("destinationName="))
        .map(|value| value.trim_matches('"').to_string())
}

fn normalize_destination_type(value: &str) -> Result<&'static str, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "queue" => Ok("Queue"),
        "topic" => Ok("Topic"),
        other => Err(format!("Unsupported ActiveMQ destination type: {other}")),
    }
}

fn ensure_name(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is required"));
    }
    Ok(())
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
            return Some(percent_decode_str(&value.replace('+', " ")).decode_utf8_lossy().into_owned());
        }
    }
    None
}

fn escape_object_name(value: &str) -> String {
    if value.contains(',') || value.contains(':') || value.contains('=') || value.contains(' ') {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

fn json_i64(value: &serde_json::Value, key: &str) -> i64 {
    value.get(key).and_then(serde_json::Value::as_i64).unwrap_or(0)
}

fn first_string(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(serde_json::Value::as_str) {
            return text.to_string();
        }
    }
    String::new()
}

fn active_mq_message_payload(value: &serde_json::Value) -> String {
    first_string(
        value,
        &[
            "Text",
            "text",
            "Body",
            "body",
            "BodyPreview",
            "bodyPreview",
            "Payload",
            "payload",
            "Content",
            "content",
            "Message",
            "message",
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "activemq".to_string(),
            name: "ActiveMQ".to_string(),
            db_type: DatabaseType::ActiveMq,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 61616,
            username: "admin".to_string(),
            password: "admin".to_string(),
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
    fn builds_default_jolokia_url() {
        assert_eq!(jolokia_url(&config(), "mq.local"), "http://mq.local:8161/api/jolokia");
    }

    #[test]
    fn jolokia_url_can_come_from_params() {
        let mut cfg = config();
        cfg.url_params = Some("jolokiaUrl=http://127.0.0.1:8162/jolokia".to_string());
        assert_eq!(jolokia_url(&cfg, "mq.local"), "http://127.0.0.1:8162/jolokia");
    }

    #[test]
    fn management_url_appends_default_jolokia_path() {
        let mut cfg = config();
        cfg.url_params = Some("managementUrl=http://127.0.0.1:8161".to_string());
        assert_eq!(jolokia_url(&cfg, "mq.local"), "http://127.0.0.1:8161/api/jolokia");
    }

    #[test]
    fn management_url_keeps_explicit_jolokia_path() {
        let mut cfg = config();
        cfg.url_params = Some("managementUrl=http://127.0.0.1:8161/jolokia".to_string());
        assert_eq!(jolokia_url(&cfg, "mq.local"), "http://127.0.0.1:8161/jolokia");
    }

    #[test]
    fn jolokia_auth_defaults_admin_password_for_classic_admin_user() {
        let mut cfg = config();
        cfg.password.clear();
        assert_eq!(jolokia_auth_credentials(&cfg), Some(("admin".to_string(), "admin".to_string())));
    }

    #[test]
    fn jolokia_auth_preserves_explicit_password() {
        let cfg = config();
        assert_eq!(jolokia_auth_credentials(&cfg), Some(("admin".to_string(), "admin".to_string())));
    }

    #[test]
    fn jolokia_auth_omits_auth_when_username_is_empty() {
        let mut cfg = config();
        cfg.username.clear();
        cfg.password.clear();
        assert_eq!(jolokia_auth_credentials(&cfg), None);
    }

    #[test]
    fn jolokia_auth_can_come_from_management_params() {
        let mut cfg = config();
        cfg.username = "jms".to_string();
        cfg.password = "jms-pass".to_string();
        cfg.url_params = Some("managementUser=admin&managementPassword=secret%401".to_string());
        assert_eq!(jolokia_auth_credentials(&cfg), Some(("admin".to_string(), "secret@1".to_string())));
    }

    #[test]
    fn jolokia_origin_comes_from_jolokia_url() {
        assert_eq!(
            jolokia_origin(&config(), "http://127.0.0.1:8161/api/jolokia").as_deref(),
            Some("http://127.0.0.1:8161")
        );
    }

    #[test]
    fn jolokia_origin_can_be_overridden() {
        let mut cfg = config();
        cfg.url_params = Some("managementOrigin=http://mq.local:8161/".to_string());
        assert_eq!(jolokia_origin(&cfg, "http://127.0.0.1:8161/api/jolokia").as_deref(), Some("http://mq.local:8161"));
    }

    #[test]
    fn extracts_destination_name_from_object_name() {
        assert_eq!(
            destination_name_from_object_name(
                "org.apache.activemq:type=Broker,brokerName=localhost,destinationType=Queue,destinationName=orders"
            )
            .as_deref(),
            Some("orders")
        );
    }

    #[test]
    fn active_mq_message_payload_supports_common_jolokia_fields() {
        let value = serde_json::json!({
            "JMSMessageID": "ID:1",
            "BodyPreview": "{\"ok\":true}",
        });

        assert_eq!(active_mq_message_payload(&value), "{\"ok\":true}");
    }

    #[test]
    fn stomp_destination_uses_active_mq_prefixes() {
        assert_eq!(stomp_destination("Queue", "orders"), "/queue/orders");
        assert_eq!(stomp_destination("Topic", "events"), "/topic/events");
    }

    #[test]
    fn stomp_endpoint_uses_explicit_stomp_url() {
        let mut cfg = config();
        cfg.url_params = Some("stompUrl=tcp%3A%2F%2Fmq.local%3A61615".to_string());
        let connection = ActiveMqConnection {
            config: cfg,
            jolokia_url: "http://mq.local:8161/api/jolokia".to_string(),
            broker_name: "localhost".to_string(),
            client: reqwest::Client::new(),
        };

        assert_eq!(
            stomp_endpoint(&connection).unwrap(),
            StompEndpoint { host: "mq.local".to_string(), port: 61615, secure: false }
        );
    }

    #[test]
    fn stomp_endpoint_marks_secure_urls() {
        let endpoint = parse_stomp_url("stomp+ssl://mq.local").unwrap();

        assert_eq!(endpoint, StompEndpoint { host: "mq.local".to_string(), port: 61614, secure: true });
    }

    #[test]
    fn parses_stomp_frame_with_escaped_headers_and_content_length() {
        let frame = parse_stomp_frame(
            b"MESSAGE\nmessage-id:ID\\c1\ndestination:/topic/events\ncontent-length:11\n\nhello\0world",
        )
        .unwrap();

        assert_eq!(frame.command, "MESSAGE");
        assert_eq!(stomp_header(&frame, "message-id").as_deref(), Some("ID:1"));
        assert_eq!(stomp_header(&frame, "destination").as_deref(), Some("/topic/events"));
        assert_eq!(frame.body, b"hello\0world");
    }

    #[test]
    fn stomp_header_escape_round_trips_special_values() {
        let value = "line:1\r\nnext\\end";

        assert_eq!(stomp_unescape_header(&stomp_escape_header(value)), value);
    }
}
