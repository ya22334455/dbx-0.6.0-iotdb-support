use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

const DEFAULT_NACOS_TOKEN_TTL_SECS: u64 = 18_000;
const NACOS_TOKEN_REFRESH_SKEW_SECS: u64 = 60;

#[derive(Clone)]
pub struct NacosConnection {
    pub config: ConnectionConfig,
    pub base_url: String,
    token: Arc<Mutex<Option<NacosAccessToken>>>,
    auth_disabled: Arc<AtomicBool>,
    pub client: reqwest::Client,
}

#[derive(Clone, Debug)]
struct NacosAccessToken {
    value: String,
    expires_at: Option<Instant>,
}

impl NacosAccessToken {
    fn is_fresh(&self) -> bool {
        match self.expires_at {
            Some(expires_at) => Instant::now() + Duration::from_secs(NACOS_TOKEN_REFRESH_SKEW_SECS) < expires_at,
            None => true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosNamespaceInfo {
    pub namespace_id: String,
    pub name: String,
    pub description: String,
    pub config_count: Option<i64>,
    pub namespace_type: Option<i64>,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NacosServiceInfo {
    pub name: String,
    pub group_name: String,
    pub protect_threshold: Option<f64>,
    pub metadata: serde_json::Value,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosNamespaceMutation {
    pub namespace_id: Option<String>,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NacosServiceMutation {
    pub namespace_id: Option<String>,
    pub service_name: String,
    pub group_name: Option<String>,
    pub protect_threshold: Option<f64>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NacosInstanceMutation {
    pub namespace_id: Option<String>,
    pub service_name: String,
    pub group_name: Option<String>,
    pub ip: String,
    pub port: u16,
    pub cluster_name: Option<String>,
    pub weight: Option<f64>,
    pub enabled: Option<bool>,
    pub ephemeral: Option<bool>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NacosInstanceInfo {
    pub ip: String,
    pub port: u16,
    pub healthy: bool,
    pub enabled: bool,
    pub ephemeral: Option<bool>,
    pub weight: Option<f64>,
    pub cluster_name: String,
    pub service_name: String,
    pub metadata: serde_json::Value,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigInfo {
    pub data_id: String,
    pub group: String,
    pub namespace_id: String,
    pub app_name: String,
    pub config_type: String,
    pub content: Option<String>,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigPage {
    pub configs: Vec<NacosConfigInfo>,
    pub total_count: u64,
    pub page_no: u32,
    pub page_size: u32,
    pub fetched_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigQuery {
    pub namespace_id: Option<String>,
    pub data_id: Option<String>,
    pub group: Option<String>,
    pub content: Option<String>,
    pub page_no: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigMutation {
    pub namespace_id: Option<String>,
    pub data_id: String,
    pub group: String,
    pub content: String,
    pub config_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigHistoryQuery {
    pub namespace_id: Option<String>,
    pub data_id: String,
    pub group: String,
    pub page_no: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigHistoryInfo {
    pub id: String,
    pub last_id: Option<i64>,
    pub data_id: String,
    pub group: String,
    pub namespace_id: String,
    pub app_name: String,
    pub md5: String,
    pub content: Option<String>,
    pub src_ip: String,
    pub src_user: String,
    pub op_type: String,
    pub created_time: String,
    pub last_modified_time: String,
    pub encrypted_data_key: String,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigWatchRequest {
    pub watch_id: String,
    pub namespace_id: Option<String>,
    pub data_id: String,
    pub group: String,
    #[serde(default)]
    pub initial_content: Option<String>,
    #[serde(default)]
    pub long_poll_timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigWatchInfo {
    pub watch_id: String,
    pub connection_id: String,
    pub namespace_id: String,
    pub data_id: String,
    pub group: String,
    pub initial_md5: String,
    pub started_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NacosConfigWatchEvent {
    pub watch_id: String,
    pub connection_id: String,
    pub namespace_id: String,
    pub data_id: String,
    pub group: String,
    pub status: String,
    pub content: Option<String>,
    pub md5: Option<String>,
    pub error: Option<String>,
    pub at_ms: i64,
}

impl NacosConfigWatchEvent {
    pub fn started(info: &NacosConfigWatchInfo) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            namespace_id: info.namespace_id.clone(),
            data_id: info.data_id.clone(),
            group: info.group.clone(),
            status: "started".to_string(),
            content: None,
            md5: Some(info.initial_md5.clone()),
            error: None,
            at_ms: info.started_at_ms,
        }
    }

    pub fn changed(info: &NacosConfigWatchInfo, content: String, md5: String) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            namespace_id: info.namespace_id.clone(),
            data_id: info.data_id.clone(),
            group: info.group.clone(),
            status: "changed".to_string(),
            content: Some(content),
            md5: Some(md5),
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn deleted(info: &NacosConfigWatchInfo) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            namespace_id: info.namespace_id.clone(),
            data_id: info.data_id.clone(),
            group: info.group.clone(),
            status: "deleted".to_string(),
            content: None,
            md5: Some(String::new()),
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn stopped(info: &NacosConfigWatchInfo) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            namespace_id: info.namespace_id.clone(),
            data_id: info.data_id.clone(),
            group: info.group.clone(),
            status: "stopped".to_string(),
            content: None,
            md5: None,
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn error(
        watch_id: &str,
        connection_id: &str,
        namespace_id: &str,
        data_id: &str,
        group: &str,
        error: String,
    ) -> Self {
        Self {
            watch_id: watch_id.to_string(),
            connection_id: connection_id.to_string(),
            namespace_id: namespace_id.to_string(),
            data_id: data_id.to_string(),
            group: group.to_string(),
            status: "error".to_string(),
            content: None,
            md5: None,
            error: Some(error),
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<NacosConnection, String> {
    let base_url = base_url(config, host, port);
    // DBX resolves explicitly configured transport layers to an endpoint before building this client.
    let client = reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(timeout)
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().clamp(1, 300)))
        .build()
        .map_err(|error| format!("Nacos HTTP client build failed: {error}"))?;
    let (token, auth_disabled) = authenticate_with_status(config, &client, &base_url).await?;
    let connection = NacosConnection {
        config: config.clone(),
        base_url,
        token: Arc::new(Mutex::new(token)),
        auth_disabled: Arc::new(AtomicBool::new(auth_disabled)),
        client,
    };
    test_connection(&connection).await?;
    Ok(connection)
}

pub async fn test_connection(connection: &NacosConnection) -> Result<(), String> {
    let _ = list_namespaces(connection).await?;
    Ok(())
}

pub async fn list_namespaces(connection: &NacosConnection) -> Result<Vec<NacosNamespaceInfo>, String> {
    let value = nacos_get_json(connection, "/v1/console/namespaces", &[]).await?;
    let mut namespaces = namespaces_from_value(&value);
    if namespaces.is_empty() {
        namespaces.push(NacosNamespaceInfo {
            namespace_id: String::new(),
            name: "public".to_string(),
            description: String::new(),
            config_count: None,
            namespace_type: None,
            raw: serde_json::json!({ "namespace": "", "namespaceShowName": "public" }),
        });
    }
    namespaces.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.namespace_id.cmp(&right.namespace_id))
    });
    Ok(namespaces)
}

pub async fn create_namespace(connection: &NacosConnection, request: NacosNamespaceMutation) -> Result<(), String> {
    ensure_required("Nacos namespace name", &request.name)?;
    let mut form = vec![
        ("namespaceName", request.name.trim().to_string()),
        ("namespaceDesc", request.description.unwrap_or_default()),
    ];
    if let Some(namespace_id) = request.namespace_id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        form.push(("customNamespaceId", namespace_id.to_string()));
    }
    let (status, body) = send_authed(connection, "Nacos create namespace", || {
        connection.client.post(endpoint(connection, "/v1/console/namespaces")).form(&form)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos create namespace")
}

pub async fn update_namespace(connection: &NacosConnection, request: NacosNamespaceMutation) -> Result<(), String> {
    let namespace_id = request.namespace_id.as_deref().unwrap_or_default();
    ensure_required("Nacos namespace ID", namespace_id)?;
    ensure_required("Nacos namespace name", &request.name)?;
    let form = vec![
        ("namespace", namespace_id.trim().to_string()),
        ("namespaceShowName", request.name.trim().to_string()),
        ("namespaceDesc", request.description.unwrap_or_default()),
    ];
    let (status, body) = send_authed(connection, "Nacos update namespace", || {
        connection.client.put(endpoint(connection, "/v1/console/namespaces")).form(&form)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos update namespace")
}

pub async fn delete_namespace(connection: &NacosConnection, namespace_id: &str) -> Result<(), String> {
    ensure_required("Nacos namespace ID", namespace_id)?;
    let (status, body) = send_authed(connection, "Nacos delete namespace", || {
        connection
            .client
            .delete(endpoint(connection, "/v1/console/namespaces"))
            .query(&[("namespaceId", namespace_id.trim().to_string())])
    })
    .await?;
    nacos_success_body(status, &body, "Nacos delete namespace")
}

pub async fn list_services(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
) -> Result<Vec<NacosServiceInfo>, String> {
    let namespace_id = normalize_namespace(namespace_id);
    let group_name = normalize_group(group_name);
    let value = nacos_get_json(
        connection,
        "/v1/ns/service/list",
        &[
            ("pageNo", "1".to_string()),
            ("pageSize", "500".to_string()),
            ("namespaceId", namespace_id),
            ("groupName", group_name.clone()),
        ],
    )
    .await?;
    let mut services = services_from_value(&value, &group_name);
    services.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(services)
}

pub async fn get_service(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<NacosServiceInfo, String> {
    ensure_required("Nacos service name", service_name)?;
    let group_name = normalize_group(group_name);
    let value = nacos_get_json(
        connection,
        "/v1/ns/service",
        &[
            ("serviceName", service_name.trim().to_string()),
            ("namespaceId", normalize_namespace(namespace_id)),
            ("groupName", group_name.clone()),
        ],
    )
    .await?;
    service_from_value(value.get("data").unwrap_or(&value), &group_name)
        .ok_or_else(|| format!("Nacos service not found: {service_name}"))
}

pub async fn create_service(connection: &NacosConnection, request: NacosServiceMutation) -> Result<(), String> {
    ensure_required("Nacos service name", &request.service_name)?;
    let mut form = vec![
        ("serviceName", request.service_name.trim().to_string()),
        ("namespaceId", normalize_namespace(request.namespace_id.as_deref())),
        ("groupName", normalize_group(request.group_name.as_deref())),
        ("protectThreshold", request.protect_threshold.unwrap_or(0.0).clamp(0.0, 1.0).to_string()),
    ];
    if let Some(metadata) = metadata_form_value("Nacos service metadata", request.metadata.as_ref())? {
        form.push(("metadata", metadata));
    }
    let (status, body) = send_authed(connection, "Nacos create service", || {
        connection.client.post(endpoint(connection, "/v1/ns/service")).form(&form)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos create service")
}

pub async fn update_service(connection: &NacosConnection, request: NacosServiceMutation) -> Result<(), String> {
    ensure_required("Nacos service name", &request.service_name)?;
    let mut form = vec![
        ("serviceName", request.service_name.trim().to_string()),
        ("namespaceId", normalize_namespace(request.namespace_id.as_deref())),
        ("groupName", normalize_group(request.group_name.as_deref())),
    ];
    if let Some(protect_threshold) = request.protect_threshold {
        form.push(("protectThreshold", protect_threshold.clamp(0.0, 1.0).to_string()));
    }
    if let Some(metadata) = metadata_form_value("Nacos service metadata", request.metadata.as_ref())? {
        form.push(("metadata", metadata));
    }
    let (status, body) = send_authed(connection, "Nacos update service", || {
        connection.client.put(endpoint(connection, "/v1/ns/service")).form(&form)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos update service")
}

pub async fn delete_service(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<(), String> {
    ensure_required("Nacos service name", service_name)?;
    let (status, body) = send_authed(connection, "Nacos delete service", || {
        connection.client.delete(endpoint(connection, "/v1/ns/service")).query(&[
            ("serviceName", service_name.trim().to_string()),
            ("namespaceId", normalize_namespace(namespace_id)),
            ("groupName", normalize_group(group_name)),
        ])
    })
    .await?;
    nacos_success_body(status, &body, "Nacos delete service")
}

pub async fn list_instances(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<Vec<NacosInstanceInfo>, String> {
    ensure_required("Nacos service name", service_name)?;
    let value = nacos_get_json(
        connection,
        "/v1/ns/instance/list",
        &[
            ("serviceName", service_name.trim().to_string()),
            ("namespaceId", normalize_namespace(namespace_id)),
            ("groupName", normalize_group(group_name)),
        ],
    )
    .await?;
    Ok(instances_from_value(&value))
}

pub async fn update_instance(connection: &NacosConnection, request: NacosInstanceMutation) -> Result<(), String> {
    let form = instance_form(&request)?;
    let (status, body) = send_authed(connection, "Nacos update instance", || {
        connection.client.put(endpoint(connection, "/v1/ns/instance")).form(&form)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos update instance")
}

pub async fn delete_instance(connection: &NacosConnection, request: NacosInstanceMutation) -> Result<(), String> {
    let query = instance_form(&request)?;
    let (status, body) = send_authed(connection, "Nacos delete instance", || {
        connection.client.delete(endpoint(connection, "/v1/ns/instance")).query(&query)
    })
    .await?;
    nacos_success_body(status, &body, "Nacos delete instance")
}

pub async fn list_configs(connection: &NacosConnection, query: NacosConfigQuery) -> Result<NacosConfigPage, String> {
    let namespace_id = normalize_namespace(query.namespace_id.as_deref());
    let group = query.group.unwrap_or_default();
    let data_id = query.data_id.unwrap_or_default();
    let content_keyword = query.content.as_deref().map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
    let page_no = query.page_no.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(100).clamp(1, 500);
    let value = nacos_get_json(
        connection,
        "/v1/cs/configs",
        &[
            ("search", "blur".to_string()),
            ("dataId", data_id),
            ("group", group),
            ("tenant", namespace_id.clone()),
            ("pageNo", page_no.to_string()),
            ("pageSize", page_size.to_string()),
        ],
    )
    .await?;
    let mut page = config_page_from_value(&value, page_no, page_size);
    if let Some(keyword) = content_keyword {
        let needle = keyword.to_lowercase();
        let mut filtered = Vec::new();
        for mut config in page.configs {
            let content = get_config(connection, Some(&namespace_id), &config.data_id, &config.group).await?;
            if content.to_lowercase().contains(&needle) {
                config.content = Some(content);
                filtered.push(config);
            }
        }
        page.configs = filtered;
    }
    Ok(page)
}

pub async fn get_config(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
) -> Result<String, String> {
    ensure_required("Nacos Data ID", data_id)?;
    ensure_required("Nacos Group", group)?;
    nacos_get_text(
        connection,
        "/v1/cs/configs",
        &[
            ("dataId", data_id.trim().to_string()),
            ("group", group.trim().to_string()),
            ("tenant", normalize_namespace(namespace_id)),
        ],
    )
    .await
}

pub async fn get_config_optional(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
) -> Result<Option<String>, String> {
    ensure_required("Nacos Data ID", data_id)?;
    ensure_required("Nacos Group", group)?;
    let query = [
        ("dataId", data_id.trim().to_string()),
        ("group", group.trim().to_string()),
        ("tenant", normalize_namespace(namespace_id)),
    ];
    let (status, body) = send_authed(connection, "Nacos get config", || {
        connection.client.get(endpoint(connection, "/v1/cs/configs")).query(&query)
    })
    .await?;
    if status == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    require_success(status, body, "Nacos get config").map(Some)
}

pub async fn poll_config_listener(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
    content_md5: &str,
    long_poll_timeout_ms: u64,
    no_hangup: bool,
) -> Result<bool, String> {
    ensure_required("Nacos Data ID", data_id)?;
    ensure_required("Nacos Group", group)?;
    let data_id = data_id.trim();
    let group = group.trim();
    let tenant = normalize_namespace(namespace_id);
    let timeout_ms = long_poll_timeout_ms.clamp(1_000, 30_000);
    let listening_configs = build_listening_configs_payload(data_id, group, content_md5, &tenant);
    let form = [("Listening-Configs", listening_configs)];
    let req_timeout = Duration::from_millis(if no_hangup { 10_000 } else { timeout_ms.saturating_add(15_000) });

    let (status, body) = send_authed(connection, "Nacos config listener", || {
        let mut req = connection
            .client
            .post(endpoint(connection, "/v1/cs/configs/listener"))
            .header("Long-Pulling-Timeout", timeout_ms.to_string())
            .timeout(req_timeout)
            .form(&form);
        if no_hangup {
            req = req.header("Long-Pulling-Timeout-No-Hangup", "true");
        }
        req
    })
    .await?;
    let body = require_success(status, body, "Nacos config listener")?;
    Ok(listener_response_matches_config(&body, data_id, group, &tenant))
}

pub fn config_content_md5(content: &str) -> String {
    md5_hex(content.as_bytes())
}

pub fn normalize_watch_namespace(namespace_id: Option<&str>) -> String {
    normalize_namespace(namespace_id)
}

fn build_listening_configs_payload(data_id: &str, group: &str, content_md5: &str, tenant: &str) -> String {
    const WORD_SEP: char = '\x02';
    const LINE_SEP: char = '\x01';
    if tenant.is_empty() {
        format!("{data_id}{WORD_SEP}{group}{WORD_SEP}{content_md5}{LINE_SEP}")
    } else {
        format!("{data_id}{WORD_SEP}{group}{WORD_SEP}{content_md5}{WORD_SEP}{tenant}{LINE_SEP}")
    }
}

fn listener_response_matches_config(body: &str, data_id: &str, group: &str, tenant: &str) -> bool {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return false;
    }
    let decoded = percent_encoding::percent_decode_str(trimmed).decode_utf8_lossy();
    for line in decoded.split('\x01') {
        let line = line.trim_matches(['\r', '\n']);
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('\x02');
        let resp_data_id = parts.next().unwrap_or("");
        let resp_group = parts.next().unwrap_or("");
        let resp_tenant = parts.next().unwrap_or("");
        if resp_data_id == data_id && resp_group == group && resp_tenant == tenant {
            return true;
        }
    }
    false
}

fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14,
        20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6,
        10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8,
        0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340,
        0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87,
        0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
        0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039,
        0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92,
        0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut data = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in data.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let offset = i * 4;
            *word = u32::from_le_bytes([chunk[offset], chunk[offset + 1], chunk[offset + 2], chunk[offset + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());

    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(32);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub async fn publish_config(connection: &NacosConnection, request: NacosConfigMutation) -> Result<(), String> {
    ensure_required("Nacos Data ID", &request.data_id)?;
    ensure_required("Nacos Group", &request.group)?;
    let mut form = vec![
        ("dataId", request.data_id.trim().to_string()),
        ("group", request.group.trim().to_string()),
        ("tenant", normalize_namespace(request.namespace_id.as_deref())),
        ("content", request.content),
    ];
    if let Some(config_type) = request.config_type.filter(|value| !value.trim().is_empty()) {
        form.push(("type", config_type.trim().to_string()));
    }
    let (status, body) = send_authed(connection, "Nacos publish config", || {
        connection.client.post(endpoint(connection, "/v1/cs/configs")).form(&form)
    })
    .await?;
    let body = require_success(status, body, "Nacos publish config")?;
    if body.trim().eq_ignore_ascii_case("true") {
        Ok(())
    } else {
        Err(format!("Nacos publish config failed. Response: {body}"))
    }
}

pub async fn delete_config(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
) -> Result<(), String> {
    ensure_required("Nacos Data ID", data_id)?;
    ensure_required("Nacos Group", group)?;
    let (status, body) = send_authed(connection, "Nacos delete config", || {
        connection.client.delete(endpoint(connection, "/v1/cs/configs")).query(&[
            ("dataId", data_id.trim().to_string()),
            ("group", group.trim().to_string()),
            ("tenant", normalize_namespace(namespace_id)),
        ])
    })
    .await?;
    let body = require_success(status, body, "Nacos delete config")?;
    if body.trim().eq_ignore_ascii_case("true") {
        Ok(())
    } else {
        Err(format!("Nacos delete config failed. Response: {body}"))
    }
}

pub async fn list_config_history(
    connection: &NacosConnection,
    query: NacosConfigHistoryQuery,
) -> Result<Vec<NacosConfigHistoryInfo>, String> {
    ensure_required("Nacos Data ID", &query.data_id)?;
    ensure_required("Nacos Group", &query.group)?;
    let value = nacos_get_json(
        connection,
        "/v2/cs/history/list",
        &[
            ("dataId", query.data_id.trim().to_string()),
            ("group", query.group.trim().to_string()),
            ("namespaceId", normalize_namespace(query.namespace_id.as_deref())),
            ("pageNo", query.page_no.unwrap_or(1).max(1).to_string()),
            ("pageSize", query.page_size.unwrap_or(100).clamp(1, 500).to_string()),
        ],
    )
    .await?;
    Ok(config_history_list_from_value(&value))
}

pub async fn get_config_history(
    connection: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
    history_id: &str,
) -> Result<NacosConfigHistoryInfo, String> {
    ensure_required("Nacos Data ID", data_id)?;
    ensure_required("Nacos Group", group)?;
    ensure_required("Nacos history ID", history_id)?;
    let value = nacos_get_json(
        connection,
        "/v2/cs/history",
        &[
            ("dataId", data_id.trim().to_string()),
            ("group", group.trim().to_string()),
            ("namespaceId", normalize_namespace(namespace_id)),
            ("nid", history_id.trim().to_string()),
        ],
    )
    .await?;
    config_history_from_value(value.get("data").unwrap_or(&value)).ok_or("Nacos history entry not found".to_string())
}

async fn authenticate_with_status(
    config: &ConnectionConfig,
    client: &reqwest::Client,
    base_url: &str,
) -> Result<(Option<NacosAccessToken>, bool), String> {
    if config.username.trim().is_empty() {
        return Ok((None, false));
    }
    let login_paths = ["/v1/auth/users/login", "/v1/auth/login"];
    let mut unsupported_count = 0usize;
    for path in login_paths {
        let login_url = format!("{base_url}{path}");
        let response = client
            .post(login_url)
            .form(&[("username", config.username.trim()), ("password", config.password.as_str())])
            .send()
            .await
            .map_err(|error| format!("Nacos auth request failed: {error}"))?;
        let status = response.status();
        let body = response.text().await.map_err(|error| error.to_string())?;
        if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
            unsupported_count += 1;
            continue;
        }
        if !status.is_success() {
            return Err(format!("Nacos auth returned {status}. Response: {body}"));
        }
        let value: serde_json::Value = serde_json::from_str(&body)
            .map_err(|error| format!("Nacos auth JSON parse failed: {error}. Response: {body}"))?;
        return Ok((token_from_login_value(&value), false));
    }
    Ok((None, unsupported_count == login_paths.len()))
}

fn token_from_login_value(value: &serde_json::Value) -> Option<NacosAccessToken> {
    let token = value
        .get("accessToken")
        .or_else(|| value.get("access_token"))
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())?;
    let ttl_secs = value
        .get("tokenTtl")
        .or_else(|| value.get("token_ttl"))
        .and_then(serde_json::Value::as_u64)
        .filter(|ttl| *ttl > 0)
        .unwrap_or(DEFAULT_NACOS_TOKEN_TTL_SECS);
    Some(NacosAccessToken {
        value: token.to_string(),
        expires_at: Instant::now().checked_add(Duration::from_secs(ttl_secs)),
    })
}

async fn nacos_get_json(
    connection: &NacosConnection,
    path: &str,
    query: &[(&str, String)],
) -> Result<serde_json::Value, String> {
    let text = nacos_get_text(connection, path, query).await?;
    serde_json::from_str(&text).map_err(|error| format!("Nacos JSON parse failed: {error}. Response: {text}"))
}

async fn nacos_get_text(connection: &NacosConnection, path: &str, query: &[(&str, String)]) -> Result<String, String> {
    let (status, body) =
        send_authed(connection, "Nacos request", || connection.client.get(endpoint(connection, path)).query(query))
            .await?;
    require_success(status, body, "Nacos request")
}

async fn send_authed<F>(connection: &NacosConnection, label: &str, build: F) -> Result<(StatusCode, String), String>
where
    F: Fn() -> reqwest::RequestBuilder,
{
    ensure_fresh_token(connection).await?;
    let first = match dispatch(connection, build(), label).await {
        Ok(result) => result,
        Err(error) if is_nacos_transport_error(&error) => dispatch(connection, build(), label).await?,
        Err(error) => return Err(error),
    };
    if !is_nacos_auth_failure(first.0, &first.1) {
        return Ok(first);
    }
    if connection.config.username.trim().is_empty() {
        return Ok(first);
    }
    clear_cached_token(connection);
    refresh_access_token(connection).await?;
    dispatch(connection, build(), label).await
}

async fn dispatch(
    connection: &NacosConnection,
    request: reqwest::RequestBuilder,
    label: &str,
) -> Result<(StatusCode, String), String> {
    let response = auth(connection, request).send().await.map_err(|error| format!("{label} failed: {error}"))?;
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    Ok((status, body))
}

fn require_success(status: StatusCode, body: String, label: &str) -> Result<String, String> {
    if !status.is_success() {
        return Err(format!("{label} returned {status}. Response: {body}"));
    }
    Ok(body)
}

fn nacos_success_body(status: StatusCode, body: &str, label: &str) -> Result<(), String> {
    let body = require_success(status, body.to_string(), label)?;
    let trimmed = body.trim();
    if trimmed.eq_ignore_ascii_case("true") || trimmed.eq_ignore_ascii_case("ok") {
        return Ok(());
    }
    if serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|value| json_i64(&value, &["code"])) == Some(200)
    {
        return Ok(());
    }
    Err(format!("{label} failed. Response: {body}"))
}

fn auth(connection: &NacosConnection, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    if let Some(token) = current_token(connection).filter(|value| !value.is_empty()) {
        request.bearer_auth(&token).query(&[("accessToken", token)])
    } else {
        request
    }
}

async fn ensure_fresh_token(connection: &NacosConnection) -> Result<(), String> {
    if connection.config.username.trim().is_empty() {
        return Ok(());
    }
    let needs_refresh = {
        let guard = lock_token(connection);
        match guard.as_ref() {
            Some(token) => !token.is_fresh(),
            None => !connection.auth_disabled.load(Ordering::Relaxed),
        }
    };
    if needs_refresh {
        refresh_access_token(connection).await?;
    }
    Ok(())
}

fn clear_cached_token(connection: &NacosConnection) {
    *lock_token(connection) = None;
    connection.auth_disabled.store(false, Ordering::Relaxed);
}

async fn refresh_access_token(connection: &NacosConnection) -> Result<(), String> {
    let (token, auth_disabled) =
        authenticate_with_status(&connection.config, &connection.client, &connection.base_url).await?;
    connection.auth_disabled.store(auth_disabled, Ordering::Relaxed);
    *lock_token(connection) = token;
    Ok(())
}

fn current_token(connection: &NacosConnection) -> Option<String> {
    lock_token(connection).as_ref().map(|token| token.value.clone())
}

fn lock_token(connection: &NacosConnection) -> std::sync::MutexGuard<'_, Option<NacosAccessToken>> {
    connection.token.lock().unwrap_or_else(|error| error.into_inner())
}

fn contains_nacos_auth_phrase(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("token expired")
        || lower.contains("token invalid")
        || lower.contains("invalid token")
        || lower.contains("unknown user")
        || lower.contains("user not found")
        || lower.contains("auth failed")
        || lower.contains("authentication failed")
        || lower.contains("access denied")
        || lower.contains("unauthorized")
        || lower.contains("no permission")
        || lower.contains("please login")
        || lower.contains("jwt")
}

fn is_nacos_auth_failure(status: StatusCode, body: &str) -> bool {
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return true;
    }
    if !status.is_success() && contains_nacos_auth_phrase(body) {
        return true;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(code) = json_i64(&value, &["code", "status"]) {
            if matches!(code, 401 | 403) {
                return true;
            }
            if code != 0 && code != 200 {
                let message = json_string(&value, &["message", "msg", "error"]);
                if contains_nacos_auth_phrase(&message) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_nacos_transport_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    if lower.contains(" returned 4") || lower.contains("json parse failed") {
        return false;
    }
    lower.contains("request failed:")
        || lower.contains("connection reset")
        || lower.contains("connection refused")
        || lower.contains("connection closed")
        || lower.contains("closed before message completed")
        || lower.contains("broken pipe")
        || lower.contains("unexpected eof")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("os error 10053")
        || lower.contains("os error 10054")
        || lower.contains("os error 10060")
        || lower.contains("os error 10061")
        || lower.contains("error sending request")
        || lower.contains("channel closed")
        || lower.contains("hyper")
        || lower.contains("network unreachable")
        || lower.contains("host unreachable")
        || lower.contains("dns error")
}

pub fn is_nacos_connect_refused(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("connection refused")
        || lower.contains("os error 10061")
        || lower.contains("error trying to connect")
}

pub fn is_nacos_auth_error_text(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("returned 401") || lower.contains("returned 403") || contains_nacos_auth_phrase(&lower)
}

fn endpoint(connection: &NacosConnection, path: &str) -> String {
    format!("{}{}", connection.base_url, path)
}

fn base_url(config: &ConnectionConfig, host: &str, port: u16) -> String {
    if let Some(value) = url_param(config, &["base_url", "baseUrl", "server_url", "serverUrl"]) {
        return value.trim_end_matches('/').to_string();
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let context_path = url_param(config, &["context_path", "contextPath"])
        .unwrap_or_else(|| "/nacos".to_string())
        .trim()
        .trim_matches('/')
        .to_string();
    if context_path.is_empty() {
        format!("{scheme}://{host}:{port}")
    } else {
        format!("{scheme}://{host}:{port}/{context_path}")
    }
}

fn namespaces_from_value(value: &serde_json::Value) -> Vec<NacosNamespaceInfo> {
    let items = value
        .get("data")
        .and_then(serde_json::Value::as_array)
        .or_else(|| value.get("namespaces").and_then(serde_json::Value::as_array))
        .cloned()
        .unwrap_or_default();
    items
        .into_iter()
        .filter_map(|item| {
            let namespace_id = json_string(&item, &["namespace", "namespaceId", "namespace_id"]);
            let name = json_string(&item, &["namespaceShowName", "namespaceName", "name"]);
            if namespace_id.is_empty() && name.is_empty() {
                return None;
            }
            Some(NacosNamespaceInfo {
                namespace_id,
                name: if name.is_empty() { "public".to_string() } else { name },
                description: json_string(&item, &["namespaceDesc", "description"]),
                config_count: json_i64(&item, &["configCount"]),
                namespace_type: json_i64(&item, &["type"]),
                raw: item,
            })
        })
        .collect()
}

fn services_from_value(value: &serde_json::Value, default_group: &str) -> Vec<NacosServiceInfo> {
    let mut services = Vec::new();
    collect_services(value, default_group, &mut services);
    if services.is_empty() {
        services = service_names_from_value(value)
            .into_iter()
            .map(|name| {
                let (group_name, name) = split_nacos_service_name(&name, default_group);
                NacosServiceInfo {
                    name,
                    group_name,
                    protect_threshold: None,
                    metadata: serde_json::Value::Null,
                    raw: value.clone(),
                }
            })
            .collect();
    }
    services.sort_by(|left, right| {
        left.group_name
            .to_lowercase()
            .cmp(&right.group_name.to_lowercase())
            .then(left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then(left.name.cmp(&right.name))
    });
    services.dedup_by(|left, right| left.name == right.name && left.group_name == right.group_name);
    services
}

fn collect_services(value: &serde_json::Value, default_group: &str, services: &mut Vec<NacosServiceInfo>) {
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                collect_services(item, default_group, services);
            }
        }
        serde_json::Value::Object(object) => {
            if let Some(service) = service_from_value(value, default_group) {
                services.push(service);
                return;
            }
            for (key, value) in object {
                if matches!(key.as_str(), "doms" | "services" | "serviceList" | "data" | "pageItems") {
                    collect_services(value, default_group, services);
                }
            }
        }
        serde_json::Value::String(text) => {
            if !text.trim().is_empty() {
                let (group_name, name) = split_nacos_service_name(text, default_group);
                services.push(NacosServiceInfo {
                    name,
                    group_name,
                    protect_threshold: None,
                    metadata: serde_json::Value::Null,
                    raw: value.clone(),
                });
            }
        }
        _ => {}
    }
}

fn service_from_value(value: &serde_json::Value, default_group: &str) -> Option<NacosServiceInfo> {
    match value {
        serde_json::Value::String(text) if !text.trim().is_empty() => {
            let (group_name, name) = split_nacos_service_name(text, default_group);
            Some(NacosServiceInfo {
                name,
                group_name,
                protect_threshold: None,
                metadata: serde_json::Value::Null,
                raw: value.clone(),
            })
        }
        serde_json::Value::Object(_) => {
            let raw_name = json_string(value, &["serviceName", "name"]);
            if raw_name.is_empty() {
                return None;
            }
            let (parsed_group, name) = split_nacos_service_name(&raw_name, default_group);
            let group_name = {
                let from_json = json_string(value, &["groupName", "group"]);
                if from_json.is_empty() {
                    parsed_group
                } else {
                    from_json
                }
            };
            Some(NacosServiceInfo {
                name,
                group_name,
                protect_threshold: json_f64(value, &["protectThreshold", "protect_threshold"]),
                metadata: value.get("metadata").cloned().unwrap_or(serde_json::Value::Null),
                raw: value.clone(),
            })
        }
        _ => None,
    }
}

fn split_nacos_service_name(value: &str, default_group: &str) -> (String, String) {
    match value.split_once("@@") {
        Some((group, name)) => (normalize_group(Some(group)), name.trim().to_string()),
        None => (normalize_group(Some(default_group)), value.trim().to_string()),
    }
}

fn service_names_from_value(value: &serde_json::Value) -> Vec<String> {
    let mut names = Vec::new();
    collect_service_names(value, &mut names);
    names.sort();
    names.dedup();
    names
}

fn collect_service_names(value: &serde_json::Value, names: &mut Vec<String>) {
    match value {
        serde_json::Value::Array(items) => {
            for item in items {
                collect_service_names(item, names);
            }
        }
        serde_json::Value::Object(object) => {
            for (key, value) in object {
                if matches!(key.as_str(), "doms" | "services" | "serviceList" | "data") {
                    collect_service_names(value, names);
                }
            }
        }
        serde_json::Value::String(text) if !text.trim().is_empty() => names.push(text.to_string()),
        _ => {}
    }
}

fn instances_from_value(value: &serde_json::Value) -> Vec<NacosInstanceInfo> {
    value
        .get("hosts")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let ip = json_string(&item, &["ip"]);
            let port = json_i64(&item, &["port"]).and_then(|value| u16::try_from(value).ok()).unwrap_or(0);
            if ip.is_empty() || port == 0 {
                return None;
            }
            Some(NacosInstanceInfo {
                ip,
                port,
                healthy: json_bool(&item, &["healthy"]).unwrap_or(false),
                enabled: json_bool(&item, &["enabled"]).unwrap_or(true),
                ephemeral: json_bool(&item, &["ephemeral"]),
                weight: json_f64(&item, &["weight"]),
                cluster_name: json_string(&item, &["clusterName"]),
                service_name: json_string(value, &["name", "serviceName"]),
                metadata: item.get("metadata").cloned().unwrap_or(serde_json::Value::Null),
                raw: item,
            })
        })
        .collect()
}

fn instance_form(request: &NacosInstanceMutation) -> Result<Vec<(&'static str, String)>, String> {
    ensure_required("Nacos service name", &request.service_name)?;
    ensure_required("Nacos instance IP", &request.ip)?;
    if request.port == 0 {
        return Err("Nacos instance port is required".to_string());
    }
    let mut form = vec![
        ("serviceName", request.service_name.trim().to_string()),
        ("namespaceId", normalize_namespace(request.namespace_id.as_deref())),
        ("groupName", normalize_group(request.group_name.as_deref())),
        ("ip", request.ip.trim().to_string()),
        ("port", request.port.to_string()),
    ];
    if let Some(cluster_name) = request.cluster_name.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        form.push(("clusterName", cluster_name.to_string()));
    }
    if let Some(weight) = request.weight {
        form.push(("weight", weight.to_string()));
    }
    if let Some(enabled) = request.enabled {
        form.push(("enabled", enabled.to_string()));
    }
    if let Some(ephemeral) = request.ephemeral {
        form.push(("ephemeral", ephemeral.to_string()));
    }
    if let Some(metadata) = metadata_form_value("Nacos instance metadata", request.metadata.as_ref())? {
        form.push(("metadata", metadata));
    }
    Ok(form)
}

fn metadata_form_value(label: &str, metadata: Option<&serde_json::Value>) -> Result<Option<String>, String> {
    match metadata {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(value @ serde_json::Value::Object(_)) => {
            serde_json::to_string(value).map(Some).map_err(|error| format!("{label} JSON encode failed: {error}"))
        }
        Some(_) => Err(format!("{label} must be a JSON object")),
    }
}

fn config_page_from_value(value: &serde_json::Value, page_no: u32, page_size: u32) -> NacosConfigPage {
    let configs = configs_from_value(value);
    let total_count = value
        .get("totalCount")
        .and_then(serde_json::Value::as_u64)
        .or_else(|| value.pointer("/data/totalCount").and_then(serde_json::Value::as_u64))
        .unwrap_or(configs.len() as u64);
    let fetched_count = u32::try_from(configs.len()).unwrap_or(u32::MAX);
    NacosConfigPage { configs, total_count, page_no, page_size, fetched_count }
}

fn configs_from_value(value: &serde_json::Value) -> Vec<NacosConfigInfo> {
    let items = value
        .get("pageItems")
        .and_then(serde_json::Value::as_array)
        .or_else(|| value.get("data").and_then(|data| data.get("pageItems")).and_then(serde_json::Value::as_array))
        .or_else(|| value.get("data").and_then(serde_json::Value::as_array))
        .cloned()
        .unwrap_or_default();
    items
        .into_iter()
        .filter_map(|item| {
            let data_id = json_string(&item, &["dataId", "data_id"]);
            let group = json_string(&item, &["group"]);
            if data_id.is_empty() || group.is_empty() {
                return None;
            }
            Some(NacosConfigInfo {
                data_id,
                group,
                namespace_id: json_string(&item, &["tenant", "namespaceId", "namespace_id"]),
                app_name: json_string(&item, &["appName", "app_name"]),
                config_type: json_string(&item, &["type", "configType"]),
                content: item.get("content").and_then(serde_json::Value::as_str).map(str::to_string),
                raw: item,
            })
        })
        .collect()
}

fn config_history_list_from_value(value: &serde_json::Value) -> Vec<NacosConfigHistoryInfo> {
    let data = value.get("data").unwrap_or(value);
    let items = data
        .get("pageItems")
        .and_then(serde_json::Value::as_array)
        .or_else(|| data.as_array())
        .cloned()
        .unwrap_or_default();
    items.into_iter().filter_map(|item| config_history_from_value(&item)).collect()
}

fn config_history_from_value(item: &serde_json::Value) -> Option<NacosConfigHistoryInfo> {
    let id = json_string_or_number(item, &["id", "nid"]);
    let data_id = json_string(item, &["dataId", "data_id"]);
    let group = json_string(item, &["group"]);
    if id.is_empty() || data_id.is_empty() || group.is_empty() {
        return None;
    }
    Some(NacosConfigHistoryInfo {
        id,
        last_id: json_i64(item, &["lastId", "last_id"]),
        data_id,
        group,
        namespace_id: json_string(item, &["tenant", "namespaceId", "namespace_id"]),
        app_name: json_string(item, &["appName", "app_name"]),
        md5: json_string(item, &["md5"]),
        content: item.get("content").and_then(serde_json::Value::as_str).map(str::to_string),
        src_ip: json_string(item, &["srcIp", "src_ip"]),
        src_user: json_string(item, &["srcUser", "src_user"]),
        op_type: json_string(item, &["opType", "op_type"]),
        created_time: json_string(item, &["createdTime", "created_time"]),
        last_modified_time: json_string(item, &["lastModifiedTime", "last_modified_time"]),
        encrypted_data_key: json_string(item, &["encryptedDataKey", "encrypted_data_key"]),
        raw: item.clone(),
    })
}

fn normalize_namespace(value: Option<&str>) -> String {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some("public") | None => String::new(),
        Some(value) => value.to_string(),
    }
}

fn normalize_group(value: Option<&str>) -> String {
    value.map(str::trim).filter(|value| !value.is_empty()).unwrap_or("DEFAULT_GROUP").to_string()
}

fn ensure_required(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is required"));
    }
    Ok(())
}

fn json_string(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(serde_json::Value::as_str) {
            return text.to_string();
        }
    }
    String::new()
}

fn json_string_or_number(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(serde_json::Value::as_str) {
            return text.to_string();
        }
        if let Some(number) = value.get(*key).and_then(serde_json::Value::as_i64) {
            return number.to_string();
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

fn json_f64(value: &serde_json::Value, keys: &[&str]) -> Option<f64> {
    for key in keys {
        if let Some(number) = value.get(*key).and_then(serde_json::Value::as_f64) {
            return Some(number);
        }
    }
    None
}

fn json_bool(value: &serde_json::Value, keys: &[&str]) -> Option<bool> {
    for key in keys {
        if let Some(value) = value.get(*key).and_then(serde_json::Value::as_bool) {
            return Some(value);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "nacos".to_string(),
            name: "Nacos".to_string(),
            db_type: DatabaseType::Nacos,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 8848,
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
    fn builds_default_base_url() {
        assert_eq!(base_url(&config(), "10.0.0.2", 8848), "http://10.0.0.2:8848/nacos");
        let mut cfg = config();
        cfg.ssl = true;
        cfg.url_params = Some("contextPath=".to_string());
        assert_eq!(base_url(&cfg, "nacos.local", 8848), "https://nacos.local:8848");
    }

    #[test]
    fn parses_namespaces_from_console_response() {
        let value = serde_json::json!({
            "data": [
                { "namespace": "", "namespaceShowName": "public", "configCount": 3 },
                { "namespace": "dev", "namespaceShowName": "dev", "namespaceDesc": "Dev" }
            ]
        });
        let namespaces = namespaces_from_value(&value);
        assert_eq!(namespaces.len(), 2);
        assert_eq!(namespaces[1].namespace_id, "dev");
    }

    #[test]
    fn parses_config_page_items() {
        let value = serde_json::json!({
            "pageItems": [
                { "dataId": "app.yaml", "group": "DEFAULT_GROUP", "tenant": "dev", "type": "yaml" }
            ]
        });
        let configs = configs_from_value(&value);
        assert_eq!(configs[0].data_id, "app.yaml");
        assert_eq!(configs[0].namespace_id, "dev");
    }

    #[test]
    fn parses_config_page_total_before_content_filter() {
        let value = serde_json::json!({
            "totalCount": 240,
            "pageItems": [
                { "dataId": "app.yaml", "group": "DEFAULT_GROUP", "type": "yaml" }
            ]
        });
        let page = config_page_from_value(&value, 1, 100);
        assert_eq!(page.total_count, 240);
        assert_eq!(page.fetched_count, 1);
        assert_eq!(page.configs[0].data_id, "app.yaml");
    }

    #[test]
    fn parses_config_history_page_items() {
        let value = serde_json::json!({
            "code": 0,
            "data": {
                "pageItems": [
                    {
                        "id": "203",
                        "lastId": -1,
                        "dataId": "app.yaml",
                        "group": "DEFAULT_GROUP",
                        "tenant": "dev",
                        "content": "a: 1",
                        "srcIp": "127.0.0.1",
                        "opType": "U"
                    }
                ]
            }
        });
        let history = config_history_list_from_value(&value);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, "203");
        assert_eq!(history[0].content.as_deref(), Some("a: 1"));
    }

    #[test]
    fn parses_login_token_and_ttl() {
        let token = token_from_login_value(&serde_json::json!({
            "accessToken": "nacos-token",
            "tokenTtl": 18000
        }))
        .unwrap();
        assert_eq!(token.value, "nacos-token");
        assert!(token.is_fresh());
        assert!(token.expires_at.unwrap() > Instant::now() + Duration::from_secs(1000));
    }

    #[test]
    fn token_near_expiry_is_not_fresh() {
        let token = NacosAccessToken {
            value: "nacos-token".to_string(),
            expires_at: Some(Instant::now() + Duration::from_secs(10)),
        };
        assert!(!token.is_fresh());
    }

    #[test]
    fn detects_expired_nacos_token_responses() {
        assert!(is_nacos_auth_failure(StatusCode::FORBIDDEN, "unknown user!"));
        assert!(is_nacos_auth_failure(StatusCode::UNAUTHORIZED, "token expired!"));
        assert!(is_nacos_auth_failure(StatusCode::INTERNAL_SERVER_ERROR, "JWT expired at 2026-01-01"));
        assert!(is_nacos_auth_failure(StatusCode::OK, r#"{"code":403,"message":"token invalid!"}"#));
        assert!(is_nacos_auth_failure(StatusCode::OK, r#"{"code":10002,"message":"access denied"}"#));
        assert!(!is_nacos_auth_failure(StatusCode::OK, r#"{"code":200,"data":[]}"#));
        assert!(!is_nacos_auth_failure(StatusCode::OK, r#"{"pageItems":[]}"#));
        assert!(!is_nacos_auth_failure(StatusCode::OK, "security:\n  jwt:\n    secret: abc\n  unauthorized: redirect"));
    }

    #[test]
    fn classifies_nacos_transport_errors() {
        assert!(is_nacos_transport_error(
            "Nacos request failed: error sending request for url (http://127.0.0.1:8848)"
        ));
        assert!(is_nacos_transport_error(
            "Nacos auth request failed: tcp connect error: connection refused (os error 10061)"
        ));
        assert!(is_nacos_transport_error("connection reset by peer (os error 10054)"));
        assert!(is_nacos_connect_refused("Nacos request failed: connection refused (os error 10061)"));
        assert!(!is_nacos_transport_error("Nacos request returned 404 Not Found. Response: config data not exist"));
        assert!(!is_nacos_transport_error("Nacos JSON parse failed: expected value"));
    }

    #[test]
    fn computes_rfc1321_md5_hex() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(md5_hex(b"abcdefghijklmnopqrstuvwxyz"), "c3fcd3d76192e4007dfb496cca67e13b");
    }

    #[test]
    fn builds_and_parses_config_listener_wire_format() {
        assert_eq!(
            build_listening_configs_payload("app.yaml", "DEFAULT_GROUP", "abc123", ""),
            "app.yaml\x02DEFAULT_GROUP\x02abc123\x01"
        );
        assert_eq!(
            build_listening_configs_payload("app.yaml", "DEFAULT_GROUP", "abc123", "dev"),
            "app.yaml\x02DEFAULT_GROUP\x02abc123\x02dev\x01"
        );
        assert!(listener_response_matches_config("app.yaml%02DEFAULT_GROUP%01\n", "app.yaml", "DEFAULT_GROUP", ""));
        assert!(listener_response_matches_config(
            "app.yaml%02DEFAULT_GROUP%02dev%01",
            "app.yaml",
            "DEFAULT_GROUP",
            "dev"
        ));
        assert!(!listener_response_matches_config(
            "app.yaml%02DEFAULT_GROUP%02prod%01",
            "app.yaml",
            "DEFAULT_GROUP",
            "dev"
        ));
        assert!(!listener_response_matches_config("", "app.yaml", "DEFAULT_GROUP", "dev"));
    }
}
