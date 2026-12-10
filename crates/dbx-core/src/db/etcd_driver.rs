use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use etcd_client::{
    Client, ConnectOptions, DeleteOptions, Event, EventType, GetOptions, PutOptions, WatchOptions, WatchStream, Watcher,
};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct EtcdConnection {
    pub config: ConnectionConfig,
    pub endpoints: Vec<String>,
    pub client: Arc<Mutex<Client>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdKeyEntry {
    pub key: String,
    pub is_prefix: bool,
    pub child_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdListResult {
    pub prefix: String,
    pub entries: Vec<EtcdKeyEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdKv {
    pub key: String,
    pub value: String,
    pub value_encoding: String,
    pub create_revision: i64,
    pub mod_revision: i64,
    pub version: i64,
    pub lease: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdPutRequest {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub value_encoding: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdDeleteRequest {
    pub key: String,
    #[serde(default)]
    pub prefix: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdDeleteResult {
    pub deleted: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum EtcdWatchMode {
    #[default]
    Key,
    Prefix,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdWatchRequest {
    pub watch_id: String,
    pub key: String,
    #[serde(default)]
    pub mode: EtcdWatchMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdWatchInfo {
    pub watch_id: String,
    pub connection_id: String,
    pub key: String,
    pub mode: EtcdWatchMode,
    pub started_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EtcdWatchEvent {
    pub watch_id: String,
    pub connection_id: String,
    pub watched_key: String,
    pub mode: EtcdWatchMode,
    pub status: String,
    pub event_type: Option<String>,
    pub event_key: Option<String>,
    pub value: Option<String>,
    pub value_encoding: Option<String>,
    pub prev_value: Option<String>,
    pub prev_value_encoding: Option<String>,
    pub mod_revision: Option<i64>,
    pub version: Option<i64>,
    pub header_revision: Option<i64>,
    pub error: Option<String>,
    pub at_ms: i64,
}

impl EtcdWatchEvent {
    pub fn started(info: &EtcdWatchInfo) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            watched_key: info.key.clone(),
            mode: info.mode,
            status: "started".to_string(),
            event_type: None,
            event_key: None,
            value: None,
            value_encoding: None,
            prev_value: None,
            prev_value_encoding: None,
            mod_revision: None,
            version: None,
            header_revision: None,
            error: None,
            at_ms: info.started_at_ms,
        }
    }

    pub fn stopped(info: &EtcdWatchInfo) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            watched_key: info.key.clone(),
            mode: info.mode,
            status: "stopped".to_string(),
            event_type: None,
            event_key: None,
            value: None,
            value_encoding: None,
            prev_value: None,
            prev_value_encoding: None,
            mod_revision: None,
            version: None,
            header_revision: None,
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn error(watch_id: &str, connection_id: &str, watched_key: &str, mode: EtcdWatchMode, error: String) -> Self {
        Self {
            watch_id: watch_id.to_string(),
            connection_id: connection_id.to_string(),
            watched_key: watched_key.to_string(),
            mode,
            status: "error".to_string(),
            event_type: None,
            event_key: None,
            value: None,
            value_encoding: None,
            prev_value: None,
            prev_value_encoding: None,
            mod_revision: None,
            version: None,
            header_revision: None,
            error: Some(error),
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn changed(info: &EtcdWatchInfo, event: &Event, header_revision: Option<i64>) -> Self {
        let event_type = match event.event_type() {
            EventType::Put => "PUT",
            EventType::Delete => "DELETE",
        };
        let (event_key, value, value_encoding, mod_revision, version) = match event.kv() {
            Some(kv) => {
                let key = String::from_utf8(kv.key().to_vec()).unwrap_or_else(|_| BASE64.encode(kv.key()));
                let (val, enc) = value_for_view(kv.value());
                (
                    Some(key),
                    if event_type == "DELETE" && kv.value().is_empty() { None } else { Some(val) },
                    if event_type == "DELETE" && kv.value().is_empty() { None } else { Some(enc) },
                    Some(kv.mod_revision()),
                    Some(kv.version()),
                )
            }
            None => (None, None, None, None, None),
        };
        let (prev_value, prev_value_encoding) = match event.prev_kv() {
            Some(prev) => {
                let (val, enc) = value_for_view(prev.value());
                (Some(val), Some(enc))
            }
            None => (None, None),
        };
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            watched_key: info.key.clone(),
            mode: info.mode,
            status: "event".to_string(),
            event_type: Some(event_type.to_string()),
            event_key,
            value,
            value_encoding,
            prev_value,
            prev_value_encoding,
            mod_revision,
            version,
            header_revision,
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    connect_timeout: Duration,
) -> Result<EtcdConnection, String> {
    let endpoints = build_endpoints(config, host, port);
    let options = build_connect_options(config, connect_timeout)?;
    let client = tokio::time::timeout(
        connect_timeout.max(Duration::from_secs(1)),
        Client::connect(endpoints.clone(), Some(options)),
    )
    .await
    .map_err(|_| format!("etcd connection timed out after {}s", connect_timeout.as_secs()))?
    .map_err(|error| format!("etcd connect failed: {error}"))?;

    let connection = EtcdConnection { config: config.clone(), endpoints, client: Arc::new(Mutex::new(client)) };
    // Fail-fast probe: list root keys (prefix empty treated as "/")
    let _ = list_keys(&connection, "/").await?;
    Ok(connection)
}

pub async fn list_keys(connection: &EtcdConnection, prefix: &str) -> Result<EtcdListResult, String> {
    let prefix = normalize_prefix(prefix);
    let mut client = connection.client.lock().await;
    let (get_key, options) = if prefix == "/" {
        ("".to_string(), GetOptions::new().with_all_keys().with_keys_only().with_limit(5000))
    } else {
        (prefix.clone(), GetOptions::new().with_prefix().with_keys_only().with_limit(5000))
    };
    let resp = client
        .get(get_key, Some(options))
        .await
        .map_err(|error| format!("etcd list keys failed for '{prefix}': {error}"))?;

    let keys: Vec<String> = resp.kvs().iter().filter_map(|kv| String::from_utf8(kv.key().to_vec()).ok()).collect();
    if keys.len() >= 5000 {
        return Err(format!("etcd list keys under '{prefix}' exceeded limit of 5000 keys"));
    }

    let entries = direct_children(&prefix, &keys);
    Ok(EtcdListResult { prefix, entries })
}

pub async fn get_key(connection: &EtcdConnection, key: &str) -> Result<EtcdKv, String> {
    let key = normalize_key(key)?;
    let mut client = connection.client.lock().await;
    let resp = client.get(key.as_str(), None).await.map_err(|error| format!("etcd get failed for '{key}': {error}"))?;
    let kv = resp.kvs().first().ok_or_else(|| format!("etcd key not found: {key}"))?;
    let (value, value_encoding) = value_for_view(kv.value());
    Ok(EtcdKv {
        key: String::from_utf8(kv.key().to_vec()).unwrap_or_else(|_| key.clone()),
        value,
        value_encoding,
        create_revision: kv.create_revision(),
        mod_revision: kv.mod_revision(),
        version: kv.version(),
        lease: kv.lease(),
    })
}

pub async fn put_key(connection: &EtcdConnection, request: EtcdPutRequest) -> Result<(), String> {
    let key = normalize_key(&request.key)?;
    let bytes = decode_value(&request.value, &request.value_encoding)?;
    let mut client = connection.client.lock().await;
    client
        .put(key.as_str(), bytes, Some(PutOptions::new()))
        .await
        .map_err(|error| format!("etcd put failed for '{key}': {error}"))?;
    Ok(())
}

pub async fn delete_key(connection: &EtcdConnection, request: EtcdDeleteRequest) -> Result<EtcdDeleteResult, String> {
    let key = normalize_key(&request.key)?;
    let options = if request.prefix { Some(DeleteOptions::new().with_prefix()) } else { None };
    let mut client = connection.client.lock().await;
    let resp = client
        .delete(key.as_str(), options)
        .await
        .map_err(|error| format!("etcd delete failed for '{key}': {error}"))?;
    Ok(EtcdDeleteResult { deleted: resp.deleted() })
}

pub async fn start_watch(
    connection: &EtcdConnection,
    key: &str,
    mode: EtcdWatchMode,
) -> Result<(String, Watcher, WatchStream), String> {
    let target = normalize_watch_target(key, mode)?;
    let (watch_key, options) = build_watch_args(&target, mode);
    let mut client = connection.client.lock().await.clone();
    let (watcher, stream) = client
        .watch(watch_key, Some(options))
        .await
        .map_err(|error| format!("etcd watch failed for '{target}': {error}"))?;
    Ok((target, watcher, stream))
}

pub fn format_watch_cancel_error(reason: &str, compact_revision: i64) -> String {
    let reason = reason.trim();
    if compact_revision > 0 && !reason.is_empty() {
        format!("etcd watch canceled ({reason}, compact_revision={compact_revision})")
    } else if compact_revision > 0 {
        format!("etcd watch canceled: required revision compacted (compact_revision={compact_revision})")
    } else if !reason.is_empty() {
        format!("etcd watch canceled: {reason}")
    } else {
        "etcd watch canceled by server".to_string()
    }
}

fn normalize_watch_target(key: &str, mode: EtcdWatchMode) -> Result<String, String> {
    match mode {
        EtcdWatchMode::Key => normalize_key(key),
        EtcdWatchMode::Prefix => {
            if key.contains('\0') {
                return Err("etcd prefix must not contain NUL".to_string());
            }
            Ok(normalize_prefix(key))
        }
    }
}

fn build_watch_args(target: &str, mode: EtcdWatchMode) -> (String, WatchOptions) {
    match mode {
        EtcdWatchMode::Key => (target.to_string(), WatchOptions::new().with_prev_key()),
        EtcdWatchMode::Prefix => {
            if target == "/" {
                (String::new(), WatchOptions::new().with_all_keys().with_prev_key())
            } else {
                (target.to_string(), WatchOptions::new().with_prefix().with_prev_key())
            }
        }
    }
}

fn build_endpoints(config: &ConnectionConfig, host: &str, port: u16) -> Vec<String> {
    if let Some(extra) = url_param(config, &["endpoints", "cluster_endpoints"]) {
        let list: Vec<String> = extra
            .split([',', ';'])
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| normalize_endpoint(s, config.ssl))
            .collect();
        if !list.is_empty() {
            return list;
        }
    }
    let scheme = if config.ssl { "https" } else { "http" };
    vec![format!("{scheme}://{host}:{port}")]
}

fn normalize_endpoint(raw: &str, ssl: bool) -> String {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return raw.to_string();
    }
    let scheme = if ssl { "https" } else { "http" };
    format!("{scheme}://{raw}")
}

fn build_connect_options(config: &ConnectionConfig, connect_timeout: Duration) -> Result<ConnectOptions, String> {
    let mut options = ConnectOptions::new()
        .with_timeout(connect_timeout.max(Duration::from_secs(1)))
        .with_connect_timeout(connect_timeout.max(Duration::from_secs(1)));
    if !config.username.trim().is_empty() {
        options = options.with_user(config.username.clone(), config.password.clone());
    }
    // TLS: endpoint scheme https:// enables TLS when tls feature is on.
    // Insecure certs require explicit url param.
    let _accept_invalid = url_param(config, &["accept_invalid_certs", "insecure", "tls_insecure"])
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false);
    if config.ssl && _accept_invalid {
        // etcd-client 0.14 tls options for custom roots are limited; refuse silent bypass.
        return Err("etcd insecure TLS (accept_invalid_certs) is not supported yet; use trusted certs or plain HTTP"
            .to_string());
    }
    Ok(options)
}

fn normalize_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim();
    if trimmed.is_empty() {
        return "/".to_string();
    }
    if trimmed.starts_with('/') {
        trimmed.to_string()
    } else {
        format!("/{trimmed}")
    }
}

fn normalize_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("etcd key is required".to_string());
    }
    if key.contains('\0') {
        return Err("etcd key must not contain NUL".to_string());
    }
    Ok(if key.starts_with('/') { key.to_string() } else { format!("/{key}") })
}

fn direct_children(prefix: &str, keys: &[String]) -> Vec<EtcdKeyEntry> {
    let prefix_norm = if prefix.ends_with('/') {
        prefix.to_string()
    } else if prefix == "/" {
        "/".to_string()
    } else {
        format!("{prefix}/")
    };

    use std::collections::BTreeMap;
    let mut map: BTreeMap<String, EtcdKeyEntry> = BTreeMap::new();

    // exact key match for non-root
    if prefix != "/" {
        let exact = prefix.trim_end_matches('/').to_string();
        if keys.iter().any(|k| k == &exact) {
            map.insert(exact.clone(), EtcdKeyEntry { key: exact, is_prefix: false, child_count: None });
        }
    }

    for key in keys {
        if prefix == "/" {
            if !key.starts_with('/') {
                continue;
            }
            let rest = &key[1..];
            if rest.is_empty() {
                continue;
            }
            let name = rest.split('/').next().unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let child_key = format!("/{name}");
            let is_prefix = rest.contains('/');
            let entry = map.entry(child_key.clone()).or_insert(EtcdKeyEntry {
                key: child_key,
                is_prefix,
                child_count: Some(0),
            });
            if is_prefix {
                entry.is_prefix = true;
                entry.child_count = Some(entry.child_count.unwrap_or(0) + 1);
            }
            continue;
        }

        if !key.starts_with(&prefix_norm) {
            continue;
        }
        let rest = &key[prefix_norm.len()..];
        if rest.is_empty() {
            continue;
        }
        let name = rest.split('/').next().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let child_key = format!("{prefix_norm}{name}");
        let is_prefix = rest.contains('/');
        let entry =
            map.entry(child_key.clone()).or_insert(EtcdKeyEntry { key: child_key, is_prefix, child_count: Some(0) });
        if is_prefix {
            entry.is_prefix = true;
            entry.child_count = Some(entry.child_count.unwrap_or(0) + 1);
        }
    }

    map.into_values().collect()
}

fn value_for_view(bytes: &[u8]) -> (String, String) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), "utf8".to_string()),
        Err(_) => (BASE64.encode(bytes), "base64".to_string()),
    }
}

fn decode_value(value: &str, encoding: &str) -> Result<Vec<u8>, String> {
    let encoding = if encoding.trim().is_empty() { "utf8" } else { encoding.trim() };
    match encoding.to_ascii_lowercase().as_str() {
        "utf8" | "text" => Ok(value.as_bytes().to_vec()),
        "base64" => BASE64.decode(value.as_bytes()).map_err(|error| format!("Invalid base64 value: {error}")),
        other => Err(format!("Unsupported etcd value encoding: {other}")),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_direct_children_from_flat_keys() {
        let keys = vec!["/a".to_string(), "/a/b".to_string(), "/a/c".to_string(), "/x/y".to_string()];
        let root = direct_children("/", &keys);
        assert!(root.iter().any(|e| e.key == "/a" && e.is_prefix));
        assert!(root.iter().any(|e| e.key == "/x" && e.is_prefix));

        let under_a = direct_children("/a", &keys);
        assert!(under_a.iter().any(|e| e.key == "/a" && !e.is_prefix));
        assert!(under_a.iter().any(|e| e.key == "/a/b"));
        assert!(under_a.iter().any(|e| e.key == "/a/c"));
    }

    #[test]
    fn normalizes_keys() {
        assert_eq!(normalize_key("foo").unwrap(), "/foo");
        assert_eq!(normalize_key("/foo").unwrap(), "/foo");
        assert!(normalize_key("").is_err());
    }

    #[test]
    fn normalizes_watch_targets_for_key_and_prefix() {
        assert_eq!(normalize_watch_target("app/cfg", EtcdWatchMode::Key).unwrap(), "/app/cfg");
        assert!(normalize_watch_target("", EtcdWatchMode::Key).is_err());
        assert_eq!(normalize_watch_target("", EtcdWatchMode::Prefix).unwrap(), "/");
        assert_eq!(normalize_watch_target("/", EtcdWatchMode::Prefix).unwrap(), "/");
        assert_eq!(normalize_watch_target("app/", EtcdWatchMode::Prefix).unwrap(), "/app/");
        assert!(normalize_watch_target("/bad\0key", EtcdWatchMode::Prefix).is_err());
    }

    #[test]
    fn formats_watch_cancel_reasons() {
        assert_eq!(format_watch_cancel_error("", 0), "etcd watch canceled by server");
        assert_eq!(format_watch_cancel_error("permission denied", 0), "etcd watch canceled: permission denied");
        assert_eq!(
            format_watch_cancel_error("", 42),
            "etcd watch canceled: required revision compacted (compact_revision=42)"
        );
        assert_eq!(format_watch_cancel_error("compacted", 42), "etcd watch canceled (compacted, compact_revision=42)");
    }
}
