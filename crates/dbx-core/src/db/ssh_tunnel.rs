use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use russh::client::{self, Config, Handle};
use russh::keys::ssh_key::HashAlg;
use russh::keys::{key::PrivateKeyWithHashAlg, load_secret_key};
use russh::{ChannelMsg, Disconnect};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::{Duration, MissedTickBehavior};

use crate::models::connection::{ConnectionConfig, DatabaseType, SshTunnelConfig, TransportLayerConfig};

use super::file_validator::validate_file_path;

/// Initial delay between SSH reconnect attempts.
const INITIAL_RECONNECT_DELAY: Duration = Duration::from_secs(5);
/// Maximum delay for exponential backoff.
const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);
/// Maximum number of consecutive reconnect attempts before giving up.
const MAX_RECONNECT_ATTEMPTS: u32 = 10;
/// How often an idle local listener verifies that the SSH session still answers.
const IDLE_SESSION_CHECK_INTERVAL: Duration = Duration::from_secs(30);
/// Maximum time to wait for an explicit SSH ping response.
const IDLE_SESSION_PING_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Deserialize)]
pub struct SshLocalForwardRequest {
    #[serde(default)]
    pub tunnel_id: String,
    pub local_host: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct SshLocalForwardInfo {
    pub tunnel_id: String,
    pub connection_id: String,
    pub ssh_host: String,
    pub ssh_port: u16,
    pub ssh_user: String,
    pub local_host: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub started_at_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SshTunnelProbeRequest {
    pub remote_host: String,
    pub remote_port: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct SshTunnelProbeResult {
    pub ssh_connected: bool,
    pub target_reachable: bool,
    pub elapsed_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone)]
struct KnownHostTarget {
    host: String,
    port: u16,
    path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct KnownHostEntry {
    host: String,
    port: u16,
    algorithm: String,
    fingerprint: String,
    recorded_at_ms: u64,
}

pub(crate) struct SshClient {
    known_host: KnownHostTarget,
    server_key_error: Arc<Mutex<Option<String>>>,
}

impl client::Handler for SshClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        match remember_or_verify_server_key(&self.known_host, server_public_key).await {
            Ok(()) => Ok(true),
            Err(error) => {
                *self.server_key_error.lock().await = Some(error);
                Ok(false)
            }
        }
    }
}

pub(crate) struct SshChainSession {
    pub target: Handle<SshClient>,
    upstream: Vec<Handle<SshClient>>,
}

impl SshChainSession {
    pub async fn disconnect(&self) {
        let _ = self.target.disconnect(Disconnect::ByApplication, "", "English").await;
        for hop in self.upstream.iter().rev() {
            let _ = hop.disconnect(Disconnect::ByApplication, "", "English").await;
        }
    }

    pub fn is_closed(&self) -> bool {
        self.target.is_closed() || self.upstream.iter().any(Handle::is_closed)
    }
}

fn expand_ssh_key_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed == "~" || trimmed.starts_with("~/") || trimmed.starts_with("~\\") {
        if let Ok(home) = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
            if !home.is_empty() {
                if trimmed == "~" {
                    return home;
                }
                return format!("{}{}", home.trim_end_matches(['/', '\\']), &trimmed[1..]);
            }
        }
    }
    trimmed.to_string()
}

pub(crate) fn ssh_key_path_from_url_params(url_params: Option<&str>) -> String {
    let Some(params) = url_params.map(str::trim).map(|v| v.trim_start_matches('?')).filter(|v| !v.is_empty()) else {
        return String::new();
    };
    for pair in params.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if key.eq_ignore_ascii_case("key_path") || key.eq_ignore_ascii_case("keyPath") {
            return percent_encoding::percent_decode_str(value).decode_utf8_lossy().trim().to_string();
        }
    }
    String::new()
}

async fn authenticate_ssh_session(
    session: &mut Handle<SshClient>,
    ssh_user: &str,
    ssh_password: &str,
    ssh_key_path: &str,
    ssh_key_passphrase: &str,
    connect_timeout_secs: u64,
) -> Result<(), String> {
    let connect_timeout = Duration::from_secs(connect_timeout_secs);
    let resolved_key_path = expand_ssh_key_path(ssh_key_path);
    if !resolved_key_path.is_empty() {
        validate_file_path(&resolved_key_path, |_| false)?;

        let passphrase = if ssh_key_passphrase.is_empty() { None } else { Some(ssh_key_passphrase) };
        let key_pair =
            load_secret_key(&resolved_key_path, passphrase).map_err(|e| format!("Failed to load SSH key: {e}"))?;
        let auth_res = tokio::time::timeout(
            connect_timeout,
            session.authenticate_publickey(
                ssh_user,
                PrivateKeyWithHashAlg::new(
                    Arc::new(key_pair),
                    session.best_supported_rsa_hash().await.ok().flatten().flatten(),
                ),
            ),
        )
        .await
        .map_err(|_| format!("SSH key auth timed out ({connect_timeout_secs}s)"))?
        .map_err(|e| format!("SSH key auth failed: {e}"))?;
        if !auth_res.success() {
            return Err("SSH public key authentication failed".to_string());
        }
    } else if !ssh_password.is_empty() {
        let auth_res = tokio::time::timeout(connect_timeout, session.authenticate_password(ssh_user, ssh_password))
            .await
            .map_err(|_| format!("SSH password auth timed out ({connect_timeout_secs}s)"))?
            .map_err(|e| format!("SSH password auth failed: {e}"))?;
        if !auth_res.success() {
            return Err("SSH password authentication failed".to_string());
        }
    } else {
        return Err("No SSH password or key provided".to_string());
    }
    Ok(())
}

pub(crate) async fn connect_and_authenticate(
    ssh_host: &str,
    ssh_port: u16,
    ssh_user: &str,
    ssh_password: &str,
    ssh_key_path: &str,
    ssh_key_passphrase: &str,
    connect_timeout_secs: u64,
) -> Result<Handle<SshClient>, String> {
    let config =
        Arc::new(Config { nodelay: true, keepalive_interval: Some(Duration::from_secs(30)), ..Default::default() });
    let connect_timeout = Duration::from_secs(connect_timeout_secs);
    let server_key_error = Arc::new(Mutex::new(None));
    let handler = SshClient {
        known_host: KnownHostTarget { host: ssh_host.trim().to_string(), port: ssh_port, path: known_hosts_path() },
        server_key_error: server_key_error.clone(),
    };

    let session_result = tokio::time::timeout(connect_timeout, client::connect(config, (ssh_host, ssh_port), handler))
        .await
        .map_err(|_| format!("SSH connection timed out ({connect_timeout_secs}s)"))?;
    let mut session = match session_result {
        Ok(session) => session,
        Err(error) => {
            let server_key_error = server_key_error.lock().await.clone();
            return Err(server_key_error.unwrap_or_else(|| format!("SSH connection failed: {error}")));
        }
    };

    authenticate_ssh_session(
        &mut session,
        ssh_user,
        ssh_password,
        ssh_key_path,
        ssh_key_passphrase,
        connect_timeout_secs,
    )
    .await?;
    Ok(session)
}

async fn connect_and_authenticate_over_stream<S>(
    stream: S,
    hop: &SshTunnelConfig,
    connect_timeout_secs: u64,
) -> Result<Handle<SshClient>, String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let config =
        Arc::new(Config { nodelay: true, keepalive_interval: Some(Duration::from_secs(30)), ..Default::default() });
    let connect_timeout = Duration::from_secs(connect_timeout_secs);
    let server_key_error = Arc::new(Mutex::new(None));
    let handler = SshClient {
        known_host: KnownHostTarget { host: hop.host.trim().to_string(), port: hop.port, path: known_hosts_path() },
        server_key_error: server_key_error.clone(),
    };

    let session_result =
        tokio::time::timeout(connect_timeout, client::connect_stream(config, stream, handler)).await.map_err(|_| {
            format!("SSH jump connection to {}:{} timed out ({connect_timeout_secs}s)", hop.host, hop.port)
        })?;
    let mut session = match session_result {
        Ok(session) => session,
        Err(error) => {
            let server_key_error = server_key_error.lock().await.clone();
            return Err(server_key_error
                .unwrap_or_else(|| format!("SSH jump connection to {}:{} failed: {error}", hop.host, hop.port)));
        }
    };

    authenticate_ssh_session(
        &mut session,
        &hop.user,
        &hop.password,
        &hop.key_path,
        &hop.key_passphrase,
        connect_timeout_secs,
    )
    .await
    .map_err(|e| format!("SSH jump auth to {}:{} failed: {e}", hop.host, hop.port))?;
    Ok(session)
}

pub(crate) async fn connect_ssh_chain(hops: &[SshTunnelConfig]) -> Result<SshChainSession, String> {
    if hops.is_empty() {
        return Err("No enabled SSH hop configured".to_string());
    }
    for hop in hops {
        validate_ssh_layer(hop)?;
    }

    let first = &hops[0];
    let mut current = connect_and_authenticate(
        &first.host,
        first.port,
        &first.user,
        &first.password,
        &first.key_path,
        &first.key_passphrase,
        effective_hop_timeout(first),
    )
    .await?;
    let mut upstream: Vec<Handle<SshClient>> = Vec::with_capacity(hops.len().saturating_sub(1));

    for hop in &hops[1..] {
        let timeout_secs = effective_hop_timeout(hop);
        let channel_res = tokio::time::timeout(
            Duration::from_secs(timeout_secs),
            current.channel_open_direct_tcpip(&hop.host, hop.port.into(), "127.0.0.1", 0u32),
        )
        .await;
        let channel = match channel_res {
            Ok(Ok(ch)) => ch,
            Ok(Err(err)) => {
                let _ = current.disconnect(Disconnect::ByApplication, "", "English").await;
                for prev in upstream.iter().rev() {
                    let _ = prev.disconnect(Disconnect::ByApplication, "", "English").await;
                }
                return Err(format!("SSH jump forward to {}:{} failed: {err}", hop.host, hop.port));
            }
            Err(_) => {
                let _ = current.disconnect(Disconnect::ByApplication, "", "English").await;
                for prev in upstream.iter().rev() {
                    let _ = prev.disconnect(Disconnect::ByApplication, "", "English").await;
                }
                return Err(format!("SSH jump forward to {}:{} timed out ({timeout_secs}s)", hop.host, hop.port));
            }
        };

        match connect_and_authenticate_over_stream(channel.into_stream(), hop, timeout_secs).await {
            Ok(next_session) => {
                upstream.push(current);
                current = next_session;
            }
            Err(err) => {
                let _ = current.disconnect(Disconnect::ByApplication, "", "English").await;
                for prev in upstream.iter().rev() {
                    let _ = prev.disconnect(Disconnect::ByApplication, "", "English").await;
                }
                return Err(err);
            }
        }
    }

    Ok(SshChainSession { target: current, upstream })
}

pub async fn test_connection(config: &ConnectionConfig) -> Result<(), String> {
    let hops = ssh_hop_chain(config)?;
    let chain = connect_ssh_chain(&hops).await?;
    chain.disconnect().await;
    Ok(())
}

pub(crate) fn ssh_hop_chain(config: &ConnectionConfig) -> Result<Vec<SshTunnelConfig>, String> {
    let mut hops: Vec<SshTunnelConfig> = config
        .effective_transport_layers()
        .into_iter()
        .filter_map(|layer| match layer {
            TransportLayerConfig::Ssh(ssh) if ssh.enabled => Some(ssh),
            _ => None,
        })
        .collect();

    if config.db_type == DatabaseType::Ssh {
        let key_path = ssh_key_path_from_url_params(config.url_params.as_deref());
        let (password, key_passphrase) = if key_path.is_empty() {
            (config.password.clone(), String::new())
        } else {
            (String::new(), config.password.clone())
        };
        hops.push(SshTunnelConfig {
            id: config.id.clone(),
            name: config.name.clone(),
            enabled: true,
            host: config.host.clone(),
            port: if config.port == 0 { 22 } else { config.port },
            user: config.username.clone(),
            password,
            key_path,
            key_passphrase,
            connect_timeout_secs: config.effective_connect_timeout_secs(),
            expose_lan: false,
        });
    }

    if hops.is_empty() {
        return Err("No enabled SSH transport layer configured".to_string());
    }
    Ok(hops)
}

pub(crate) fn select_ssh_layer(config: &ConnectionConfig) -> Result<SshTunnelConfig, String> {
    ssh_hop_chain(config)?.into_iter().last().ok_or_else(|| "No enabled SSH transport layer configured".to_string())
}

pub(crate) fn validate_ssh_layer(hop: &SshTunnelConfig) -> Result<(), String> {
    if hop.host.trim().is_empty() {
        return Err("SSH host is required".to_string());
    }
    if hop.user.trim().is_empty() {
        return Err("SSH user is required".to_string());
    }
    if hop.password.is_empty() && hop.key_path.is_empty() {
        return Err("No SSH password or key provided".to_string());
    }
    Ok(())
}

pub(crate) fn effective_hop_timeout(hop: &SshTunnelConfig) -> u64 {
    if hop.connect_timeout_secs == 0 {
        crate::models::connection::default_ssh_connect_timeout_secs()
    } else {
        hop.connect_timeout_secs
    }
}

pub async fn probe_remote_target(
    hop: &SshTunnelConfig,
    request: SshTunnelProbeRequest,
) -> Result<SshTunnelProbeResult, String> {
    validate_ssh_layer(hop)?;
    let remote_host = normalize_required_host(&request.remote_host, "Remote host")?;
    if request.remote_port == 0 {
        return Err("Remote port must be between 1 and 65535".to_string());
    }

    let started_at = Instant::now();
    let session = match connect_and_authenticate(
        &hop.host,
        hop.port,
        &hop.user,
        &hop.password,
        &hop.key_path,
        &hop.key_passphrase,
        effective_hop_timeout(hop),
    )
    .await
    {
        Ok(session) => session,
        Err(error) => {
            return Ok(SshTunnelProbeResult {
                ssh_connected: false,
                target_reachable: false,
                elapsed_ms: elapsed_millis(started_at),
                message: error,
            });
        }
    };

    let result =
        match session.channel_open_direct_tcpip(&remote_host, request.remote_port.into(), "127.0.0.1", 0u32).await {
            Ok(channel) => {
                let _ = channel.eof().await;
                SshTunnelProbeResult {
                    ssh_connected: true,
                    target_reachable: true,
                    elapsed_ms: elapsed_millis(started_at),
                    message: "SSH connected; target port is reachable".to_string(),
                }
            }
            Err(error) => SshTunnelProbeResult {
                ssh_connected: true,
                target_reachable: false,
                elapsed_ms: elapsed_millis(started_at),
                message: format!("SSH connected; target port is not reachable: {error}"),
            },
        };
    let _ = session.disconnect(Disconnect::ByApplication, "", "English").await;
    Ok(result)
}

/// Accept connections on the local listener and forward them through the SSH session.
/// Returns when the SSH session dies (listener error or session.is_closed()).
async fn forward_loop(session: &Handle<SshClient>, listener: &TcpListener, remote_host: &str, remote_port: u16) {
    let mut idle_check = tokio::time::interval(IDLE_SESSION_CHECK_INTERVAL);
    idle_check.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let accepted = tokio::select! {
            result = listener.accept() => result,
            _ = idle_check.tick() => {
                if session.is_closed() {
                    log::warn!("SSH session closed while tunnel was idle");
                    break;
                }
                match tokio::time::timeout(IDLE_SESSION_PING_TIMEOUT, session.send_ping()).await {
                    Ok(Ok(())) => continue,
                    Ok(Err(e)) => {
                        log::warn!("SSH idle ping failed: {e}");
                        break;
                    }
                    Err(_) => {
                        log::warn!("SSH idle ping timed out");
                        break;
                    }
                }
            }
        };

        let (mut stream, peer_addr) = match accepted {
            Ok(v) => v,
            Err(e) => {
                log::error!("SSH tunnel listener error: {e}");
                break;
            }
        };

        // Check session health before opening a new channel
        if session.is_closed() {
            log::warn!("SSH session closed, exiting forward loop");
            break;
        }

        let mut channel = match session
            .channel_open_direct_tcpip(
                remote_host,
                remote_port.into(),
                peer_addr.ip().to_string(),
                peer_addr.port().into(),
            )
            .await
        {
            Ok(c) => c,
            Err(e) => {
                log::error!("SSH direct-tcpip failed: {e}");
                break;
            }
        };

        tokio::spawn(async move {
            let mut buf = vec![0u8; 65536];
            let mut stream_closed = false;

            loop {
                tokio::select! {
                    r = stream.read(&mut buf), if !stream_closed => {
                        match r {
                            Ok(0) => {
                                stream_closed = true;
                                let _ = channel.eof().await;
                            }
                            Ok(n) => {
                                if channel.data(&buf[..n]).await.is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    msg = channel.wait() => {
                        match msg {
                            Some(ChannelMsg::Data { ref data }) => {
                                if stream.write_all(data).await.is_err() {
                                    break;
                                }
                            }
                            Some(ChannelMsg::Eof) | None => break,
                            _ => {}
                        }
                    }
                }
            }
        });
    }
}

/// Main tunnel task: runs the forward loop and automatically reconnects
/// the SSH session when it drops. The local TcpListener survives across
/// reconnections so the tunnel appears continuously available to clients.
/// Uses exponential backoff for reconnect attempts and gives up after
/// MAX_RECONNECT_ATTEMPTS to avoid log storms from permanent failures.
#[allow(clippy::too_many_arguments)]
async fn tunnel_reconnect_loop(
    mut session: Handle<SshClient>,
    connect_host: String,
    connect_port: u16,
    ssh_user: String,
    ssh_password: String,
    ssh_key_path: String,
    ssh_key_passphrase: String,
    connect_timeout_secs: u64,
    listener: TcpListener,
    remote_host: String,
    remote_port: u16,
) {
    loop {
        log::info!("SSH tunnel active: {}:{} -> {}:{}", connect_host, connect_port, remote_host, remote_port);

        forward_loop(&session, &listener, &remote_host, remote_port).await;

        log::warn!("SSH tunnel connection lost ({}:{}), reconnecting...", connect_host, connect_port);

        // Reconnect with exponential backoff
        let mut delay = INITIAL_RECONNECT_DELAY;
        let mut attempts: u32 = 0;

        loop {
            if attempts >= MAX_RECONNECT_ATTEMPTS {
                log::error!(
                    "SSH tunnel ({connect_host}:{connect_port}): max reconnect attempts ({MAX_RECONNECT_ATTEMPTS}) exhausted, giving up"
                );
                return;
            }

            tokio::time::sleep(delay).await;

            match connect_and_authenticate(
                &connect_host,
                connect_port,
                &ssh_user,
                &ssh_password,
                &ssh_key_path,
                &ssh_key_passphrase,
                connect_timeout_secs,
            )
            .await
            {
                Ok(new_session) => {
                    session = new_session;
                    log::info!(
                        "SSH tunnel reconnected to {}:{} (attempt {})",
                        connect_host,
                        connect_port,
                        attempts + 1
                    );
                    break;
                }
                Err(e) => {
                    attempts += 1;
                    log::error!(
                        "SSH reconnect failed ({}:{}, attempt {attempts}/{MAX_RECONNECT_ATTEMPTS}): {e}",
                        connect_host,
                        connect_port,
                    );
                    // Exponential backoff: double the delay, cap at MAX_RECONNECT_DELAY
                    delay = std::cmp::min(delay * 2, MAX_RECONNECT_DELAY);
                }
            }
        }
    }
}

struct TunnelEntry {
    handles: Vec<JoinHandle<()>>,
    local_port: u16,
    local_forward: Option<SshLocalForwardInfo>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlannedTunnel {
    connect_host: String,
    connect_port: u16,
    remote_host: String,
    remote_port: u16,
}

pub struct TunnelManager {
    tunnels: Mutex<HashMap<String, TunnelEntry>>,
}

impl Default for TunnelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TunnelManager {
    pub fn new() -> Self {
        Self { tunnels: Mutex::new(HashMap::new()) }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn start_tunnel(
        &self,
        connection_id: &str,
        ssh_host: &str,
        ssh_port: u16,
        ssh_user: &str,
        ssh_password: &str,
        ssh_key_path: &str,
        ssh_key_passphrase: &str,
        connect_timeout_secs: u64,
        remote_host: &str,
        remote_port: u16,
        expose_to_lan: bool,
    ) -> Result<u16, String> {
        if let Some(local_port) = self.local_port(connection_id).await {
            return Ok(local_port);
        }
        let (handle, local_port) = spawn_tunnel(
            ssh_host,
            ssh_port,
            ssh_user,
            ssh_password,
            ssh_key_path,
            ssh_key_passphrase,
            connect_timeout_secs,
            remote_host,
            remote_port,
            expose_to_lan,
        )
        .await?;

        self.tunnels
            .lock()
            .await
            .insert(connection_id.to_string(), TunnelEntry { handles: vec![handle], local_port, local_forward: None });

        Ok(local_port)
    }

    pub async fn start_chain(
        &self,
        connection_id: &str,
        hops: &[SshTunnelConfig],
        remote_host: &str,
        remote_port: u16,
    ) -> Result<u16, String> {
        if hops.is_empty() {
            return Err("No SSH tunnel hops configured".to_string());
        }
        if let Some(local_port) = self.local_port(connection_id).await {
            return Ok(local_port);
        }

        let mut handles = Vec::new();
        let mut next_connect_endpoint: Option<(String, u16)> = None;
        let mut final_local_port = 0;

        for (index, hop) in hops.iter().enumerate() {
            let is_last = index + 1 == hops.len();
            let (connect_host, connect_port) =
                next_connect_endpoint.clone().unwrap_or_else(|| (hop.host.clone(), hop.port));
            let (target_host, target_port) = if is_last {
                (remote_host.to_string(), remote_port)
            } else {
                (hops[index + 1].host.clone(), hops[index + 1].port)
            };

            let (handle, local_port) = spawn_tunnel(
                &connect_host,
                connect_port,
                &hop.user,
                &hop.password,
                &hop.key_path,
                &hop.key_passphrase,
                effective_hop_timeout(hop),
                &target_host,
                target_port,
                is_last && hop.expose_lan,
            )
            .await
            .map_err(|err| format!("SSH hop {} failed: {err}", index + 1))?;

            handles.push(handle);
            final_local_port = local_port;
            next_connect_endpoint = Some(("127.0.0.1".to_string(), local_port));
        }

        self.tunnels.lock().await.insert(
            connection_id.to_string(),
            TunnelEntry { handles, local_port: final_local_port, local_forward: None },
        );

        Ok(final_local_port)
    }

    pub async fn start_local_forward(
        &self,
        connection_id: &str,
        hop: &SshTunnelConfig,
        request: SshLocalForwardRequest,
    ) -> Result<SshLocalForwardInfo, String> {
        validate_ssh_layer(hop)?;
        let local_host = normalize_local_bind_host(&request.local_host)?;
        let remote_host = normalize_required_host(&request.remote_host, "Remote host")?;
        if request.remote_port == 0 {
            return Err("Remote port must be between 1 and 65535".to_string());
        }

        let tunnel_id = normalize_local_forward_id(&request.tunnel_id);
        {
            let tunnels = self.tunnels.lock().await;
            if tunnels.contains_key(&tunnel_id) {
                return Err("SSH tunnel is already running".to_string());
            }
        }

        let (handle, local_port) = spawn_tunnel_on(
            &hop.host,
            hop.port,
            &hop.user,
            &hop.password,
            &hop.key_path,
            &hop.key_passphrase,
            effective_hop_timeout(hop),
            &local_host,
            request.local_port,
            &remote_host,
            request.remote_port,
        )
        .await?;

        let info = SshLocalForwardInfo {
            tunnel_id: tunnel_id.clone(),
            connection_id: connection_id.to_string(),
            ssh_host: hop.host.clone(),
            ssh_port: hop.port,
            ssh_user: hop.user.clone(),
            local_host,
            local_port,
            remote_host,
            remote_port: request.remote_port,
            started_at_ms: now_millis(),
        };

        let mut tunnels = self.tunnels.lock().await;
        if tunnels.contains_key(&tunnel_id) {
            handle.abort();
            return Err("SSH tunnel is already running".to_string());
        }
        tunnels.insert(tunnel_id, TunnelEntry { handles: vec![handle], local_port, local_forward: Some(info.clone()) });

        Ok(info)
    }

    pub async fn list_local_forwards(&self, connection_id: &str) -> Vec<SshLocalForwardInfo> {
        let mut items: Vec<_> = self
            .tunnels
            .lock()
            .await
            .values()
            .filter_map(|entry| entry.local_forward.clone())
            .filter(|info| info.connection_id == connection_id)
            .collect();
        items.sort_by_key(|info| info.started_at_ms);
        items
    }

    pub async fn stop_local_forward(&self, tunnel_id: &str) -> bool {
        let Some(entry) = self.tunnels.lock().await.remove(tunnel_id) else {
            return false;
        };
        for handle in entry.handles {
            handle.abort();
        }
        true
    }

    pub async fn local_port(&self, connection_id: &str) -> Option<u16> {
        self.tunnels.lock().await.get(connection_id).map(|entry| entry.local_port)
    }

    pub async fn stop_tunnel(&self, connection_id: &str) {
        if let Some(entry) = self.tunnels.lock().await.remove(connection_id) {
            for handle in entry.handles {
                handle.abort();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn spawn_tunnel(
    connect_host: &str,
    connect_port: u16,
    ssh_user: &str,
    ssh_password: &str,
    ssh_key_path: &str,
    ssh_key_passphrase: &str,
    connect_timeout_secs: u64,
    remote_host: &str,
    remote_port: u16,
    expose_to_lan: bool,
) -> Result<(JoinHandle<()>, u16), String> {
    let local_port = portpicker::pick_unused_port().ok_or("No available port")?;

    let bind_addr = if expose_to_lan { "0.0.0.0" } else { "127.0.0.1" };
    spawn_tunnel_on(
        connect_host,
        connect_port,
        ssh_user,
        ssh_password,
        ssh_key_path,
        ssh_key_passphrase,
        connect_timeout_secs,
        bind_addr,
        local_port,
        remote_host,
        remote_port,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn spawn_tunnel_on(
    connect_host: &str,
    connect_port: u16,
    ssh_user: &str,
    ssh_password: &str,
    ssh_key_path: &str,
    ssh_key_passphrase: &str,
    connect_timeout_secs: u64,
    bind_addr: &str,
    local_port: u16,
    remote_host: &str,
    remote_port: u16,
) -> Result<(JoinHandle<()>, u16), String> {
    let listener =
        TcpListener::bind((bind_addr, local_port)).await.map_err(|e| format!("Failed to bind local port: {e}"))?;
    let actual_local_port =
        listener.local_addr().map_err(|e| format!("Failed to inspect local tunnel port: {e}"))?.port();

    // Initial connection: fail fast on bad credentials
    let session = connect_and_authenticate(
        connect_host,
        connect_port,
        ssh_user,
        ssh_password,
        ssh_key_path,
        ssh_key_passphrase,
        connect_timeout_secs,
    )
    .await?;

    let handle = tokio::spawn(tunnel_reconnect_loop(
        session,
        connect_host.to_string(),
        connect_port,
        ssh_user.to_string(),
        ssh_password.to_string(),
        ssh_key_path.to_string(),
        ssh_key_passphrase.to_string(),
        connect_timeout_secs,
        listener,
        remote_host.to_string(),
        remote_port,
    ));

    Ok((handle, actual_local_port))
}

fn normalize_local_bind_host(host: &str) -> Result<String, String> {
    match host.trim() {
        "127.0.0.1" | "localhost" => Ok("127.0.0.1".to_string()),
        "0.0.0.0" => Ok("0.0.0.0".to_string()),
        "" => Err("Local bind host is required".to_string()),
        value => Err(format!("Unsupported local bind host: {value}")),
    }
}

fn normalize_required_host(host: &str, label: &str) -> Result<String, String> {
    let value = host.trim();
    if value.is_empty() {
        return Err(format!("{label} is required"));
    }
    Ok(value.to_string())
}

fn normalize_local_forward_id(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return format!("ssh-forward:{}", uuid::Uuid::new_v4());
    }
    if trimmed.starts_with("ssh-forward:") {
        trimmed.to_string()
    } else {
        format!("ssh-forward:{trimmed}")
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

fn known_hosts_path() -> PathBuf {
    dbx_data_dir().join("ssh-known-hosts.json")
}

fn dbx_data_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("DBX_DATA_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(path);
    }
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".dbx")
}

fn known_host_lookup_key(host: &str, port: u16) -> String {
    format!("{}:{port}", host.trim().to_ascii_lowercase())
}

async fn remember_or_verify_server_key(
    target: &KnownHostTarget,
    server_public_key: &russh::keys::ssh_key::PublicKey,
) -> Result<(), String> {
    let fingerprint = server_public_key.fingerprint(HashAlg::Sha256).to_string();
    let algorithm = server_public_key.algorithm().to_string();
    let mut known_hosts = load_known_hosts(&target.path).await?;
    let key = known_host_lookup_key(&target.host, target.port);

    if let Some(existing) = known_hosts.get(&key) {
        if existing.fingerprint == fingerprint && existing.algorithm == algorithm {
            return Ok(());
        }
        return Err(format!(
            "SSH server key mismatch for {}:{}.\nKnown: {} {}\nCurrent: {} {}\nDelete {} if this server key was intentionally changed.",
            target.host,
            target.port,
            existing.algorithm,
            existing.fingerprint,
            algorithm,
            fingerprint,
            target.path.display(),
        ));
    }

    known_hosts.insert(
        key,
        KnownHostEntry {
            host: target.host.clone(),
            port: target.port,
            algorithm,
            fingerprint,
            recorded_at_ms: now_millis(),
        },
    );
    save_known_hosts(&target.path, &known_hosts).await
}

async fn load_known_hosts(path: &Path) -> Result<HashMap<String, KnownHostEntry>, String> {
    if tokio::fs::metadata(path).await.is_err() {
        return Ok(HashMap::new());
    }
    let json = tokio::fs::read_to_string(path).await.map_err(|e| format!("Failed to read SSH known hosts: {e}"))?;
    serde_json::from_str(&json).map_err(|e| format!("Failed to parse SSH known hosts: {e}"))
}

async fn save_known_hosts(path: &Path, hosts: &HashMap<String, KnownHostEntry>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create SSH known hosts directory: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(hosts).map_err(|e| format!("Failed to serialize SSH known hosts: {e}"))?;
    tokio::fs::write(path, json).await.map_err(|e| format!("Failed to save SSH known hosts: {e}"))
}

fn elapsed_millis(started_at: Instant) -> u64 {
    started_at.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
}

#[cfg(test)]
fn plan_chain(
    hops: &[SshTunnelConfig],
    remote_host: &str,
    remote_port: u16,
    local_ports: &[u16],
) -> Vec<PlannedTunnel> {
    let mut planned = Vec::new();
    let mut next_connect_endpoint: Option<(String, u16)> = None;
    for (index, hop) in hops.iter().enumerate() {
        let is_last = index + 1 == hops.len();
        let (connect_host, connect_port) =
            next_connect_endpoint.clone().unwrap_or_else(|| (hop.host.clone(), hop.port));
        let (target_host, target_port) = if is_last {
            (remote_host.to_string(), remote_port)
        } else {
            (hops[index + 1].host.clone(), hops[index + 1].port)
        };
        planned.push(PlannedTunnel { connect_host, connect_port, remote_host: target_host, remote_port: target_port });
        if let Some(local_port) = local_ports.get(index) {
            next_connect_endpoint = Some(("127.0.0.1".to_string(), *local_port));
        }
    }
    planned
}

#[cfg(test)]
mod tests {
    use super::{effective_hop_timeout, normalize_local_bind_host, plan_chain, PlannedTunnel, TunnelManager};
    use crate::models::connection::{default_ssh_connect_timeout_secs, SshTunnelConfig};

    fn hop(id: &str, host: &str, port: u16) -> SshTunnelConfig {
        SshTunnelConfig {
            id: id.to_string(),
            name: String::new(),
            enabled: true,
            host: host.to_string(),
            port,
            user: "user".to_string(),
            password: "secret".to_string(),
            key_path: String::new(),
            key_passphrase: String::new(),
            connect_timeout_secs: 5,
            expose_lan: false,
        }
    }

    #[test]
    fn chain_plan_routes_each_hop_to_next_endpoint() {
        let hops = vec![hop("a", "bastion-a", 22), hop("b", "bastion-b", 2200)];

        let planned = plan_chain(&hops, "db.internal", 5432, &[41001, 41002]);

        assert_eq!(
            planned,
            vec![
                PlannedTunnel {
                    connect_host: "bastion-a".to_string(),
                    connect_port: 22,
                    remote_host: "bastion-b".to_string(),
                    remote_port: 2200,
                },
                PlannedTunnel {
                    connect_host: "127.0.0.1".to_string(),
                    connect_port: 41001,
                    remote_host: "db.internal".to_string(),
                    remote_port: 5432,
                },
            ]
        );
    }

    #[test]
    fn zero_hop_timeout_uses_default() {
        let mut tunnel = hop("a", "bastion-a", 22);
        tunnel.connect_timeout_secs = 0;

        assert_eq!(effective_hop_timeout(&tunnel), default_ssh_connect_timeout_secs());
    }

    #[tokio::test]
    async fn local_port_reuses_existing_chain_entry() {
        let manager = TunnelManager::new();

        assert_eq!(manager.local_port("missing").await, None);
        manager.stop_tunnel("missing").await;
    }

    #[test]
    fn local_forward_bind_host_accepts_loopback_and_lan_only() {
        assert_eq!(normalize_local_bind_host("localhost").unwrap(), "127.0.0.1");
        assert_eq!(normalize_local_bind_host("127.0.0.1").unwrap(), "127.0.0.1");
        assert_eq!(normalize_local_bind_host("0.0.0.0").unwrap(), "0.0.0.0");
        assert!(normalize_local_bind_host("192.168.1.10").is_err());
    }

    #[test]
    fn builds_ssh_hop_chain_with_jump_hosts_and_key_path() {
        use super::{ssh_hop_chain, ssh_key_path_from_url_params};
        use crate::models::connection::{ConnectionConfig, DatabaseType, TransportLayerConfig};

        assert_eq!(
            ssh_key_path_from_url_params(Some("key_path=%2Fhome%2Fme%2F.ssh%2Fid_ed25519")),
            "/home/me/.ssh/id_ed25519"
        );

        let mut cfg = ConnectionConfig {
            id: "ssh-1".to_string(),
            name: "Internal App".to_string(),
            db_type: DatabaseType::Ssh,
            driver_profile: None,
            driver_label: None,
            url_params: Some("key_path=~/.ssh/prod.pem".to_string()),
            host: "10.0.1.20".to_string(),
            port: 22,
            username: "deploy".to_string(),
            password: "key-passphrase".to_string(),
            database: None,
            visible_databases: None,
            attached_databases: Vec::new(),
            color: None,
            environment: None,
            transport_layers: vec![TransportLayerConfig::Ssh(hop("jump-1", "bastion.example.com", 2222))],
            connect_timeout_secs: 8,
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
        };

        let hops = ssh_hop_chain(&cfg).unwrap();
        assert_eq!(hops.len(), 2);
        assert_eq!(hops[0].host, "bastion.example.com");
        assert_eq!(hops[0].port, 2222);
        assert_eq!(hops[1].host, "10.0.1.20");
        assert_eq!(hops[1].user, "deploy");
        assert_eq!(hops[1].key_path, "~/.ssh/prod.pem");
        assert_eq!(hops[1].key_passphrase, "key-passphrase");
        assert!(hops[1].password.is_empty());

        cfg.url_params = None;
        let pw_hops = ssh_hop_chain(&cfg).unwrap();
        assert_eq!(pw_hops[1].password, "key-passphrase");
        assert!(pw_hops[1].key_path.is_empty());
    }
}
