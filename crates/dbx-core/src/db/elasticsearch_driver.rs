use reqwest::Client as HttpClient;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::time::Duration;

use super::with_connection_timeout;
use crate::db::mongo_driver::MongoDocumentResult;

pub struct EsClient {
    http: HttpClient,
    base_url: String,
    fallback_base_urls: Vec<String>,
    auth: Option<(String, String)>,
}

impl EsClient {
    pub fn new(
        url: &str,
        username: Option<&str>,
        password: Option<&str>,
        accept_invalid_certs: bool,
        timeout: Duration,
    ) -> Self {
        let base_url = url.trim_end_matches('/').to_string();
        let auth = match (username, password) {
            (Some(u), Some(p)) if !u.is_empty() => Some((u.to_string(), p.to_string())),
            _ => None,
        };
        let mut builder =
            HttpClient::builder().connect_timeout(timeout).danger_accept_invalid_certs(accept_invalid_certs);
        if elasticsearch_should_bypass_system_proxy(&base_url) {
            builder = builder.no_proxy();
        }
        let http = builder.build().unwrap_or_else(|_| HttpClient::new());
        let fallback_base_urls = elasticsearch_base_url_fallbacks(&base_url);
        Self { http, base_url, fallback_base_urls, auth }
    }

    pub fn from_config(
        url: &str,
        username: Option<&str>,
        password: Option<&str>,
        tls_enabled: bool,
        url_params: Option<&str>,
        timeout: Duration,
    ) -> Self {
        Self::new(url, username, password, elasticsearch_accept_invalid_certs(tls_enabled, url_params), timeout)
    }

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.get(format!("{}{}", self.base_url, path));
        self.with_auth(req)
    }

    fn post(&self, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.post(format!("{}{}", self.base_url, path));
        self.with_auth(req)
    }

    fn put(&self, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.put(format!("{}{}", self.base_url, path));
        self.with_auth(req)
    }

    fn delete(&self, path: &str) -> reqwest::RequestBuilder {
        let req = self.http.delete(format!("{}{}", self.base_url, path));
        self.with_auth(req)
    }

    fn with_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some((ref user, ref pass)) = self.auth {
            req.basic_auth(user, Some(pass))
        } else {
            req
        }
    }
}

impl Clone for EsClient {
    fn clone(&self) -> Self {
        Self {
            http: self.http.clone(),
            base_url: self.base_url.clone(),
            fallback_base_urls: self.fallback_base_urls.clone(),
            auth: self.auth.clone(),
        }
    }
}

pub async fn test_connection(client: &mut EsClient, timeout: Duration) -> Result<(), String> {
    test_connection_with_version(client, timeout).await.map(|_| ())
}

/// Probe Elasticsearch.
/// - `Err` = connection/auth/HTTP failure
/// - `Ok(Some(version))` = reachable and root JSON had `version.number`
/// - `Ok(None)` = reachable but version field was missing
pub async fn test_connection_with_version(client: &mut EsClient, timeout: Duration) -> Result<Option<String>, String> {
    let mut errors = Vec::new();
    let urls = std::iter::once(client.base_url.clone()).chain(client.fallback_base_urls.clone());

    for base_url in urls {
        client.base_url = base_url.clone();
        let resp = with_connection_timeout("Elasticsearch", timeout, async {
            client.get("/").send().await.map_err(|e| {
                format!(
                    "Elasticsearch connection failed for {}: {}",
                    redact_elasticsearch_url(&base_url),
                    format_reqwest_error(&e)
                )
            })
        })
        .await;

        let resp = match resp {
            Ok(resp) => resp,
            Err(err) => {
                errors.push(err);
                continue;
            }
        };

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Elasticsearch error ({status}): {body}"));
        }

        let body = resp.text().await.unwrap_or_default();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
            if let Some(version) = json
                .pointer("/version/number")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                return Ok(Some(version.to_string()));
            }
        }
        return Ok(None);
    }

    if errors.is_empty() {
        Err("Elasticsearch connection failed: no URL candidates".to_string())
    } else {
        Err(errors.join("; "))
    }
}

pub fn elasticsearch_accept_invalid_certs(tls_enabled: bool, url_params: Option<&str>) -> bool {
    tls_enabled
        || elasticsearch_url_params_flag(url_params, "sslmode", &["disable", "allow"])
        || elasticsearch_url_params_flag(url_params, "tlsverify", &["false", "0", "no", "off"])
        || elasticsearch_url_params_flag(url_params, "verify", &["false", "0", "no", "off"])
        || elasticsearch_url_params_flag(url_params, "insecure", &["true", "1", "yes", "on"])
        || elasticsearch_url_params_flag(url_params, "accept_invalid_certs", &["true", "1", "yes", "on"])
}

fn elasticsearch_url_params_flag(params: Option<&str>, key: &str, expected_values: &[&str]) -> bool {
    params.unwrap_or("").trim().trim_start_matches('?').split('&').filter_map(|pair| pair.split_once('=')).any(
        |(k, v)| {
            k.trim().eq_ignore_ascii_case(key)
                && expected_values.iter().any(|expected| v.trim().eq_ignore_ascii_case(expected))
        },
    )
}

fn elasticsearch_base_url_fallbacks(base_url: &str) -> Vec<String> {
    let Ok(parsed) = reqwest::Url::parse(base_url) else {
        return Vec::new();
    };
    let Some(host) = parsed.host_str() else {
        return Vec::new();
    };
    if !host.eq_ignore_ascii_case("localhost") {
        return Vec::new();
    }

    let mut fallback = parsed;
    if fallback.set_host(Some("127.0.0.1")).is_ok() {
        vec![fallback.as_str().trim_end_matches('/').to_string()]
    } else {
        Vec::new()
    }
}

fn elasticsearch_should_bypass_system_proxy(base_url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(base_url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host = host.trim_matches(['[', ']']);
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn redact_elasticsearch_url(url: &str) -> String {
    let Ok(mut parsed) = reqwest::Url::parse(url) else {
        return url.to_string();
    };
    if !parsed.username().is_empty() {
        let _ = parsed.set_username("user");
    }
    if parsed.password().is_some() {
        let _ = parsed.set_password(Some("password"));
    }
    parsed.as_str().trim_end_matches('/').to_string()
}

fn format_reqwest_error(err: &reqwest::Error) -> String {
    let mut parts = vec![err.to_string()];
    let mut source = err.source();
    while let Some(err) = source {
        let text = err.to_string();
        if !text.is_empty() && !parts.iter().any(|part| part == &text) {
            parts.push(text);
        }
        source = err.source();
    }
    parts.join(": ")
}

#[derive(Deserialize)]
struct CatIndex {
    index: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchIndexHealth {
    pub index: String,
    pub health: String,
    pub status: String,
    pub docs_count: Option<i64>,
    pub store_size: Option<String>,
    pub pri: Option<i32>,
    pub rep: Option<i32>,
    pub unassigned_shards: Option<i32>,
}

#[derive(Deserialize)]
struct CatIndexHealthRow {
    index: String,
    health: Option<String>,
    status: Option<String>,
    #[serde(rename = "docs.count")]
    docs_count: Option<String>,
    #[serde(rename = "store.size")]
    store_size: Option<String>,
    pri: Option<String>,
    rep: Option<String>,
    #[serde(rename = "unassigned.shards")]
    unassigned_shards: Option<String>,
}

pub async fn list_indices(client: &EsClient) -> Result<Vec<String>, String> {
    let resp = client
        .get("/_cat/indices?format=json&h=index")
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let indices: Vec<CatIndex> = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let mut names: Vec<String> = indices.into_iter().filter(|i| !i.index.starts_with('.')).map(|i| i.index).collect();
    names.sort();
    Ok(names)
}

pub async fn list_index_health(client: &EsClient) -> Result<Vec<ElasticsearchIndexHealth>, String> {
    let resp = client
        .get("/_cat/indices?format=json&h=index,health,status,docs.count,store.size,pri,rep,unassigned.shards&bytes=b")
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let rows: Vec<CatIndexHealthRow> = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let mut items = rows
        .into_iter()
        .filter(|row| !row.index.starts_with('.'))
        .map(|row| ElasticsearchIndexHealth {
            index: row.index,
            health: row.health.unwrap_or_default(),
            status: row.status.unwrap_or_default(),
            docs_count: parse_optional_i64(row.docs_count.as_deref()),
            store_size: row.store_size.filter(|value| !value.trim().is_empty()),
            pri: parse_optional_i32(row.pri.as_deref()),
            rep: parse_optional_i32(row.rep.as_deref()),
            unassigned_shards: parse_optional_i32(row.unassigned_shards.as_deref()),
        })
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        health_rank(&left.health)
            .cmp(&health_rank(&right.health))
            .then_with(|| right.docs_count.unwrap_or(-1).cmp(&left.docs_count.unwrap_or(-1)))
            .then_with(|| left.index.cmp(&right.index))
    });
    Ok(items)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElasticsearchClusterHealth {
    pub cluster_name: String,
    pub status: String,
    pub number_of_nodes: i32,
    pub number_of_data_nodes: i32,
    pub active_primary_shards: i32,
    pub active_shards: i32,
    pub relocating_shards: i32,
    pub initializing_shards: i32,
    pub unassigned_shards: i32,
    pub delayed_unassigned_shards: i32,
    pub active_shards_percent_as_number: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchShardInfo {
    pub index: String,
    pub shard: String,
    pub prirep: String,
    pub state: String,
    pub docs: Option<i64>,
    pub store: Option<String>,
    pub ip: Option<String>,
    pub node: Option<String>,
    pub unassigned_reason: Option<String>,
}

#[derive(Deserialize)]
struct ClusterHealthResponse {
    cluster_name: Option<String>,
    status: Option<String>,
    number_of_nodes: Option<i32>,
    number_of_data_nodes: Option<i32>,
    active_primary_shards: Option<i32>,
    active_shards: Option<i32>,
    relocating_shards: Option<i32>,
    initializing_shards: Option<i32>,
    unassigned_shards: Option<i32>,
    delayed_unassigned_shards: Option<i32>,
    active_shards_percent_as_number: Option<f64>,
}

#[derive(Deserialize)]
struct CatShardRow {
    index: Option<String>,
    shard: Option<String>,
    prirep: Option<String>,
    state: Option<String>,
    docs: Option<String>,
    store: Option<String>,
    ip: Option<String>,
    node: Option<String>,
    #[serde(rename = "unassigned.reason")]
    unassigned_reason: Option<String>,
}

pub async fn cluster_health(client: &EsClient) -> Result<ElasticsearchClusterHealth, String> {
    let resp = client.get("/_cluster/health").send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let row: ClusterHealthResponse = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let cluster_name = row
        .cluster_name
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| "Elasticsearch cluster health response missing cluster_name".to_string())?;
    let status = row
        .status
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| "Elasticsearch cluster health response missing status".to_string())?;
    Ok(ElasticsearchClusterHealth {
        cluster_name,
        status,
        number_of_nodes: row
            .number_of_nodes
            .ok_or_else(|| "Elasticsearch cluster health response missing number_of_nodes".to_string())?,
        number_of_data_nodes: row
            .number_of_data_nodes
            .ok_or_else(|| "Elasticsearch cluster health response missing number_of_data_nodes".to_string())?,
        active_primary_shards: row
            .active_primary_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing active_primary_shards".to_string())?,
        active_shards: row
            .active_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing active_shards".to_string())?,
        relocating_shards: row
            .relocating_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing relocating_shards".to_string())?,
        initializing_shards: row
            .initializing_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing initializing_shards".to_string())?,
        unassigned_shards: row
            .unassigned_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing unassigned_shards".to_string())?,
        delayed_unassigned_shards: row
            .delayed_unassigned_shards
            .ok_or_else(|| "Elasticsearch cluster health response missing delayed_unassigned_shards".to_string())?,
        active_shards_percent_as_number: row.active_shards_percent_as_number,
    })
}

pub async fn list_shards(client: &EsClient) -> Result<Vec<ElasticsearchShardInfo>, String> {
    let resp = client
        .get("/_cat/shards?format=json&h=index,shard,prirep,state,docs,store,ip,node,unassigned.reason&bytes=b")
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let rows: Vec<CatShardRow> = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let mut items = rows
        .into_iter()
        .filter_map(|row| {
            let index = row.index.filter(|v| !v.trim().is_empty())?;
            if index.starts_with('.') {
                return None;
            }
            Some(ElasticsearchShardInfo {
                index,
                shard: row.shard.unwrap_or_default(),
                prirep: row.prirep.unwrap_or_default(),
                state: row.state.unwrap_or_default(),
                docs: parse_optional_i64(row.docs.as_deref()),
                store: row.store.filter(|value| !value.trim().is_empty()),
                ip: row.ip.filter(|value| !value.trim().is_empty()),
                node: row.node.filter(|value| !value.trim().is_empty()),
                unassigned_reason: row.unassigned_reason.filter(|value| !value.trim().is_empty()),
            })
        })
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        shard_state_rank(&left.state)
            .cmp(&shard_state_rank(&right.state))
            .then_with(|| left.index.cmp(&right.index))
            .then_with(|| left.shard.cmp(&right.shard))
            .then_with(|| left.prirep.cmp(&right.prirep))
    });
    Ok(items)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchNodeAllocation {
    pub shards: Option<i32>,
    pub disk_indices: Option<String>,
    pub disk_used: Option<String>,
    pub disk_avail: Option<String>,
    pub disk_total: Option<String>,
    pub disk_percent: Option<String>,
    pub host: Option<String>,
    pub ip: Option<String>,
    pub node: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchAllocationSetting {
    pub key: String,
    pub value: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchAllocationOverview {
    pub nodes: Vec<ElasticsearchNodeAllocation>,
    pub settings: Vec<ElasticsearchAllocationSetting>,
}

#[derive(Deserialize)]
struct CatAllocationRow {
    shards: Option<String>,
    #[serde(rename = "disk.indices")]
    disk_indices: Option<String>,
    #[serde(rename = "disk.used")]
    disk_used: Option<String>,
    #[serde(rename = "disk.avail")]
    disk_avail: Option<String>,
    #[serde(rename = "disk.total")]
    disk_total: Option<String>,
    #[serde(rename = "disk.percent")]
    disk_percent: Option<String>,
    host: Option<String>,
    ip: Option<String>,
    node: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchIlmPolicy {
    pub name: String,
    pub version: Option<i64>,
    pub modified_date: Option<String>,
    pub phases: Vec<String>,
    pub policy_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchIndexTemplateInfo {
    pub name: String,
    pub index_patterns: Vec<String>,
    pub priority: Option<i64>,
    pub composed_of: Vec<String>,
    pub data_stream: bool,
    pub legacy: bool,
    pub template_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ElasticsearchIndexMapping {
    pub index: String,
    pub mapping_json: String,
}

const ALLOCATION_SETTING_KEYS: &[&str] = &[
    "cluster.routing.allocation.disk.threshold_enabled",
    "cluster.routing.allocation.disk.watermark.low",
    "cluster.routing.allocation.disk.watermark.high",
    "cluster.routing.allocation.disk.watermark.flood_stage",
    "cluster.routing.allocation.enable",
    "cluster.routing.rebalance.enable",
];

pub async fn list_allocation_overview(client: &EsClient) -> Result<ElasticsearchAllocationOverview, String> {
    let nodes = list_node_allocations(client).await?;
    let settings = list_allocation_settings(client).await?;
    Ok(ElasticsearchAllocationOverview { nodes, settings })
}

pub async fn list_node_allocations(client: &EsClient) -> Result<Vec<ElasticsearchNodeAllocation>, String> {
    let resp = client
        .get("/_cat/allocation?format=json&h=shards,disk.indices,disk.used,disk.avail,disk.total,disk.percent,host,ip,node&bytes=b")
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let rows: Vec<CatAllocationRow> = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let mut items = rows
        .into_iter()
        .filter_map(|row| {
            let node = row.node.filter(|v| !v.trim().is_empty())?;
            Some(ElasticsearchNodeAllocation {
                shards: parse_optional_i32(row.shards.as_deref()),
                disk_indices: nonempty_opt(row.disk_indices),
                disk_used: nonempty_opt(row.disk_used),
                disk_avail: nonempty_opt(row.disk_avail),
                disk_total: nonempty_opt(row.disk_total),
                disk_percent: nonempty_opt(row.disk_percent),
                host: nonempty_opt(row.host),
                ip: nonempty_opt(row.ip),
                node,
            })
        })
        .collect::<Vec<_>>();
    items.sort_by(|left, right| {
        disk_percent_rank(left.disk_percent.as_deref())
            .cmp(&disk_percent_rank(right.disk_percent.as_deref()))
            .reverse()
            .then_with(|| left.node.cmp(&right.node))
    });
    Ok(items)
}

pub async fn list_allocation_settings(client: &EsClient) -> Result<Vec<ElasticsearchAllocationSetting>, String> {
    let resp = client
        .get("/_cluster/settings?include_defaults=true&flat_settings=true")
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let value: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    Ok(extract_allocation_settings(&value))
}

pub async fn list_ilm_policies(client: &EsClient) -> Result<Vec<ElasticsearchIlmPolicy>, String> {
    let resp = client.get("/_ilm/policy").send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let value: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    parse_ilm_policies(&value)
}

pub async fn list_index_templates(client: &EsClient) -> Result<Vec<ElasticsearchIndexTemplateInfo>, String> {
    let composable = list_composable_index_templates(client).await;
    let legacy = list_legacy_index_templates(client).await;
    let mut items = match (composable, legacy) {
        (Ok(mut left), Ok(right)) => {
            left.extend(right);
            left
        }
        (Ok(left), Err(_)) => left,
        (Err(_), Ok(right)) => right,
        (Err(left_err), Err(right_err)) => {
            return Err(format!("{left_err}; {right_err}"));
        }
    };
    items.sort_by(|left, right| {
        left.legacy
            .cmp(&right.legacy)
            .then_with(|| right.priority.unwrap_or(i64::MIN).cmp(&left.priority.unwrap_or(i64::MIN)))
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(items)
}

pub async fn get_index_mapping(client: &EsClient, index: &str) -> Result<ElasticsearchIndexMapping, String> {
    let index = index.trim();
    if index.is_empty() {
        return Err("Index name is required".to_string());
    }
    if index.contains('/') || index.contains('?') || index.contains('#') {
        return Err("Invalid index name".to_string());
    }
    let encoded = percent_encoding::utf8_percent_encode(index, percent_encoding::NON_ALPHANUMERIC).to_string();
    let resp = client
        .get(&format!("/{encoded}/_mapping"))
        .send()
        .await
        .map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let value: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    let mapping_json =
        serde_json::to_string_pretty(&value).map_err(|e| format!("Elasticsearch mapping serialize error: {e}"))?;
    Ok(ElasticsearchIndexMapping { index: index.to_string(), mapping_json })
}

async fn list_composable_index_templates(client: &EsClient) -> Result<Vec<ElasticsearchIndexTemplateInfo>, String> {
    let resp = client.get("/_index_template").send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let value: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    parse_composable_index_templates(&value)
}

async fn list_legacy_index_templates(client: &EsClient) -> Result<Vec<ElasticsearchIndexTemplateInfo>, String> {
    let resp = client.get("/_template").send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }
    let value: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    parse_legacy_index_templates(&value)
}

fn nonempty_opt(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn disk_percent_rank(value: Option<&str>) -> i32 {
    value
        .and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok())
        .map(|n| (n * 100.0).round() as i32)
        .unwrap_or(-1)
}

fn extract_allocation_settings(value: &serde_json::Value) -> Vec<ElasticsearchAllocationSetting> {
    let layers = [
        ("transient", value.get("transient").and_then(|v| v.as_object())),
        ("persistent", value.get("persistent").and_then(|v| v.as_object())),
        ("defaults", value.get("defaults").and_then(|v| v.as_object())),
    ];
    let mut out = Vec::new();
    for key in ALLOCATION_SETTING_KEYS {
        for (source, map) in layers {
            let Some(map) = map else { continue };
            let Some(raw) = map.get(*key) else { continue };
            let value = match raw {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            out.push(ElasticsearchAllocationSetting { key: (*key).to_string(), value, source: source.to_string() });
            break;
        }
    }
    out
}

fn parse_ilm_policies(value: &serde_json::Value) -> Result<Vec<ElasticsearchIlmPolicy>, String> {
    let obj = value.as_object().ok_or_else(|| "Elasticsearch ILM policy response is not an object".to_string())?;
    let mut items = Vec::with_capacity(obj.len());
    for (name, entry) in obj {
        let version = entry.get("version").and_then(|v| v.as_i64());
        let modified_date = entry
            .get("modified_date")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| entry.get("modified_date_string").and_then(|v| v.as_str()).map(|s| s.to_string()));
        let policy = entry.get("policy").cloned().unwrap_or(serde_json::Value::Null);
        let phases = policy
            .get("phases")
            .and_then(|v| v.as_object())
            .map(|m| {
                let mut names: Vec<String> = m.keys().cloned().collect();
                names.sort();
                names
            })
            .unwrap_or_default();
        let policy_json = serde_json::to_string_pretty(&entry)
            .map_err(|e| format!("Elasticsearch ILM policy serialize error: {e}"))?;
        items.push(ElasticsearchIlmPolicy { name: name.clone(), version, modified_date, phases, policy_json });
    }
    items.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(items)
}

fn parse_composable_index_templates(value: &serde_json::Value) -> Result<Vec<ElasticsearchIndexTemplateInfo>, String> {
    let templates = value
        .get("index_templates")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Elasticsearch index template response missing index_templates".to_string())?;
    let mut items = Vec::with_capacity(templates.len());
    for entry in templates {
        let name = entry
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Elasticsearch index template entry missing name".to_string())?
            .to_string();
        let template = entry.get("index_template").cloned().unwrap_or(serde_json::Value::Null);
        let index_patterns = template
            .get("index_patterns")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|item| item.as_str().map(|s| s.to_string())).collect::<Vec<_>>())
            .unwrap_or_default();
        let priority = template.get("priority").and_then(|v| v.as_i64());
        let composed_of = template
            .get("composed_of")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|item| item.as_str().map(|s| s.to_string())).collect::<Vec<_>>())
            .unwrap_or_default();
        let data_stream = template.get("data_stream").is_some();
        let template_json = serde_json::to_string_pretty(&entry)
            .map_err(|e| format!("Elasticsearch index template serialize error: {e}"))?;
        items.push(ElasticsearchIndexTemplateInfo {
            name,
            index_patterns,
            priority,
            composed_of,
            data_stream,
            legacy: false,
            template_json,
        });
    }
    Ok(items)
}

fn parse_legacy_index_templates(value: &serde_json::Value) -> Result<Vec<ElasticsearchIndexTemplateInfo>, String> {
    let obj = value.as_object().ok_or_else(|| "Elasticsearch legacy template response is not an object".to_string())?;
    let mut items = Vec::with_capacity(obj.len());
    for (name, entry) in obj {
        let index_patterns = entry
            .get("index_patterns")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|item| item.as_str().map(|s| s.to_string())).collect::<Vec<_>>())
            .unwrap_or_default();
        let priority = entry.get("order").and_then(|v| v.as_i64());
        let template_json = serde_json::to_string_pretty(&entry)
            .map_err(|e| format!("Elasticsearch legacy template serialize error: {e}"))?;
        items.push(ElasticsearchIndexTemplateInfo {
            name: name.clone(),
            index_patterns,
            priority,
            composed_of: Vec::new(),
            data_stream: false,
            legacy: true,
            template_json,
        });
    }
    Ok(items)
}
fn shard_state_rank(state: &str) -> u8 {
    match state.to_ascii_uppercase().as_str() {
        "UNASSIGNED" => 0,
        "INITIALIZING" => 1,
        "RELOCATING" => 2,
        "STARTED" => 3,
        _ => 4,
    }
}

fn health_rank(health: &str) -> u8 {
    match health.to_ascii_lowercase().as_str() {
        "red" => 0,
        "yellow" => 1,
        "green" => 2,
        _ => 3,
    }
}

fn parse_optional_i64(value: Option<&str>) -> Option<i64> {
    value?.trim().parse::<i64>().ok()
}

fn parse_optional_i32(value: Option<&str>) -> Option<i32> {
    value?.trim().parse::<i32>().ok()
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: SearchHits,
}

#[derive(Deserialize)]
struct SearchHits {
    total: HitsTotal,
    hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct HitsTotal {
    value: u64,
}

#[derive(Deserialize)]
struct SearchHit {
    #[serde(rename = "_id")]
    id: String,
    #[serde(rename = "_source")]
    source: serde_json::Value,
}

pub async fn find_documents(
    client: &EsClient,
    index: &str,
    skip: u64,
    limit: i64,
) -> Result<MongoDocumentResult, String> {
    let body = serde_json::json!({
        "from": skip,
        "size": limit,
        "sort": ["_doc"],
    });

    let path = format!("/{}/_search", index);
    let resp = client.post(&path).json(&body).send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }

    let result: SearchResponse = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;

    let documents: Vec<serde_json::Value> = result
        .hits
        .hits
        .into_iter()
        .map(|hit| {
            let mut doc = match hit.source {
                serde_json::Value::Object(map) => map,
                _ => serde_json::Map::new(),
            };
            doc.insert("_id".to_string(), serde_json::Value::String(hit.id));
            serde_json::Value::Object(doc)
        })
        .collect();

    Ok(MongoDocumentResult { documents, total: result.hits.total.value })
}

pub async fn insert_document(client: &EsClient, index: &str, doc_json: &str) -> Result<String, String> {
    let doc: serde_json::Value = serde_json::from_str(doc_json).map_err(|e| format!("Invalid JSON: {e}"))?;

    let path = format!("/{}/_doc?refresh=true", index);
    let resp = client.post(&path).json(&doc).send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }

    let result: serde_json::Value = resp.json().await.map_err(|e| format!("Elasticsearch parse error: {e}"))?;
    Ok(result["_id"].as_str().unwrap_or("").to_string())
}

pub async fn update_document(client: &EsClient, index: &str, id: &str, doc_json: &str) -> Result<u64, String> {
    let doc: serde_json::Value = serde_json::from_str(doc_json).map_err(|e| format!("Invalid JSON: {e}"))?;

    let path = format!("/{}/_doc/{}?refresh=true", index, id);
    let resp = client.put(&path).json(&doc).send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }

    Ok(1)
}

pub async fn delete_document(client: &EsClient, index: &str, id: &str) -> Result<u64, String> {
    let path = format!("/{}/_doc/{}?refresh=true", index, id);
    let resp = client.delete(&path).send().await.map_err(|e| format!("Elasticsearch request failed: {e}"))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Elasticsearch error: {body}"));
    }

    Ok(1)
}

pub async fn execute_rest_query(client: &EsClient, input: &str) -> Result<crate::types::QueryResult, String> {
    let start = std::time::Instant::now();
    let input = input.trim();

    let (method, rest) = input.split_once(char::is_whitespace).ok_or("Invalid query: expected METHOD /path")?;
    let method = method.to_uppercase();

    let (path, body) = if let Some(pos) = rest.find('\n') {
        let p = rest[..pos].trim();
        let b = rest[pos + 1..].trim();
        (p, if b.is_empty() { None } else { Some(b) })
    } else {
        (rest.trim(), None)
    };

    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };

    let resp = match method.as_str() {
        "GET" => {
            let req = client.get(&path);
            if let Some(b) = body {
                let json: serde_json::Value = serde_json::from_str(b).map_err(|e| format!("Invalid JSON body: {e}"))?;
                req.json(&json).send().await
            } else {
                req.send().await
            }
        }
        "POST" => {
            let req = client.post(&path);
            if let Some(b) = body {
                let json: serde_json::Value = serde_json::from_str(b).map_err(|e| format!("Invalid JSON body: {e}"))?;
                req.json(&json).send().await
            } else {
                req.send().await
            }
        }
        "PUT" => {
            let req = client.put(&path);
            if let Some(b) = body {
                let json: serde_json::Value = serde_json::from_str(b).map_err(|e| format!("Invalid JSON body: {e}"))?;
                req.json(&json).send().await
            } else {
                req.send().await
            }
        }
        "DELETE" => client.delete(&path).send().await,
        _ => return Err(format!("Unsupported HTTP method: {method}. Use GET, POST, PUT, or DELETE.")),
    }
    .map_err(|e| format!("Elasticsearch request failed: {e}"))?;

    let status = resp.status().as_u16();
    let body: serde_json::Value = resp.json().await.unwrap_or_else(|_| serde_json::Value::Null);

    if let Some(hits) = body.pointer("/hits/hits").and_then(|v| v.as_array()).filter(|h| !h.is_empty()) {
        let mut all_keys = Vec::<String>::new();
        let docs: Vec<serde_json::Map<String, serde_json::Value>> = hits
            .iter()
            .map(|hit| {
                let mut row = serde_json::Map::new();
                row.insert("_id".to_string(), hit.get("_id").cloned().unwrap_or(serde_json::Value::Null));
                if let Some(source) = hit.get("_source").and_then(|s| s.as_object()) {
                    for (k, v) in source {
                        row.insert(k.clone(), v.clone());
                    }
                }
                for k in row.keys() {
                    if !all_keys.contains(k) {
                        all_keys.push(k.clone());
                    }
                }
                row
            })
            .collect();

        let rows: Vec<Vec<serde_json::Value>> = docs
            .iter()
            .map(|doc| {
                all_keys
                    .iter()
                    .map(|k| {
                        doc.get(k)
                            .map(|v| match v {
                                serde_json::Value::String(s) => serde_json::Value::String(s.clone()),
                                other => serde_json::Value::String(other.to_string()),
                            })
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect()
            })
            .collect();

        let total = body.pointer("/hits/total/value").and_then(|v| v.as_u64()).unwrap_or(rows.len() as u64);

        Ok(crate::types::QueryResult {
            columns: all_keys,
            rows,
            affected_rows: total,
            execution_time_ms: start.elapsed().as_millis(),
            truncated: false,
            session_id: None,
            has_more: false,
        })
    } else if let Some(aggs) = body.get("aggregations").or_else(|| body.get("aggs")).and_then(|v| v.as_object()) {
        let (columns, rows) = parse_aggregations(aggs);
        if !columns.is_empty() {
            let row_count = rows.len() as u64;
            Ok(crate::types::QueryResult {
                columns,
                rows,
                affected_rows: row_count,
                execution_time_ms: start.elapsed().as_millis(),
                truncated: false,
                session_id: None,
                has_more: false,
            })
        } else {
            let pretty = serde_json::to_string_pretty(&body).unwrap_or_else(|_| body.to_string());
            Ok(crate::types::QueryResult {
                columns: vec!["status".to_string(), "response".to_string()],
                rows: vec![vec![serde_json::Value::Number(status.into()), serde_json::Value::String(pretty)]],
                affected_rows: 0,
                execution_time_ms: start.elapsed().as_millis(),
                truncated: false,
                session_id: None,
                has_more: false,
            })
        }
    } else {
        let pretty = serde_json::to_string_pretty(&body).unwrap_or_else(|_| body.to_string());
        Ok(crate::types::QueryResult {
            columns: vec!["status".to_string(), "response".to_string()],
            rows: vec![vec![serde_json::Value::Number(status.into()), serde_json::Value::String(pretty)]],
            affected_rows: 0,
            execution_time_ms: start.elapsed().as_millis(),
            truncated: false,
            session_id: None,
            has_more: false,
        })
    }
}

fn parse_aggregations(aggs: &serde_json::Map<String, serde_json::Value>) -> (Vec<String>, Vec<Vec<serde_json::Value>>) {
    for (_name, agg_value) in aggs {
        if let Some(buckets) = agg_value.get("buckets").and_then(|b| b.as_array()) {
            if buckets.is_empty() {
                continue;
            }
            let mut all_keys = Vec::<String>::new();
            let mut bucket_rows = Vec::new();

            for bucket in buckets {
                if let Some(obj) = bucket.as_object() {
                    let mut row = serde_json::Map::new();
                    for (k, v) in obj {
                        if let Some(sub) = v.as_object() {
                            if let Some(val) = sub.get("value") {
                                row.insert(k.clone(), val.clone());
                            } else {
                                row.insert(k.clone(), serde_json::Value::String(v.to_string()));
                            }
                        } else {
                            row.insert(k.clone(), v.clone());
                        }
                    }
                    for key in row.keys() {
                        if !all_keys.contains(key) {
                            all_keys.push(key.clone());
                        }
                    }
                    bucket_rows.push(row);
                }
            }

            let rows = bucket_rows
                .iter()
                .map(|br| {
                    all_keys
                        .iter()
                        .map(|k| {
                            br.get(k)
                                .map(|v| match v {
                                    serde_json::Value::String(s) => serde_json::Value::String(s.clone()),
                                    other => serde_json::Value::String(other.to_string()),
                                })
                                .unwrap_or(serde_json::Value::Null)
                        })
                        .collect()
                })
                .collect();

            return (all_keys, rows);
        }
    }

    let mut columns = Vec::new();
    let mut values = Vec::new();
    for (name, agg_value) in aggs {
        if let Some(obj) = agg_value.as_object() {
            if let Some(val) = obj.get("value") {
                columns.push(name.clone());
                values.push(match val {
                    serde_json::Value::String(s) => serde_json::Value::String(s.clone()),
                    other => serde_json::Value::String(other.to_string()),
                });
            }
        }
    }
    if !columns.is_empty() {
        return (columns, vec![values]);
    }

    (Vec::new(), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::{
        elasticsearch_accept_invalid_certs, elasticsearch_base_url_fallbacks, elasticsearch_should_bypass_system_proxy,
        extract_allocation_settings, health_rank, parse_composable_index_templates, parse_ilm_policies,
        parse_optional_i32, parse_optional_i64, redact_elasticsearch_url, EsClient,
    };
    use std::time::Duration;

    #[test]
    fn url_params_can_disable_elasticsearch_tls_verification() {
        assert!(elasticsearch_accept_invalid_certs(false, Some("sslmode=disable")));
        assert!(elasticsearch_accept_invalid_certs(false, Some("?tlsVerify=false")));
        assert!(elasticsearch_accept_invalid_certs(false, Some("verify=0")));
        assert!(elasticsearch_accept_invalid_certs(false, Some("insecure=true")));
        assert!(elasticsearch_accept_invalid_certs(false, Some("accept_invalid_certs=on")));
        assert!(!elasticsearch_accept_invalid_certs(false, Some("sslmode=require&verify=true")));
    }

    #[test]
    fn tls_checkbox_keeps_legacy_insecure_elasticsearch_behavior() {
        assert!(elasticsearch_accept_invalid_certs(true, None));
    }

    #[test]
    fn localhost_elasticsearch_url_falls_back_to_ipv4_loopback() {
        assert_eq!(
            elasticsearch_base_url_fallbacks("https://localhost:9200"),
            vec!["https://127.0.0.1:9200".to_string()]
        );
        assert_eq!(elasticsearch_base_url_fallbacks("https://search.example.com:9200"), Vec::<String>::new());
    }

    #[test]
    fn elasticsearch_client_from_config_uses_url_params_for_tls_verification() {
        let client = EsClient::from_config(
            "https://localhost:9200/",
            Some("elastic"),
            Some("secret"),
            false,
            Some("sslmode=disable"),
            Duration::from_secs(1),
        );

        assert_eq!(client.base_url, "https://localhost:9200");
        assert_eq!(client.fallback_base_urls, vec!["https://127.0.0.1:9200"]);
    }

    #[test]
    fn redacts_elasticsearch_url_credentials_in_errors() {
        assert_eq!(
            redact_elasticsearch_url("https://elastic:secret@localhost:9200"),
            "https://user:password@localhost:9200"
        );
    }

    #[test]
    fn elasticsearch_only_bypasses_system_proxy_for_loopback_hosts() {
        assert!(elasticsearch_should_bypass_system_proxy("https://localhost:9200"));
        assert!(elasticsearch_should_bypass_system_proxy("https://127.0.0.1:9200"));
        assert!(elasticsearch_should_bypass_system_proxy("https://[::1]:9200"));
        assert!(!elasticsearch_should_bypass_system_proxy("https://search.example.com:9200"));
    }

    #[test]
    fn health_rank_orders_red_before_green() {
        assert!(health_rank("red") < health_rank("yellow"));
        assert!(health_rank("yellow") < health_rank("green"));
        assert_eq!(parse_optional_i64(Some("12")), Some(12));
        assert_eq!(parse_optional_i32(Some("3")), Some(3));
        assert_eq!(parse_optional_i64(Some("")), None);
    }

    #[test]
    fn extracts_disk_watermark_settings_with_source_priority() {
        let value = serde_json::json!({
            "persistent": {
                "cluster.routing.allocation.disk.watermark.low": "85%"
            },
            "transient": {
                "cluster.routing.allocation.disk.watermark.high": "90%"
            },
            "defaults": {
                "cluster.routing.allocation.disk.watermark.low": "85%",
                "cluster.routing.allocation.disk.watermark.high": "90%",
                "cluster.routing.allocation.disk.watermark.flood_stage": "95%",
                "cluster.routing.allocation.disk.threshold_enabled": "true",
                "cluster.routing.allocation.enable": "all",
                "cluster.routing.rebalance.enable": "all"
            }
        });
        let settings = extract_allocation_settings(&value);
        assert_eq!(settings.len(), 6);
        let high = settings.iter().find(|s| s.key.ends_with("watermark.high")).unwrap();
        assert_eq!(high.value, "90%");
        assert_eq!(high.source, "transient");
        let low = settings.iter().find(|s| s.key.ends_with("watermark.low")).unwrap();
        assert_eq!(low.source, "persistent");
        let flood = settings.iter().find(|s| s.key.ends_with("flood_stage")).unwrap();
        assert_eq!(flood.source, "defaults");
    }

    #[test]
    fn parses_ilm_policy_phases() {
        let value = serde_json::json!({
            "logs": {
                "version": 3,
                "modified_date": "2026-01-01T00:00:00.000Z",
                "policy": {
                    "phases": {
                        "hot": { "actions": {} },
                        "delete": { "min_age": "30d", "actions": { "delete": {} } }
                    }
                }
            }
        });
        let policies = parse_ilm_policies(&value).unwrap();
        assert_eq!(policies.len(), 1);
        assert_eq!(policies[0].name, "logs");
        assert_eq!(policies[0].version, Some(3));
        assert_eq!(policies[0].phases, vec!["delete".to_string(), "hot".to_string()]);
        assert!(policies[0].policy_json.contains("\"hot\""));
    }

    #[test]
    fn parses_composable_index_templates() {
        let value = serde_json::json!({
            "index_templates": [
                {
                    "name": "metrics",
                    "index_template": {
                        "index_patterns": ["metrics-*"],
                        "priority": 200,
                        "composed_of": ["metrics-mappings"],
                        "data_stream": {},
                        "template": { "mappings": { "properties": { "ts": { "type": "date" } } } }
                    }
                }
            ]
        });
        let templates = parse_composable_index_templates(&value).unwrap();
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].name, "metrics");
        assert_eq!(templates[0].index_patterns, vec!["metrics-*".to_string()]);
        assert_eq!(templates[0].priority, Some(200));
        assert!(templates[0].data_stream);
        assert!(!templates[0].legacy);
    }
}
