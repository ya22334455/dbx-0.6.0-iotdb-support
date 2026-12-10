use std::sync::Arc;
use std::time::Duration;

use lapin::options::{
    BasicPublishOptions, ExchangeDeclareOptions, ExchangeDeleteOptions, QueueBindOptions, QueueDeclareOptions,
    QueueDeleteOptions, QueuePurgeOptions,
};
use lapin::types::{AMQPValue, FieldTable, LongString, ShortString};
use lapin::{BasicProperties, Channel, Connection, ConnectionProperties, ExchangeKind};
use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct RabbitMqConnection {
    pub connection: Arc<Connection>,
    pub channel: Arc<Channel>,
    pub config: ConnectionConfig,
    pub amqp_url: String,
    pub management_url: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqQueueInfo {
    pub name: String,
    pub vhost: String,
    pub messages: u64,
    pub consumers: u64,
    pub durable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqExchangeInfo {
    pub name: String,
    pub vhost: String,
    pub exchange_type: String,
    pub durable: bool,
    pub auto_delete: bool,
    pub internal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqMessage {
    pub routing_key: String,
    pub exchange: String,
    pub redelivered: bool,
    pub payload: String,
    pub payload_encoding: String,
    pub properties: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqPublishRequest {
    pub exchange: String,
    pub routing_key: String,
    pub payload: String,
    pub content_type: Option<String>,
    pub headers: Vec<RabbitMqHeader>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqHeader {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqCreateQueueRequest {
    pub queue: String,
    pub durable: bool,
    pub auto_delete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RabbitMqCreateExchangeRequest {
    pub exchange: String,
    pub exchange_type: String,
    pub durable: bool,
    pub auto_delete: bool,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<RabbitMqConnection, String> {
    let amqp_url = amqp_url(config, host, port);
    let connection =
        tokio::time::timeout(connect_timeout, Connection::connect(&amqp_url, ConnectionProperties::default()))
            .await
            .map_err(|_| format!("RabbitMQ AMQP connection timed out after {}s", connect_timeout.as_secs()))?
            .map_err(|error| format!("RabbitMQ AMQP connection failed: {error}"))?;
    let channel =
        connection.create_channel().await.map_err(|error| format!("RabbitMQ channel open failed: {error}"))?;
    let management_url = management_url(config, host);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().clamp(1, 300)))
        .build()
        .map_err(|error| format!("RabbitMQ management API client build failed: {error}"))?;
    Ok(RabbitMqConnection {
        connection: Arc::new(connection),
        channel: Arc::new(channel),
        config: config.clone(),
        amqp_url,
        management_url,
        client,
    })
}

pub async fn test_connection(connection: &RabbitMqConnection) -> Result<(), String> {
    if !connection.connection.status().connected() {
        return Err("RabbitMQ AMQP connection is not connected".to_string());
    }
    connection
        .channel
        .status()
        .connected()
        .then_some(())
        .ok_or_else(|| "RabbitMQ AMQP channel is not connected".to_string())
}

pub async fn list_queues(connection: &RabbitMqConnection) -> Result<Vec<RabbitMqQueueInfo>, String> {
    let url = format!("{}/api/queues/{}", connection.management_url, encoded_vhost(connection));
    let values = management_get(connection, &url).await?;
    let mut queues = values
        .as_array()
        .ok_or_else(|| "RabbitMQ management API returned non-array queues response".to_string())?
        .iter()
        .map(|queue| RabbitMqQueueInfo {
            name: json_string(queue, "name"),
            vhost: json_string(queue, "vhost"),
            messages: json_u64(queue, "messages"),
            consumers: json_u64(queue, "consumers"),
            durable: json_bool(queue, "durable"),
        })
        .collect::<Vec<_>>();
    queues.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(queues)
}

pub async fn list_exchanges(connection: &RabbitMqConnection) -> Result<Vec<RabbitMqExchangeInfo>, String> {
    let url = format!("{}/api/exchanges/{}", connection.management_url, encoded_vhost(connection));
    let values = management_get(connection, &url).await?;
    let mut exchanges = values
        .as_array()
        .ok_or_else(|| "RabbitMQ management API returned non-array exchanges response".to_string())?
        .iter()
        .map(|exchange| RabbitMqExchangeInfo {
            name: json_string(exchange, "name"),
            vhost: json_string(exchange, "vhost"),
            exchange_type: json_string(exchange, "type"),
            durable: json_bool(exchange, "durable"),
            auto_delete: json_bool(exchange, "auto_delete"),
            internal: json_bool(exchange, "internal"),
        })
        .collect::<Vec<_>>();
    exchanges.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(exchanges)
}

pub async fn peek_messages(
    connection: &RabbitMqConnection,
    queue: &str,
    count: usize,
    requeue: bool,
) -> Result<Vec<RabbitMqMessage>, String> {
    ensure_name("RabbitMQ queue", queue)?;
    let url =
        format!("{}/api/queues/{}/{}/get", connection.management_url, encoded_vhost(connection), percent_encode(queue));
    let payload = serde_json::json!({
        "count": count.clamp(1, 500),
        "ackmode": if requeue { "ack_requeue_true" } else { "ack_requeue_false" },
        "encoding": "auto",
        "truncate": 50000,
    });
    let values = management_post(connection, &url, payload).await?;
    Ok(values
        .as_array()
        .ok_or_else(|| "RabbitMQ management API returned non-array messages response".to_string())?
        .iter()
        .map(|message| RabbitMqMessage {
            routing_key: json_string(message, "routing_key"),
            exchange: json_string(message, "exchange"),
            redelivered: json_bool(message, "redelivered"),
            payload: json_string(message, "payload"),
            payload_encoding: json_string(message, "payload_encoding"),
            properties: message.get("properties").cloned().unwrap_or(serde_json::Value::Null),
        })
        .collect())
}

pub async fn publish(connection: &RabbitMqConnection, request: RabbitMqPublishRequest) -> Result<(), String> {
    let mut headers = FieldTable::default();
    for header in request.headers {
        ensure_name("RabbitMQ header key", &header.key)?;
        headers.insert(ShortString::from(header.key), AMQPValue::LongString(LongString::from(header.value)));
    }
    let mut properties = BasicProperties::default().with_headers(headers);
    if let Some(content_type) = request.content_type.filter(|value| !value.trim().is_empty()) {
        properties = properties.with_content_type(ShortString::from(content_type));
    }
    connection
        .channel
        .basic_publish(
            ShortString::from(request.exchange),
            ShortString::from(request.routing_key),
            BasicPublishOptions::default(),
            request.payload.as_bytes(),
            properties,
        )
        .await
        .map_err(|error| format!("RabbitMQ publish failed: {error}"))?
        .await
        .map_err(|error| format!("RabbitMQ publish confirm failed: {error}"))?;
    Ok(())
}

pub async fn create_queue(connection: &RabbitMqConnection, request: RabbitMqCreateQueueRequest) -> Result<(), String> {
    ensure_name("RabbitMQ queue", &request.queue)?;
    connection
        .channel
        .queue_declare(
            ShortString::from(request.queue),
            QueueDeclareOptions {
                durable: request.durable,
                auto_delete: request.auto_delete,
                ..QueueDeclareOptions::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|error| format!("RabbitMQ create queue failed: {error}"))?;
    Ok(())
}

pub async fn delete_queue(connection: &RabbitMqConnection, queue: &str) -> Result<(), String> {
    ensure_name("RabbitMQ queue", queue)?;
    connection
        .channel
        .queue_delete(ShortString::from(queue), QueueDeleteOptions::default())
        .await
        .map_err(|error| format!("RabbitMQ delete queue failed: {error}"))?;
    Ok(())
}

pub async fn purge_queue(connection: &RabbitMqConnection, queue: &str) -> Result<u32, String> {
    ensure_name("RabbitMQ queue", queue)?;
    let count = connection
        .channel
        .queue_purge(ShortString::from(queue), QueuePurgeOptions::default())
        .await
        .map_err(|error| format!("RabbitMQ purge queue failed: {error}"))?;
    Ok(count)
}

pub async fn create_exchange(
    connection: &RabbitMqConnection,
    request: RabbitMqCreateExchangeRequest,
) -> Result<(), String> {
    ensure_name("RabbitMQ exchange", &request.exchange)?;
    let kind = match request.exchange_type.as_str() {
        "direct" => ExchangeKind::Direct,
        "fanout" => ExchangeKind::Fanout,
        "topic" => ExchangeKind::Topic,
        "headers" => ExchangeKind::Headers,
        other => return Err(format!("Unsupported RabbitMQ exchange type: {other}")),
    };
    connection
        .channel
        .exchange_declare(
            ShortString::from(request.exchange),
            kind,
            ExchangeDeclareOptions {
                durable: request.durable,
                auto_delete: request.auto_delete,
                ..ExchangeDeclareOptions::default()
            },
            FieldTable::default(),
        )
        .await
        .map_err(|error| format!("RabbitMQ create exchange failed: {error}"))?;
    Ok(())
}

pub async fn delete_exchange(connection: &RabbitMqConnection, exchange: &str) -> Result<(), String> {
    ensure_name("RabbitMQ exchange", exchange)?;
    connection
        .channel
        .exchange_delete(ShortString::from(exchange), ExchangeDeleteOptions::default())
        .await
        .map_err(|error| format!("RabbitMQ delete exchange failed: {error}"))?;
    Ok(())
}

pub async fn bind_queue(
    connection: &RabbitMqConnection,
    queue: &str,
    exchange: &str,
    routing_key: &str,
) -> Result<(), String> {
    ensure_name("RabbitMQ queue", queue)?;
    ensure_name("RabbitMQ exchange", exchange)?;
    connection
        .channel
        .queue_bind(
            ShortString::from(queue),
            ShortString::from(exchange),
            ShortString::from(routing_key),
            QueueBindOptions::default(),
            FieldTable::default(),
        )
        .await
        .map_err(|error| format!("RabbitMQ bind queue failed: {error}"))?;
    Ok(())
}

fn amqp_url(config: &ConnectionConfig, host: &str, port: u16) -> String {
    let scheme = if config.ssl { "amqps" } else { "amqp" };
    let username = if config.username.is_empty() { "guest" } else { config.username.as_str() };
    let password = if config.password.is_empty() { "guest" } else { config.password.as_str() };
    let vhost = config.effective_database().unwrap_or("/");
    let vhost_path = if vhost == "/" { "%2F".to_string() } else { percent_encode(vhost.trim_start_matches('/')) };
    format!("{scheme}://{}:{}@{}:{}/{}", percent_encode(username), percent_encode(password), host, port, vhost_path)
}

fn management_url(config: &ConnectionConfig, host: &str) -> String {
    let params = config.url_params.as_deref().unwrap_or("");
    if let Some(value) = url_param(params, &["management_url", "managementUrl", "management.api", "management_api"]) {
        return value.trim_end_matches('/').to_string();
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let port = url_param(params, &["management_port", "managementPort"])
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(if config.ssl { 15671 } else { 15672 });
    format!("{scheme}://{host}:{port}")
}

fn encoded_vhost(connection: &RabbitMqConnection) -> String {
    percent_encode(connection.config.effective_database().unwrap_or("/"))
}

async fn management_get(connection: &RabbitMqConnection, url: &str) -> Result<serde_json::Value, String> {
    let response = connection
        .client
        .get(url)
        .basic_auth(
            if connection.config.username.is_empty() { "guest" } else { connection.config.username.as_str() },
            Some(if connection.config.password.is_empty() { "guest" } else { connection.config.password.as_str() }),
        )
        .send()
        .await
        .map_err(|error| format!("RabbitMQ management API request failed: {error}"))?;
    management_response(response).await
}

async fn management_post(
    connection: &RabbitMqConnection,
    url: &str,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let response = connection
        .client
        .post(url)
        .basic_auth(
            if connection.config.username.is_empty() { "guest" } else { connection.config.username.as_str() },
            Some(if connection.config.password.is_empty() { "guest" } else { connection.config.password.as_str() }),
        )
        .json(&payload)
        .send()
        .await
        .map_err(|error| format!("RabbitMQ management API request failed: {error}"))?;
    management_response(response).await
}

async fn management_response(response: reqwest::Response) -> Result<serde_json::Value, String> {
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "RabbitMQ management API returned {status}. Enable rabbitmq_management and check management_url/management_port. Response: {body}"
        ));
    }
    serde_json::from_str(&body).map_err(|error| format!("RabbitMQ management API JSON parse failed: {error}"))
}

fn url_param(params: &str, keys: &[&str]) -> Option<String> {
    for item in params.trim().trim_start_matches('?').split('&') {
        let Some((key, value)) = item.split_once('=') else {
            continue;
        };
        if keys.iter().any(|candidate| key.eq_ignore_ascii_case(candidate)) {
            return Some(value.to_string());
        }
    }
    None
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

fn json_string(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(serde_json::Value::as_str).unwrap_or_default().to_string()
}

fn json_u64(value: &serde_json::Value, key: &str) -> u64 {
    value.get(key).and_then(serde_json::Value::as_u64).unwrap_or(0)
}

fn json_bool(value: &serde_json::Value, key: &str) -> bool {
    value.get(key).and_then(serde_json::Value::as_bool).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "rabbit".to_string(),
            name: "RabbitMQ".to_string(),
            db_type: DatabaseType::RabbitMq,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 5672,
            username: "guest".to_string(),
            password: "guest".to_string(),
            database: Some("/".to_string()),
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
    fn builds_default_management_url() {
        let cfg = config();
        assert_eq!(management_url(&cfg, "rabbit.local"), "http://rabbit.local:15672");
    }

    #[test]
    fn management_url_can_come_from_params() {
        let mut cfg = config();
        cfg.url_params = Some("management_url=http://127.0.0.1:18080".to_string());
        assert_eq!(management_url(&cfg, "rabbit.local"), "http://127.0.0.1:18080");
    }
}
