use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rumqttc::{
    AsyncClient, ConnAck, ConnectReturnCode, Event, Incoming, LastWill, MqttOptions, Packet, QoS, Transport,
};
use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct MqttConnection {
    pub config: ConnectionConfig,
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttPublishRequest {
    pub topic: String,
    pub payload: String,
    pub qos: Option<u8>,
    pub retain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttSubscribeOptions {
    pub topic_filter: String,
    pub qos: Option<u8>,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttMessage {
    pub topic: String,
    pub payload: String,
    pub payload_encoding: String,
    pub qos: u8,
    pub retain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttClearRetainedRequest {
    /// Exact topics only (no wildcards). Empty payload + retain=true clears retained message.
    pub topics: Vec<String>,
    pub qos: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttClearRetainedResult {
    pub cleared_topics: Vec<String>,
    pub cleared_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttWillInfo {
    pub topic: String,
    pub payload: String,
    pub payload_encoding: String,
    pub qos: u8,
    pub retain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MqttBrokerStatus {
    pub host: String,
    pub port: u16,
    pub ssl: bool,
    pub client_id: String,
    pub keep_alive_secs: u64,
    pub username: Option<String>,
    pub session_present: bool,
    pub connect_return_code: String,
    pub will: Option<MqttWillInfo>,
    /// True only after successful CONNACK with Success code.
    pub connected: bool,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<MqttConnection, String> {
    let (_client, mut eventloop) = mqtt_client(config, host, port)?;
    let connack = wait_for_connack(&mut eventloop, connect_timeout.as_secs().max(1)).await?;
    ensure_connack_success(&connack)?;
    Ok(MqttConnection { config: config.clone(), host: host.to_string(), port })
}

pub async fn publish(connection: &MqttConnection, request: MqttPublishRequest) -> Result<(), String> {
    ensure_exact_topic("MQTT topic", &request.topic)?;
    let qos = qos_from_u8(request.qos.unwrap_or(0))?;
    let (client, mut eventloop) = mqtt_client(&connection.config, &connection.host, connection.port)?;
    let connack = wait_for_connack(&mut eventloop, connection.config.effective_connect_timeout_secs()).await?;
    ensure_connack_success(&connack)?;
    client
        .publish(request.topic, qos, request.retain, request.payload.into_bytes())
        .await
        .map_err(|error| format!("MQTT publish failed: {error}"))?;
    drain_until_publish_ack(&mut eventloop, qos, connection.config.effective_query_timeout_secs()).await?;
    let _ = client.disconnect().await;
    Ok(())
}

/// Clear retained messages by publishing empty payload with retain=true on exact topics.
pub async fn clear_retained(
    connection: &MqttConnection,
    request: MqttClearRetainedRequest,
) -> Result<MqttClearRetainedResult, String> {
    let topics = parse_exact_topics(&request.topics)?;
    let qos = qos_from_u8(request.qos.unwrap_or(0))?;
    let (client, mut eventloop) = mqtt_client(&connection.config, &connection.host, connection.port)?;
    let connack = wait_for_connack(&mut eventloop, connection.config.effective_connect_timeout_secs()).await?;
    ensure_connack_success(&connack)?;

    let mut cleared_topics = Vec::with_capacity(topics.len());
    for topic in topics {
        client
            .publish(topic.clone(), qos, true, Vec::<u8>::new())
            .await
            .map_err(|error| format!("MQTT clear retained failed for topic '{topic}': {error}"))?;
        drain_until_publish_ack(&mut eventloop, qos, connection.config.effective_query_timeout_secs())
            .await
            .map_err(|error| format!("MQTT clear retained ack failed for topic '{topic}': {error}"))?;
        cleared_topics.push(topic);
    }
    let _ = client.disconnect().await;
    Ok(MqttClearRetainedResult { cleared_count: cleared_topics.len(), cleared_topics })
}

/// Probe broker reachability via MQTT CONNECT/CONNACK. No broker admin HTTP metrics.
pub async fn broker_status(connection: &MqttConnection) -> Result<MqttBrokerStatus, String> {
    let client_id = resolve_client_id(&connection.config);
    let keep_alive_secs = resolve_keep_alive_secs(&connection.config);
    let will = resolve_will_info(&connection.config)?;
    let (client, mut eventloop) = mqtt_client(&connection.config, &connection.host, connection.port)?;
    let connack = wait_for_connack(&mut eventloop, connection.config.effective_connect_timeout_secs()).await?;
    ensure_connack_success(&connack)?;
    let _ = client.disconnect().await;

    let username =
        if connection.config.username.trim().is_empty() { None } else { Some(connection.config.username.clone()) };

    Ok(MqttBrokerStatus {
        host: connection.host.clone(),
        port: connection.port,
        ssl: connection.config.ssl,
        client_id,
        keep_alive_secs,
        username,
        session_present: connack.session_present,
        connect_return_code: format!("{:?}", connack.code),
        will,
        connected: true,
    })
}

pub async fn subscribe_preview(
    connection: &MqttConnection,
    options: MqttSubscribeOptions,
) -> Result<Vec<MqttMessage>, String> {
    let topic_filters = parse_topic_filters(&options.topic_filter)?;
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(3000).clamp(100, 60_000));
    let qos = qos_from_u8(options.qos.unwrap_or(0))?;
    let (client, mut eventloop) = mqtt_client(&connection.config, &connection.host, connection.port)?;
    let connack = wait_for_connack(&mut eventloop, connection.config.effective_connect_timeout_secs()).await?;
    ensure_connack_success(&connack)?;
    for topic_filter in &topic_filters {
        client
            .subscribe(topic_filter, qos)
            .await
            .map_err(|error| format!("MQTT subscribe failed for filter '{topic_filter}': {error}"))?;
    }

    let deadline = tokio::time::Instant::now() + timeout;
    let mut messages = Vec::with_capacity(limit.min(64));
    while messages.len() < limit {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let event = match tokio::time::timeout(remaining, eventloop.poll()).await {
            Ok(Ok(event)) => event,
            Ok(Err(error)) => return Err(format!("MQTT subscribe preview failed: {error}")),
            Err(_) => break,
        };
        if let Event::Incoming(Packet::Publish(publish)) = event {
            let (payload, payload_encoding) = payload_for_view(&publish.payload);
            messages.push(MqttMessage {
                topic: publish.topic,
                payload,
                payload_encoding,
                qos: qos_to_u8(publish.qos),
                retain: publish.retain,
            });
        }
    }
    let _ = client.disconnect().await;
    Ok(messages)
}

fn mqtt_client(config: &ConnectionConfig, host: &str, port: u16) -> Result<(AsyncClient, rumqttc::EventLoop), String> {
    let client_id = resolve_client_id(config);
    let mut options = MqttOptions::new(client_id, host, port);
    options.set_keep_alive(Duration::from_secs(resolve_keep_alive_secs(config)));
    if config.ssl {
        options.set_transport(Transport::tls_with_default_config());
    }
    if !config.username.is_empty() {
        options.set_credentials(config.username.clone(), config.password.clone());
    }
    if let Some(will) = resolve_will_info(config)? {
        let qos = qos_from_u8(will.qos)?;
        let payload_bytes = if will.payload_encoding == "base64" {
            BASE64
                .decode(will.payload.as_bytes())
                .map_err(|error| format!("Invalid MQTT will payload base64: {error}"))?
        } else {
            will.payload.into_bytes()
        };
        options.set_last_will(LastWill::new(will.topic, payload_bytes, qos, will.retain));
    }
    Ok(AsyncClient::new(options, 32))
}

async fn wait_for_connack(eventloop: &mut rumqttc::EventLoop, timeout_secs: u64) -> Result<ConnAck, String> {
    let timeout = Duration::from_secs(timeout_secs.max(1));
    loop {
        let event = tokio::time::timeout(timeout, eventloop.poll())
            .await
            .map_err(|_| format!("MQTT connection timed out after {}s", timeout.as_secs()))?
            .map_err(|error| format!("MQTT connection failed: {error}"))?;
        if let Event::Incoming(Incoming::ConnAck(connack)) = event {
            return Ok(connack);
        }
    }
}

fn ensure_connack_success(connack: &ConnAck) -> Result<(), String> {
    if connack.code == ConnectReturnCode::Success {
        return Ok(());
    }
    Err(format!("MQTT CONNACK refused: {:?} (session_present={})", connack.code, connack.session_present))
}

async fn drain_until_publish_ack(
    eventloop: &mut rumqttc::EventLoop,
    qos: QoS,
    timeout_secs: u64,
) -> Result<(), String> {
    if qos == QoS::AtMostOnce {
        return Ok(());
    }
    let timeout = Duration::from_secs(timeout_secs.clamp(1, 300));
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(format!("MQTT publish acknowledgement timed out after {}s", timeout.as_secs()));
        }
        let event = tokio::time::timeout(remaining, eventloop.poll())
            .await
            .map_err(|_| format!("MQTT publish acknowledgement timed out after {}s", timeout.as_secs()))?
            .map_err(|error| format!("MQTT publish acknowledgement failed: {error}"))?;
        match (qos, event) {
            (QoS::AtLeastOnce, Event::Incoming(Incoming::PubAck(_))) => return Ok(()),
            (QoS::ExactlyOnce, Event::Incoming(Incoming::PubComp(_))) => return Ok(()),
            _ => {}
        }
    }
}

fn qos_from_u8(value: u8) -> Result<QoS, String> {
    match value {
        0 => Ok(QoS::AtMostOnce),
        1 => Ok(QoS::AtLeastOnce),
        2 => Ok(QoS::ExactlyOnce),
        other => Err(format!("Unsupported MQTT QoS: {other}")),
    }
}

fn qos_to_u8(qos: QoS) -> u8 {
    match qos {
        QoS::AtMostOnce => 0,
        QoS::AtLeastOnce => 1,
        QoS::ExactlyOnce => 2,
    }
}

fn payload_for_view(bytes: &[u8]) -> (String, String) {
    match std::str::from_utf8(bytes) {
        Ok(value) => (value.to_string(), "utf8".to_string()),
        Err(_) => (BASE64.encode(bytes), "base64".to_string()),
    }
}

fn parse_topic_filters(topic_filter: &str) -> Result<Vec<String>, String> {
    let mut filters = Vec::new();
    for line in topic_filter.lines() {
        for part in line.split(',') {
            let filter = part.trim();
            if filter.is_empty() {
                continue;
            }
            ensure_topic("MQTT topic filter", filter)?;
            if !filters.iter().any(|existing| existing == filter) {
                filters.push(filter.to_string());
            }
        }
    }
    if filters.is_empty() {
        return Err("MQTT topic filter is required".to_string());
    }
    if filters.len() > 20 {
        return Err(format!("MQTT topic filters exceed limit of 20 (got {})", filters.len()));
    }
    Ok(filters)
}

fn parse_exact_topics(topics: &[String]) -> Result<Vec<String>, String> {
    let mut exact = Vec::new();
    for raw in topics {
        for line in raw.lines() {
            for part in line.split(',') {
                let topic = part.trim();
                if topic.is_empty() {
                    continue;
                }
                ensure_exact_topic("MQTT retained topic", topic)?;
                if !exact.iter().any(|existing| existing == topic) {
                    exact.push(topic.to_string());
                }
            }
        }
    }
    if exact.is_empty() {
        return Err("MQTT retained clear requires at least one exact topic".to_string());
    }
    if exact.len() > 50 {
        return Err(format!("MQTT retained clear topics exceed limit of 50 (got {})", exact.len()));
    }
    Ok(exact)
}

fn ensure_topic(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is required"));
    }
    Ok(())
}

fn ensure_exact_topic(label: &str, value: &str) -> Result<(), String> {
    ensure_topic(label, value)?;
    if value.contains('+') || value.contains('#') {
        return Err(format!("{label} must be an exact topic (wildcards +/# are not allowed): {value}"));
    }
    Ok(())
}

fn resolve_client_id(config: &ConnectionConfig) -> String {
    url_param(config, &["client_id", "clientId", "client.id"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("dbx-{}", unix_millis()))
}

fn resolve_keep_alive_secs(config: &ConnectionConfig) -> u64 {
    url_param(config, &["keep_alive", "keepAlive", "keepalive"])
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(30)
}

fn resolve_will_info(config: &ConnectionConfig) -> Result<Option<MqttWillInfo>, String> {
    let Some(topic) = url_param(config, &["will_topic", "willTopic", "will.topic"])
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    ensure_exact_topic("MQTT will topic", &topic)?;
    let payload_raw = url_param(config, &["will_payload", "willPayload", "will.payload"]).unwrap_or_default();
    let payload_encoding = url_param(config, &["will_payload_encoding", "willPayloadEncoding"])
        .unwrap_or_else(|| "utf8".to_string())
        .to_lowercase();
    if payload_encoding != "utf8" && payload_encoding != "base64" {
        return Err(format!("Unsupported MQTT will payload encoding: {payload_encoding} (use utf8 or base64)"));
    }
    if payload_encoding == "base64" && !payload_raw.is_empty() {
        BASE64.decode(payload_raw.as_bytes()).map_err(|error| format!("Invalid MQTT will payload base64: {error}"))?;
    }
    let qos =
        url_param(config, &["will_qos", "willQos", "will.qos"]).and_then(|value| value.parse::<u8>().ok()).unwrap_or(0);
    qos_from_u8(qos)?;
    let retain = url_param(config, &["will_retain", "willRetain", "will.retain"])
        .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false);
    Ok(Some(MqttWillInfo { topic, payload: payload_raw, payload_encoding, qos, retain }))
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

fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "mqtt".to_string(),
            name: "MQTT".to_string(),
            db_type: DatabaseType::Mqtt,
            driver_profile: None,
            driver_label: None,
            url_params: Some("client_id=dbx-test&keep_alive=10".to_string()),
            host: "127.0.0.1".to_string(),
            port: 1883,
            username: "device".to_string(),
            password: "secret".to_string(),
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
    fn parses_mqtt_url_params() {
        let cfg = config();
        assert_eq!(url_param(&cfg, &["clientId", "client_id"]).as_deref(), Some("dbx-test"));
        assert_eq!(url_param(&cfg, &["keep_alive", "keepAlive", "keepalive"]).as_deref(), Some("10"));
    }

    #[test]
    fn validates_qos_values() {
        assert_eq!(qos_from_u8(0).unwrap(), QoS::AtMostOnce);
        assert_eq!(qos_from_u8(1).unwrap(), QoS::AtLeastOnce);
        assert_eq!(qos_from_u8(2).unwrap(), QoS::ExactlyOnce);
        assert!(qos_from_u8(3).is_err());
    }

    #[test]
    fn payload_view_preserves_text_and_binary() {
        assert_eq!(payload_for_view(b"hello"), ("hello".to_string(), "utf8".to_string()));
        assert_eq!(payload_for_view(&[0xff, 0x00]), ("/wA=".to_string(), "base64".to_string()));
    }

    #[test]
    fn parse_topic_filters_supports_multiline_and_comma() {
        let filters = parse_topic_filters("a/b\nc/d, e/f ,a/b").unwrap();
        assert_eq!(filters, vec!["a/b".to_string(), "c/d".to_string(), "e/f".to_string()]);
        assert!(parse_topic_filters("   \n , ").is_err());
        assert!(parse_topic_filters(&((0..21).map(|i| format!("t/{i}")).collect::<Vec<_>>().join("\n"))).is_err());
    }

    #[test]
    fn parse_exact_topics_rejects_wildcards() {
        let ok = parse_exact_topics(&[String::from("device/status"), String::from("a/b, a/c")]).unwrap();
        assert_eq!(ok, vec!["device/status".to_string(), "a/b".to_string(), "a/c".to_string()]);
        assert!(parse_exact_topics(&[String::from("sensor/#")]).is_err());
        assert!(parse_exact_topics(&[String::from("a/+/b")]).is_err());
        assert!(parse_exact_topics(&[String::from("")]).is_err());
    }

    #[test]
    fn resolves_will_from_url_params() {
        let mut cfg = config();
        cfg.url_params = Some(
            "client_id=dbx-test&will_topic=device/lwt&will_payload=offline&will_qos=1&will_retain=true".to_string(),
        );
        let will = resolve_will_info(&cfg).unwrap().expect("will");
        assert_eq!(will.topic, "device/lwt");
        assert_eq!(will.payload, "offline");
        assert_eq!(will.qos, 1);
        assert!(will.retain);
        assert_eq!(will.payload_encoding, "utf8");
    }

    #[test]
    fn will_without_topic_is_absent() {
        let cfg = config();
        assert!(resolve_will_info(&cfg).unwrap().is_none());
    }
}
