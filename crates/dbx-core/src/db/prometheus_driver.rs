use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct PrometheusConnection {
    pub config: ConnectionConfig,
    pub base_url: String,
    pub client: reqwest::Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrometheusBuildInfo {
    pub version: String,
    pub revision: String,
    pub branch: String,
    pub build_user: String,
    pub build_date: String,
    pub go_version: String,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrometheusTarget {
    pub job: String,
    pub instance: String,
    pub health: String,
    pub scrape_url: String,
    pub last_error: String,
    pub last_scrape: String,
    pub last_scrape_duration: Option<f64>,
    pub labels: Value,
    pub raw: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrometheusQueryRequest {
    pub query: String,
    pub time: Option<String>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PrometheusQueryResult {
    pub result_type: String,
    pub result: Value,
    pub raw: Value,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<PrometheusConnection, String> {
    let connection = build_connection(config, host, port, connect_timeout)?;
    // Fail fast with real Prometheus API error if unreachable / unauthorized.
    let _ = fetch_build_info(&connection).await?;
    Ok(connection)
}

pub async fn build_info(connection: &PrometheusConnection) -> Result<PrometheusBuildInfo, String> {
    fetch_build_info(connection).await
}

pub async fn list_targets(connection: &PrometheusConnection) -> Result<Vec<PrometheusTarget>, String> {
    let body = get_json(connection, "/api/v1/targets", &[]).await?;
    ensure_api_success(&body, "list targets")?;
    let active = body.pointer("/data/activeTargets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let dropped = body.pointer("/data/droppedTargets").and_then(|v| v.as_array()).cloned().unwrap_or_default();

    let mut targets = Vec::with_capacity(active.len() + dropped.len());
    for item in active.into_iter().chain(dropped.into_iter()) {
        targets.push(parse_target(item));
    }
    Ok(targets)
}

pub async fn instant_query(
    connection: &PrometheusConnection,
    request: PrometheusQueryRequest,
) -> Result<PrometheusQueryResult, String> {
    let query = request.query.trim();
    if query.is_empty() {
        return Err("PromQL query is required".to_string());
    }
    let mut params: Vec<(String, String)> = vec![("query".to_string(), query.to_string())];
    if let Some(time) = request.time.as_ref().map(|v| v.trim()).filter(|v| !v.is_empty()) {
        params.push(("time".to_string(), time.to_string()));
    }
    if let Some(timeout_secs) = request.timeout_secs.filter(|v| *v > 0) {
        params.push(("timeout".to_string(), format!("{timeout_secs}s")));
    }
    let body = get_json(connection, "/api/v1/query", &params).await?;
    ensure_api_success(&body, "instant query")?;
    let result_type = body.pointer("/data/resultType").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let result = body.pointer("/data/result").cloned().unwrap_or(Value::Array(vec![]));
    Ok(PrometheusQueryResult { result_type, result, raw: body })
}

fn build_connection(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<PrometheusConnection, String> {
    if host.trim().is_empty() {
        return Err("Prometheus host is required".to_string());
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let base_path = url_param(config, &["base_path", "basePath", "path_prefix", "pathPrefix"])
        .map(|v| normalize_base_path(&v))
        .unwrap_or_default();
    let base_url = format!("{scheme}://{host}:{port}{base_path}");

    let mut headers = HeaderMap::new();
    if let Some(token) = url_param(config, &["bearer_token", "bearerToken", "token"])
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        let value = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|error| format!("Invalid Prometheus bearer token header: {error}"))?;
        headers.insert(AUTHORIZATION, value);
    } else if !config.username.trim().is_empty() {
        let token = BASE64.encode(format!("{}:{}", config.username, config.password).as_bytes());
        let value = HeaderValue::from_str(&format!("Basic {token}"))
            .map_err(|error| format!("Invalid Prometheus basic auth header: {error}"))?;
        headers.insert(AUTHORIZATION, value);
    }

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().max(1)))
        .connect_timeout(connect_timeout.max(Duration::from_secs(1)))
        .default_headers(headers);

    if config.ssl {
        let accept_invalid = url_param(config, &["accept_invalid_certs", "insecure", "tls_insecure"])
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
            .unwrap_or(false);
        if accept_invalid {
            builder = builder.danger_accept_invalid_certs(true);
        }
    }

    let client = builder.build().map_err(|error| format!("Failed to build Prometheus HTTP client: {error}"))?;

    Ok(PrometheusConnection { config: config.clone(), base_url, client })
}

async fn fetch_build_info(connection: &PrometheusConnection) -> Result<PrometheusBuildInfo, String> {
    let body = get_json(connection, "/api/v1/status/buildinfo", &[]).await?;
    ensure_api_success(&body, "buildinfo")?;
    let data = body.get("data").cloned().unwrap_or(Value::Null);
    Ok(PrometheusBuildInfo {
        version: string_field(&data, &["version"]),
        revision: string_field(&data, &["revision"]),
        branch: string_field(&data, &["branch"]),
        build_user: string_field(&data, &["buildUser", "build_user"]),
        build_date: string_field(&data, &["buildDate", "build_date"]),
        go_version: string_field(&data, &["goVersion", "go_version"]),
        raw: body,
    })
}

async fn get_json(connection: &PrometheusConnection, path: &str, query: &[(String, String)]) -> Result<Value, String> {
    let url = format!("{}{}", connection.base_url.trim_end_matches('/'), path);
    let response = connection
        .client
        .get(&url)
        .query(query)
        .send()
        .await
        .map_err(|error| format!("Prometheus request failed ({path}): {error}"))?;
    let status = response.status();
    let text =
        response.text().await.map_err(|error| format!("Prometheus response body read failed ({path}): {error}"))?;
    if !status.is_success() {
        return Err(format!("Prometheus HTTP {status} for {path}: {}", truncate_error(&text)));
    }
    serde_json::from_str(&text)
        .map_err(|error| format!("Prometheus response is not JSON for {path}: {error}; body={}", truncate_error(&text)))
}

fn ensure_api_success(body: &Value, action: &str) -> Result<(), String> {
    let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status.eq_ignore_ascii_case("success") {
        return Ok(());
    }
    let error_type = body.get("errorType").and_then(|v| v.as_str()).unwrap_or("unknown");
    let error = body.get("error").and_then(|v| v.as_str()).unwrap_or("request failed");
    Err(format!("Prometheus {action} failed: status={status} errorType={error_type} error={error}"))
}

fn parse_target(item: Value) -> PrometheusTarget {
    let labels = item.get("labels").cloned().unwrap_or(Value::Object(Default::default()));
    let job = labels.get("job").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let instance = labels.get("instance").and_then(|v| v.as_str()).unwrap_or("").to_string();
    PrometheusTarget {
        job,
        instance,
        health: string_field(&item, &["health"]),
        scrape_url: string_field(&item, &["scrapeUrl", "scrape_url"]),
        last_error: string_field(&item, &["lastError", "last_error"]),
        last_scrape: string_field(&item, &["lastScrape", "last_scrape"]),
        last_scrape_duration: item
            .get("lastScrapeDuration")
            .or_else(|| item.get("last_scrape_duration"))
            .and_then(|v| v.as_f64()),
        labels,
        raw: item,
    }
}

fn string_field(value: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(|v| v.as_str()) {
            return text.to_string();
        }
    }
    String::new()
}

fn normalize_base_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return String::new();
    }
    let with_slash = if trimmed.starts_with('/') { trimmed.to_string() } else { format!("/{trimmed}") };
    with_slash.trim_end_matches('/').to_string()
}

fn truncate_error(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= 300 {
        return compact;
    }
    let clipped: String = compact.chars().take(300).collect();
    format!("{clipped}...")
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
            id: "prom".to_string(),
            name: "Prometheus".to_string(),
            db_type: DatabaseType::Prometheus,
            driver_profile: None,
            driver_label: None,
            url_params: Some("base_path=/prometheus".to_string()),
            host: "127.0.0.1".to_string(),
            port: 9090,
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
    fn normalize_base_path_variants() {
        assert_eq!(normalize_base_path(""), "");
        assert_eq!(normalize_base_path("/"), "");
        assert_eq!(normalize_base_path("prometheus"), "/prometheus");
        assert_eq!(normalize_base_path("/prometheus/"), "/prometheus");
    }

    #[test]
    fn parse_target_reads_labels() {
        let raw = serde_json::json!({
            "health": "up",
            "scrapeUrl": "http://127.0.0.1:9100/metrics",
            "lastError": "",
            "lastScrape": "2026-07-23T00:00:00Z",
            "lastScrapeDuration": 0.012,
            "labels": {"job": "node", "instance": "127.0.0.1:9100"}
        });
        let target = parse_target(raw);
        assert_eq!(target.job, "node");
        assert_eq!(target.instance, "127.0.0.1:9100");
        assert_eq!(target.health, "up");
        assert_eq!(target.scrape_url, "http://127.0.0.1:9100/metrics");
    }

    #[test]
    fn build_connection_includes_base_path() {
        let conn = build_connection(&config(), "10.0.0.1", 9090, Duration::from_secs(3)).unwrap();
        assert_eq!(conn.base_url, "http://10.0.0.1:9090/prometheus");
    }
}
