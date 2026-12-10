use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use zookeeper_client::{
    Acls, AddWatchMode, Client, CreateMode, EventType, PersistentWatcher, SessionState, Stat, WatchedEvent,
};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct ZooKeeperConnection {
    pub config: ConnectionConfig,
    pub connect_string: String,
    pub client: Client,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperNodeStat {
    pub czxid: i64,
    pub mzxid: i64,
    pub pzxid: i64,
    pub ctime: i64,
    pub mtime: i64,
    pub version: i32,
    pub cversion: i32,
    pub aversion: i32,
    pub ephemeral_owner: i64,
    pub data_length: i32,
    pub num_children: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperChildInfo {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperNodeInfo {
    pub path: String,
    pub children: Vec<ZooKeeperChildInfo>,
    pub stat: ZooKeeperNodeStat,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperNodeData {
    pub path: String,
    pub data_base64: String,
    pub data_utf8: Option<String>,
    pub stat: ZooKeeperNodeStat,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperSetDataRequest {
    pub path: String,
    pub data: String,
    #[serde(default)]
    pub encoding: ZooKeeperDataEncoding,
    pub expected_version: Option<i32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ZooKeeperDataEncoding {
    #[default]
    Utf8,
    Base64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperCreateNodeRequest {
    pub path: String,
    pub data: String,
    #[serde(default)]
    pub encoding: ZooKeeperDataEncoding,
    #[serde(default)]
    pub mode: ZooKeeperCreateMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ZooKeeperCreateMode {
    #[default]
    Persistent,
    PersistentSequential,
    Ephemeral,
    EphemeralSequential,
    Container,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperWatchRequest {
    pub watch_id: String,
    pub path: String,
    #[serde(default)]
    pub mode: ZooKeeperWatchMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ZooKeeperWatchMode {
    #[default]
    Persistent,
    PersistentRecursive,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperWatchInfo {
    pub watch_id: String,
    pub connection_id: String,
    pub path: String,
    pub mode: ZooKeeperWatchMode,
    pub started_at_ms: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ZooKeeperWatchStatus {
    Started,
    Event,
    Stopped,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperWatchEvent {
    pub watch_id: String,
    pub connection_id: String,
    pub watched_path: String,
    pub mode: ZooKeeperWatchMode,
    pub status: ZooKeeperWatchStatus,
    pub event_type: Option<String>,
    pub event_path: Option<String>,
    pub session_state: Option<String>,
    pub zxid: Option<i64>,
    pub error: Option<String>,
    pub at_ms: i64,
}

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<ZooKeeperConnection, String> {
    if config.ssl {
        return Err("ZooKeeper TLS is not supported by this build yet".to_string());
    }
    let connect_string = connect_string(config, host, port);
    let client = tokio::time::timeout(timeout, Client::connect(&connect_string))
        .await
        .map_err(|_| format!("ZooKeeper connection timed out ({}s)", timeout.as_secs()))?
        .map_err(|error| format!("ZooKeeper connect failed: {error}"))?;
    if !config.username.trim().is_empty() {
        let auth = format!("{}:{}", config.username.trim(), config.password);
        client
            .auth("digest", auth.as_bytes())
            .await
            .map_err(|error| format!("ZooKeeper digest auth failed: {error}"))?;
    }
    let connection = ZooKeeperConnection { config: config.clone(), connect_string, client };
    test_connection(&connection).await?;
    Ok(connection)
}

pub async fn test_connection(connection: &ZooKeeperConnection) -> Result<(), String> {
    let _ = connection.client.check_stat("/").await.map_err(|error| format!("ZooKeeper stat failed: {error}"))?;
    Ok(())
}

pub async fn list_children(connection: &ZooKeeperConnection, path: &str) -> Result<ZooKeeperNodeInfo, String> {
    let path = normalize_path(path)?;
    let (mut children, stat) = connection
        .client
        .get_children(&path)
        .await
        .map_err(|error| format!("ZooKeeper list children failed for {path}: {error}"))?;
    children.sort_by_key(|name| name.to_lowercase());
    let child_infos = children.into_iter().map(|name| child_info(&path, name)).collect();
    Ok(ZooKeeperNodeInfo { path, children: child_infos, stat: stat.into() })
}

pub async fn get_data(connection: &ZooKeeperConnection, path: &str) -> Result<ZooKeeperNodeData, String> {
    let path = normalize_path(path)?;
    let (data, stat) = connection
        .client
        .get_data(&path)
        .await
        .map_err(|error| format!("ZooKeeper read data failed for {path}: {error}"))?;
    Ok(node_data(path, data, stat))
}

pub async fn set_data(
    connection: &ZooKeeperConnection,
    request: ZooKeeperSetDataRequest,
) -> Result<ZooKeeperNodeStat, String> {
    let path = normalize_path(&request.path)?;
    let data = decode_request_data(&request.data, request.encoding)?;
    let stat = connection
        .client
        .set_data(&path, &data, request.expected_version)
        .await
        .map_err(|error| format!("ZooKeeper write data failed for {path}: {error}"))?;
    Ok(stat.into())
}

pub async fn create_node(
    connection: &ZooKeeperConnection,
    request: ZooKeeperCreateNodeRequest,
) -> Result<ZooKeeperNodeStat, String> {
    let path = normalize_path(&request.path)?;
    if path == "/" {
        return Err("ZooKeeper root node cannot be created".to_string());
    }
    let data = decode_request_data(&request.data, request.encoding)?;
    let options = create_mode(request.mode).with_acls(Acls::anyone_all());
    let (stat, _) = connection
        .client
        .create(&path, &data, &options)
        .await
        .map_err(|error| format!("ZooKeeper create node failed for {path}: {error}"))?;
    Ok(stat.into())
}

pub async fn delete_node(
    connection: &ZooKeeperConnection,
    path: &str,
    expected_version: Option<i32>,
) -> Result<(), String> {
    let path = normalize_path(path)?;
    if path == "/" {
        return Err("ZooKeeper root node cannot be deleted".to_string());
    }
    connection
        .client
        .delete(&path, expected_version)
        .await
        .map_err(|error| format!("ZooKeeper delete node failed for {path}: {error}"))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperExportNode {
    pub path: String,
    pub data_base64: String,
    pub data_utf8: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperExportPayload {
    pub version: i32,
    pub root: String,
    pub nodes: Vec<ZooKeeperExportNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperImportNode {
    pub path: String,
    pub data: String,
    #[serde(default)]
    pub encoding: ZooKeeperDataEncoding,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperImportRequest {
    pub nodes: Vec<ZooKeeperImportNode>,
    #[serde(default)]
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperImportNodeResult {
    pub path: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ZooKeeperImportResult {
    pub total: usize,
    pub created: usize,
    pub updated: usize,
    pub skipped: usize,
    pub failed: usize,
    pub items: Vec<ZooKeeperImportNodeResult>,
}

const ZK_EXPORT_MAX_NODES: usize = 5000;

pub async fn export_subtree(connection: &ZooKeeperConnection, path: &str) -> Result<ZooKeeperExportPayload, String> {
    let root = normalize_path(path)?;
    let mut nodes = Vec::new();
    let mut queue = vec![root.clone()];
    while let Some(current) = queue.pop() {
        if nodes.len() >= ZK_EXPORT_MAX_NODES {
            return Err(format!("ZooKeeper export exceeded max nodes ({ZK_EXPORT_MAX_NODES}) under {root}"));
        }
        let data = get_data(connection, &current).await?;
        nodes.push(ZooKeeperExportNode {
            path: data.path.clone(),
            data_base64: data.data_base64,
            data_utf8: data.data_utf8,
        });
        let info = list_children(connection, &current).await?;
        // DFS: push children reverse so natural order is more stable
        for child in info.children.into_iter().rev() {
            queue.push(child.path);
        }
    }
    nodes.sort_by(|left, right| {
        path_depth(&left.path).cmp(&path_depth(&right.path)).then_with(|| left.path.cmp(&right.path))
    });
    Ok(ZooKeeperExportPayload { version: 1, root, nodes })
}

pub async fn import_nodes(
    connection: &ZooKeeperConnection,
    request: ZooKeeperImportRequest,
) -> Result<ZooKeeperImportResult, String> {
    if request.nodes.is_empty() {
        return Err("ZooKeeper import requires at least one node".to_string());
    }
    if request.nodes.len() > ZK_EXPORT_MAX_NODES {
        return Err(format!("ZooKeeper import exceeded max nodes ({ZK_EXPORT_MAX_NODES})"));
    }
    let mut nodes = request.nodes;
    nodes.sort_by(|left, right| {
        path_depth(&left.path).cmp(&path_depth(&right.path)).then_with(|| left.path.cmp(&right.path))
    });
    let mut created = 0usize;
    let mut updated = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut items = Vec::with_capacity(nodes.len());
    for node in nodes {
        let path = match normalize_path(&node.path) {
            Ok(path) => path,
            Err(error) => {
                failed += 1;
                items.push(ZooKeeperImportNodeResult {
                    path: node.path,
                    status: "failed".to_string(),
                    message: Some(error),
                });
                continue;
            }
        };
        if path == "/" {
            skipped += 1;
            items.push(ZooKeeperImportNodeResult {
                path,
                status: "skipped".to_string(),
                message: Some("root node is not imported".to_string()),
            });
            continue;
        }
        let exists = connection.client.check_stat(&path).await.is_ok();
        if exists {
            if !request.overwrite {
                skipped += 1;
                items.push(ZooKeeperImportNodeResult {
                    path,
                    status: "skipped".to_string(),
                    message: Some("node exists and overwrite=false".to_string()),
                });
                continue;
            }
            match set_data(
                connection,
                ZooKeeperSetDataRequest {
                    path: path.clone(),
                    data: node.data.clone(),
                    encoding: node.encoding,
                    expected_version: None,
                },
            )
            .await
            {
                Ok(_) => {
                    updated += 1;
                    items.push(ZooKeeperImportNodeResult { path, status: "updated".to_string(), message: None });
                }
                Err(error) => {
                    failed += 1;
                    items.push(ZooKeeperImportNodeResult { path, status: "failed".to_string(), message: Some(error) });
                }
            }
            continue;
        }
        match create_node(
            connection,
            ZooKeeperCreateNodeRequest {
                path: path.clone(),
                data: node.data.clone(),
                encoding: node.encoding,
                mode: ZooKeeperCreateMode::Persistent,
            },
        )
        .await
        {
            Ok(_) => {
                created += 1;
                items.push(ZooKeeperImportNodeResult { path, status: "created".to_string(), message: None });
            }
            Err(error) => {
                failed += 1;
                items.push(ZooKeeperImportNodeResult { path, status: "failed".to_string(), message: Some(error) });
            }
        }
    }
    Ok(ZooKeeperImportResult { total: items.len(), created, updated, skipped, failed, items })
}

fn path_depth(path: &str) -> usize {
    if path == "/" {
        return 0;
    }
    path.trim_matches('/').split('/').filter(|s| !s.is_empty()).count()
}
pub async fn start_watch(
    connection: &ZooKeeperConnection,
    path: &str,
    mode: ZooKeeperWatchMode,
) -> Result<(String, PersistentWatcher), String> {
    let path = normalize_path(path)?;
    let watcher = connection
        .client
        .watch(&path, watch_mode(mode))
        .await
        .map_err(|error| format!("ZooKeeper watch failed for {path}: {error}"))?;
    Ok((path, watcher))
}

fn connect_string(config: &ConnectionConfig, host: &str, port: u16) -> String {
    url_param(config, &["connect_string", "connectString", "ensemble"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{host}:{port}"))
}

fn child_info(parent: &str, name: String) -> ZooKeeperChildInfo {
    let path = if parent == "/" { format!("/{name}") } else { format!("{parent}/{name}") };
    ZooKeeperChildInfo { name, path }
}

fn node_data(path: String, data: Vec<u8>, stat: Stat) -> ZooKeeperNodeData {
    let data_utf8 = String::from_utf8(data.clone()).ok();
    ZooKeeperNodeData { path, data_base64: BASE64_STANDARD.encode(data), data_utf8, stat: stat.into() }
}

fn decode_request_data(value: &str, encoding: ZooKeeperDataEncoding) -> Result<Vec<u8>, String> {
    match encoding {
        ZooKeeperDataEncoding::Utf8 => Ok(value.as_bytes().to_vec()),
        ZooKeeperDataEncoding::Base64 => BASE64_STANDARD
            .decode(value.trim())
            .map_err(|error| format!("ZooKeeper base64 data decode failed: {error}")),
    }
}

fn create_mode(mode: ZooKeeperCreateMode) -> CreateMode {
    match mode {
        ZooKeeperCreateMode::Persistent => CreateMode::Persistent,
        ZooKeeperCreateMode::PersistentSequential => CreateMode::PersistentSequential,
        ZooKeeperCreateMode::Ephemeral => CreateMode::Ephemeral,
        ZooKeeperCreateMode::EphemeralSequential => CreateMode::EphemeralSequential,
        ZooKeeperCreateMode::Container => CreateMode::Container,
    }
}

fn watch_mode(mode: ZooKeeperWatchMode) -> AddWatchMode {
    match mode {
        ZooKeeperWatchMode::Persistent => AddWatchMode::Persistent,
        ZooKeeperWatchMode::PersistentRecursive => AddWatchMode::PersistentRecursive,
    }
}

fn normalize_path(path: &str) -> Result<String, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("ZooKeeper path is required".to_string());
    }
    if !trimmed.starts_with('/') {
        return Err("ZooKeeper path must start with /".to_string());
    }
    if trimmed.len() > 1 && trimmed.ends_with('/') {
        return Ok(trimmed.trim_end_matches('/').to_string());
    }
    Ok(trimmed.to_string())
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

impl ZooKeeperWatchEvent {
    pub fn started(info: &ZooKeeperWatchInfo) -> Self {
        Self::base(info, ZooKeeperWatchStatus::Started)
    }

    pub fn stopped(info: &ZooKeeperWatchInfo) -> Self {
        Self::base(info, ZooKeeperWatchStatus::Stopped)
    }

    pub fn changed(info: &ZooKeeperWatchInfo, event: WatchedEvent) -> Self {
        let event_path = if event.path.is_empty() { None } else { Some(event.path) };
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            watched_path: info.path.clone(),
            mode: info.mode,
            status: ZooKeeperWatchStatus::Event,
            event_type: Some(event.event_type.to_string()),
            event_path,
            session_state: Some(event.session_state.to_string()),
            zxid: (event.zxid != WatchedEvent::NO_ZXID).then_some(event.zxid),
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn error(
        watch_id: &str,
        connection_id: &str,
        watched_path: &str,
        mode: ZooKeeperWatchMode,
        error: String,
    ) -> Self {
        Self {
            watch_id: watch_id.to_string(),
            connection_id: connection_id.to_string(),
            watched_path: watched_path.to_string(),
            mode,
            status: ZooKeeperWatchStatus::Error,
            event_type: None,
            event_path: None,
            session_state: None,
            zxid: None,
            error: Some(error),
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }

    fn base(info: &ZooKeeperWatchInfo, status: ZooKeeperWatchStatus) -> Self {
        Self {
            watch_id: info.watch_id.clone(),
            connection_id: info.connection_id.clone(),
            watched_path: info.path.clone(),
            mode: info.mode,
            status,
            event_type: None,
            event_path: None,
            session_state: None,
            zxid: None,
            error: None,
            at_ms: chrono::Utc::now().timestamp_millis(),
        }
    }
}

pub fn is_terminal_watch_event(event: &WatchedEvent) -> bool {
    event.event_type == EventType::Session
        && matches!(event.session_state, SessionState::AuthFailed | SessionState::Expired | SessionState::Closed)
}

impl From<Stat> for ZooKeeperNodeStat {
    fn from(stat: Stat) -> Self {
        Self {
            czxid: stat.czxid,
            mzxid: stat.mzxid,
            pzxid: stat.pzxid,
            ctime: stat.ctime,
            mtime: stat.mtime,
            version: stat.version,
            cversion: stat.cversion,
            aversion: stat.aversion,
            ephemeral_owner: stat.ephemeral_owner,
            data_length: stat.data_length,
            num_children: stat.num_children,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn config() -> ConnectionConfig {
        ConnectionConfig {
            id: "zk".to_string(),
            name: "ZooKeeper".to_string(),
            db_type: DatabaseType::ZooKeeper,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 2181,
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
    fn builds_default_connect_string() {
        assert_eq!(connect_string(&config(), "10.0.0.2", 2181), "10.0.0.2:2181");
    }

    #[test]
    fn accepts_ensemble_url_param() {
        let mut cfg = config();
        cfg.url_params = Some("ensemble=zk1:2181,zk2:2181".to_string());
        assert_eq!(connect_string(&cfg, "ignored", 2181), "zk1:2181,zk2:2181");
    }

    #[test]
    fn normalizes_znode_path() {
        assert_eq!(normalize_path("/app/").unwrap(), "/app");
        assert_eq!(normalize_path("/").unwrap(), "/");
        assert!(normalize_path("app").is_err());
    }

    #[test]
    fn decodes_base64_request_data() {
        let data = decode_request_data("5Lit5paH", ZooKeeperDataEncoding::Base64).unwrap();
        assert_eq!(String::from_utf8(data).unwrap(), "中文");
    }
}
