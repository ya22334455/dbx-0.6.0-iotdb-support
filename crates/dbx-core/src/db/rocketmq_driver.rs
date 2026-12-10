use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct RocketMqConnection {
    pub config: ConnectionConfig,
    pub dashboard_url: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RocketMqTopicInfo {
    pub name: String,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RocketMqMessage {
    pub msg_id: String,
    pub topic: String,
    pub keys: String,
    pub tags: String,
    pub store_time: Option<i64>,
    pub body: String,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RocketMqPublishRequest {
    pub topic: String,
    pub key: Option<String>,
    pub tag: Option<String>,
    pub message_body: String,
    pub trace_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RocketMqCreateTopicRequest {
    pub topic: String,
    pub cluster_names: Vec<String>,
    pub broker_names: Vec<String>,
    pub queue_nums: Option<i32>,
    pub perm: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RocketMqPreviewOptions {
    pub topic: String,
    pub begin: Option<i64>,
    pub end: Option<i64>,
    pub page_size: Option<i32>,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    connect_timeout: Duration,
) -> Result<RocketMqConnection, String> {
    let dashboard_url = dashboard_url(config, host)?;
    let client = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().clamp(1, 300)))
        .build()
        .map_err(|error| format!("RocketMQ Dashboard client build failed: {error}"))?;
    let connection = RocketMqConnection { config: config.clone(), dashboard_url, client };
    test_connection(&connection).await?;
    Ok(connection)
}

pub async fn test_connection(connection: &RocketMqConnection) -> Result<(), String> {
    let _ = dashboard_get(connection, "/topic/list.query?skipSysProcess=false&skipRetryAndDlq=false").await?;
    Ok(())
}

pub async fn list_topics(connection: &RocketMqConnection) -> Result<Vec<RocketMqTopicInfo>, String> {
    let value = dashboard_get(connection, "/topic/list.query?skipSysProcess=false&skipRetryAndDlq=false").await?;
    let mut topics = topic_names_from_value(&value)
        .into_iter()
        .map(|name| RocketMqTopicInfo { name, raw: value.clone() })
        .collect::<Vec<_>>();
    topics.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(topics)
}

pub async fn preview_messages(
    connection: &RocketMqConnection,
    options: RocketMqPreviewOptions,
) -> Result<Vec<RocketMqMessage>, String> {
    ensure_name("RocketMQ topic", &options.topic)?;
    let now = unix_millis() as i64;
    let begin = options.begin.unwrap_or(now.saturating_sub(60 * 60 * 1000));
    let end = options.end.unwrap_or(now);
    let page_size = options.page_size.unwrap_or(50).clamp(1, 500);
    let payload = serde_json::json!({
        "pageNum": 1,
        "pageSize": page_size,
        "topic": options.topic,
        "taskId": "",
        "begin": begin,
        "end": end,
    });
    let value = dashboard_post_json(connection, "/message/queryMessagePageByTopic.query", payload).await?;
    Ok(messages_from_value(&value))
}

pub async fn publish(
    connection: &RocketMqConnection,
    request: RocketMqPublishRequest,
) -> Result<serde_json::Value, String> {
    ensure_name("RocketMQ topic", &request.topic)?;
    if request.message_body.is_empty() {
        return Err("RocketMQ message body is required".to_string());
    }
    let payload = serde_json::json!({
        "topic": request.topic,
        "key": request.key.unwrap_or_default(),
        "tag": request.tag.unwrap_or_default(),
        "messageBody": request.message_body,
        "traceEnabled": request.trace_enabled,
    });
    dashboard_post_json(connection, "/topic/sendTopicMessage.do", payload).await
}

pub async fn create_topic(connection: &RocketMqConnection, request: RocketMqCreateTopicRequest) -> Result<(), String> {
    ensure_name("RocketMQ topic", &request.topic)?;
    if request.cluster_names.is_empty() && request.broker_names.is_empty() {
        return Err("RocketMQ topic creation requires at least one cluster name or broker name".to_string());
    }
    let payload = serde_json::json!({
        "topicName": request.topic,
        "clusterNameList": request.cluster_names,
        "brokerNameList": request.broker_names,
        "writeQueueNums": request.queue_nums.unwrap_or(8),
        "readQueueNums": request.queue_nums.unwrap_or(8),
        "perm": request.perm.unwrap_or(6),
    });
    let _ = dashboard_post_json(connection, "/topic/createOrUpdate.do", payload).await?;
    Ok(())
}

pub async fn delete_topic(
    connection: &RocketMqConnection,
    topic: &str,
    cluster_name: Option<&str>,
) -> Result<(), String> {
    ensure_name("RocketMQ topic", topic)?;
    let mut path = format!("/topic/deleteTopic.do?topic={}", percent_encode(topic));
    if let Some(cluster_name) = cluster_name.filter(|value| !value.trim().is_empty()) {
        path.push_str("&clusterName=");
        path.push_str(&percent_encode(cluster_name));
    }
    let _ = dashboard_post_form(connection, &path).await?;
    Ok(())
}

async fn dashboard_get(connection: &RocketMqConnection, path: &str) -> Result<serde_json::Value, String> {
    let response = auth(connection, connection.client.get(format!("{}{}", connection.dashboard_url, path)))
        .send()
        .await
        .map_err(|error| format!("RocketMQ Dashboard request failed: {error}"))?;
    dashboard_response(response).await
}

async fn dashboard_post_json(
    connection: &RocketMqConnection,
    path: &str,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let response =
        auth(connection, connection.client.post(format!("{}{}", connection.dashboard_url, path)).json(&payload))
            .send()
            .await
            .map_err(|error| format!("RocketMQ Dashboard request failed: {error}"))?;
    dashboard_response(response).await
}

async fn dashboard_post_form(connection: &RocketMqConnection, path: &str) -> Result<serde_json::Value, String> {
    let response = auth(connection, connection.client.post(format!("{}{}", connection.dashboard_url, path)))
        .send()
        .await
        .map_err(|error| format!("RocketMQ Dashboard request failed: {error}"))?;
    dashboard_response(response).await
}

fn auth(connection: &RocketMqConnection, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if !connection.config.username.is_empty() {
        request.basic_auth(&connection.config.username, Some(&connection.config.password))
    } else {
        request
    }
}

async fn dashboard_response(response: reqwest::Response) -> Result<serde_json::Value, String> {
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!("RocketMQ Dashboard returned {status}. Response: {body}"));
    }
    if body.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&body)
        .map_err(|error| format!("RocketMQ Dashboard JSON parse failed: {error}. Response: {body}"))
}

fn dashboard_url(config: &ConnectionConfig, host: &str) -> Result<String, String> {
    if let Some(value) = url_param(config, &["dashboard_url", "dashboardUrl", "admin_url", "adminUrl"]) {
        return Ok(value.trim_end_matches('/').to_string());
    }
    if config.port != 9876 {
        let scheme = if config.ssl { "https" } else { "http" };
        return Ok(format!("{scheme}://{}:{}", host, config.port));
    }
    Err(
        "RocketMQ management requires RocketMQ Dashboard/admin HTTP API. Set dashboardUrl in URL parameters, e.g. rocketmq://namesrv:9876?dashboardUrl=http://127.0.0.1:8080"
            .to_string(),
    )
}

fn topic_names_from_value(value: &serde_json::Value) -> Vec<String> {
    let mut names = Vec::new();
    collect_topic_names(value, &mut names);
    names.sort();
    names.dedup();
    names
}

fn collect_topic_names(value: &serde_json::Value, names: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => {
            if is_topic_name(text) {
                names.push(text.to_string());
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_topic_names(item, names);
            }
        }
        serde_json::Value::Object(object) => {
            for (key, value) in object {
                if matches!(
                    key.as_str(),
                    "topic" | "topicName" | "name" | "topicNameList" | "topicList" | "data" | "result"
                ) {
                    collect_topic_names(value, names);
                }
            }
        }
        _ => {}
    }
}

fn messages_from_value(value: &serde_json::Value) -> Vec<RocketMqMessage> {
    let mut messages = Vec::new();
    collect_messages(value, &mut messages);
    messages
}

fn collect_messages(value: &serde_json::Value, messages: &mut Vec<RocketMqMessage>) {
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                collect_messages(item, messages);
            }
        }
        serde_json::Value::Object(object) => {
            if object.contains_key("msgId") || object.contains_key("messageId") {
                messages.push(RocketMqMessage {
                    msg_id: json_string(value, &["msgId", "messageId", "offsetMsgId"]),
                    topic: json_string(value, &["topic", "topicName"]),
                    keys: json_string(value, &["keys", "key"]),
                    tags: json_string(value, &["tags", "tag"]),
                    store_time: json_i64(value, &["storeTimestamp", "storeTime", "bornTimestamp"]),
                    body: json_string(value, &["messageBody", "body", "bodyString"]),
                    raw: value.clone(),
                });
                return;
            }
            for nested in object.values() {
                collect_messages(nested, messages);
            }
        }
        _ => {}
    }
}

fn is_topic_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && !trimmed.contains('\n')
        && !trimmed.contains('{')
        && !trimmed.contains('}')
        && trimmed.len() <= 256
}

fn json_string(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(serde_json::Value::as_str) {
            return text.to_string();
        }
    }
    String::new()
}

fn json_i64(value: &serde_json::Value, keys: &[&str]) -> Option<i64> {
    for key in keys {
        if let Some(number) = value.get(*key).and_then(serde_json::Value::as_i64) {
            return Some(number);
        }
    }
    None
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

fn percent_encode(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0)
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
            id: "rocketmq".to_string(),
            name: "RocketMQ".to_string(),
            db_type: DatabaseType::RocketMq,
            driver_profile: None,
            driver_label: None,
            url_params: Some("dashboardUrl=http://127.0.0.1:8080".to_string()),
            host: "127.0.0.1".to_string(),
            port: 9876,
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
    fn requires_dashboard_url_for_nameserver_default_port() {
        let mut cfg = config();
        cfg.url_params = None;
        assert!(dashboard_url(&cfg, "namesrv").is_err());
        assert_eq!(dashboard_url(&config(), "namesrv").unwrap(), "http://127.0.0.1:8080");
    }

    #[test]
    fn extracts_topics_from_dashboard_shapes() {
        let value = serde_json::json!({ "data": { "topicList": ["orders", "payments"] } });
        assert_eq!(topic_names_from_value(&value), vec!["orders".to_string(), "payments".to_string()]);
    }
}
