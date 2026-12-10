use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use russh::ChannelMsg;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::models::connection::{ConnectionConfig, SshTunnelConfig};

use super::ssh_tunnel::{connect_ssh_chain, ssh_hop_chain, SshChainSession};

const EXEC_SESSION_IDLE_TTL: Duration = Duration::from_secs(600);
const EXEC_SESSION_CACHE_LIMIT: usize = 16;

struct CachedExecSession {
    session: Arc<SshChainSession>,
    last_used: Instant,
}

static EXEC_SESSION_CACHE: OnceLock<Mutex<HashMap<String, CachedExecSession>>> = OnceLock::new();

fn exec_session_cache() -> &'static Mutex<HashMap<String, CachedExecSession>> {
    EXEC_SESSION_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn hop_chain_cache_key(connection_id: &str, hops: &[SshTunnelConfig]) -> String {
    let mut hasher = DefaultHasher::new();
    connection_id.hash(&mut hasher);
    for hop in hops {
        hop.host.hash(&mut hasher);
        hop.port.hash(&mut hasher);
        hop.user.hash(&mut hasher);
        hop.password.hash(&mut hasher);
        hop.key_path.hash(&mut hasher);
        hop.key_passphrase.hash(&mut hasher);
    }
    format!("{connection_id}:{:016x}", hasher.finish())
}

async fn get_cached_exec_session(key: &str) -> Option<Arc<SshChainSession>> {
    let mut guard = exec_session_cache().lock().await;
    let now = Instant::now();
    guard.retain(|_, entry| !entry.session.is_closed() && now.duration_since(entry.last_used) < EXEC_SESSION_IDLE_TTL);
    if let Some(entry) = guard.get_mut(key) {
        entry.last_used = now;
        return Some(entry.session.clone());
    }
    None
}

async fn put_cached_exec_session(key: String, session: Arc<SshChainSession>) {
    let mut guard = exec_session_cache().lock().await;
    let now = Instant::now();
    guard.retain(|_, entry| !entry.session.is_closed() && now.duration_since(entry.last_used) < EXEC_SESSION_IDLE_TTL);
    if guard.len() >= EXEC_SESSION_CACHE_LIMIT && !guard.contains_key(&key) {
        if let Some(oldest_key) = guard.iter().min_by_key(|(_, entry)| entry.last_used).map(|(k, _)| k.clone()) {
            if let Some(evicted) = guard.remove(&oldest_key) {
                tokio::spawn(async move {
                    evicted.session.disconnect().await;
                });
            }
        }
    }
    guard.insert(key, CachedExecSession { session, last_used: now });
}

async fn evict_cached_exec_session(key: &str, target: &Arc<SshChainSession>) {
    let mut guard = exec_session_cache().lock().await;
    if let Some(existing) = guard.get(key) {
        if Arc::ptr_eq(&existing.session, target) {
            let removed = guard.remove(key);
            drop(guard);
            if let Some(entry) = removed {
                tokio::spawn(async move {
                    entry.session.disconnect().await;
                });
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshExecResult {
    pub exit_code: Option<u32>,
    pub stdout: String,
    pub stderr: String,
}

/// Run a non-interactive remote command over SSH (no PTY), reusing a cached SSH session per host/hop-chain.
pub async fn exec_command(
    config: &ConnectionConfig,
    command: &str,
    timeout: Duration,
) -> Result<SshExecResult, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("SSH exec command is required".to_string());
    }
    let hops = ssh_hop_chain(config)?;
    let cache_key = hop_chain_cache_key(&config.id, &hops);

    let (session, channel) = if let Some(cached) = get_cached_exec_session(&cache_key).await {
        match cached.target.channel_open_session().await {
            Ok(ch) => (cached, ch),
            Err(_) => {
                evict_cached_exec_session(&cache_key, &cached).await;
                let fresh = Arc::new(connect_ssh_chain(&hops).await?);
                let ch = fresh
                    .target
                    .channel_open_session()
                    .await
                    .map_err(|error| format!("SSH exec channel open failed: {error}"))?;
                put_cached_exec_session(cache_key.clone(), fresh.clone()).await;
                (fresh, ch)
            }
        }
    } else {
        let fresh = Arc::new(connect_ssh_chain(&hops).await?);
        let ch = fresh
            .target
            .channel_open_session()
            .await
            .map_err(|error| format!("SSH exec channel open failed: {error}"))?;
        put_cached_exec_session(cache_key.clone(), fresh.clone()).await;
        (fresh, ch)
    };

    if let Err(error) = channel.exec(true, command).await {
        evict_cached_exec_session(&cache_key, &session).await;
        return Err(format!("SSH exec request failed: {error}"));
    }
    let _ = channel.eof().await;

    let result = match tokio::time::timeout(timeout, collect_channel_output(channel)).await {
        Ok(Ok(res)) => res,
        Ok(Err(err)) => {
            if session.is_closed() {
                evict_cached_exec_session(&cache_key, &session).await;
            }
            return Err(err);
        }
        Err(_) => {
            if session.is_closed() {
                evict_cached_exec_session(&cache_key, &session).await;
            }
            return Err(format!("SSH exec timed out after {}s", timeout.as_secs()));
        }
    };

    Ok(result)
}

async fn collect_channel_output<S>(mut channel: russh::Channel<S>) -> Result<SshExecResult, String>
where
    S: From<(russh::ChannelId, ChannelMsg)> + Send + Sync + 'static,
{
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut exit_code = None;
    loop {
        match channel.wait().await {
            Some(ChannelMsg::Data { ref data }) => stdout.extend_from_slice(data),
            Some(ChannelMsg::ExtendedData { ref data, .. }) => stderr.extend_from_slice(data),
            Some(ChannelMsg::ExitStatus { exit_status }) => exit_code = Some(exit_status),
            Some(ChannelMsg::ExitSignal { error_message, .. }) => {
                return Err(format!(
                    "SSH remote command killed by signal: {}",
                    if error_message.is_empty() { "unknown" } else { error_message.as_str() }
                ));
            }
            // OpenSSH sends Eof before ExitStatus and Close; keep draining until Close so exit_code is captured.
            Some(ChannelMsg::Eof) => {}
            Some(ChannelMsg::Close) | None => break,
            _ => {}
        }
    }
    Ok(SshExecResult {
        exit_code,
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
    pub ports: String,
    pub created_at: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerListOptions {
    #[serde(default = "default_true")]
    pub all: bool,
}

impl Default for DockerListOptions {
    fn default() -> Self {
        Self { all: true }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerLogsOptions {
    pub container: String,
    pub tail: Option<u32>,
    #[serde(default)]
    pub timestamps: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerLogsResult {
    pub container: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DockerContainerAction {
    Start,
    Stop,
    Restart,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerContainerActionRequest {
    pub container: String,
    pub action: DockerContainerAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DockerContainerActionResult {
    pub container: String,
    pub action: String,
    pub message: String,
}

pub async fn list_containers(
    config: &ConnectionConfig,
    options: DockerListOptions,
) -> Result<Vec<DockerContainerInfo>, String> {
    let timeout = Duration::from_secs(config.effective_query_timeout_secs().clamp(5, 120));
    // One JSON object per line. Avoid shell metacharacters.
    let command = if options.all {
        "docker ps -a --no-trunc --format '{{json .}}'"
    } else {
        "docker ps --no-trunc --format '{{json .}}'"
    };
    let result = exec_command(config, command, timeout).await?;
    ensure_success(&result, "docker ps")?;
    parse_docker_ps_json_lines(&result.stdout)
}

pub async fn container_logs(config: &ConnectionConfig, options: DockerLogsOptions) -> Result<DockerLogsResult, String> {
    let container = validate_container_ref(&options.container)?;
    let tail = options.tail.unwrap_or(200).clamp(1, 5000);
    let timestamps = if options.timestamps { " --timestamps" } else { "" };
    let command = format!("docker logs --tail {tail}{timestamps} {container} 2>&1");
    let timeout = Duration::from_secs(config.effective_query_timeout_secs().clamp(5, 120));
    let result = exec_command(config, &command, timeout).await?;
    ensure_success(&result, "docker logs")?;
    let content = if !result.stdout.is_empty() { result.stdout } else { result.stderr };
    Ok(DockerLogsResult { container: options.container, content })
}

pub async fn container_action(
    config: &ConnectionConfig,
    request: DockerContainerActionRequest,
) -> Result<DockerContainerActionResult, String> {
    let container = validate_container_ref(&request.container)?;
    let action = match request.action {
        DockerContainerAction::Start => "start",
        DockerContainerAction::Stop => "stop",
        DockerContainerAction::Restart => "restart",
    };
    let command = format!("docker {action} {container}");
    let timeout = Duration::from_secs(config.effective_query_timeout_secs().clamp(5, 120));
    let result = exec_command(config, &command, timeout).await?;
    ensure_success(&result, &format!("docker {action}"))?;
    Ok(DockerContainerActionResult {
        container: request.container,
        action: action.to_string(),
        message: combine_output(&result).trim().to_string(),
    })
}

fn ensure_success(result: &SshExecResult, label: &str) -> Result<(), String> {
    match result.exit_code {
        Some(0) => Ok(()),
        // Some SSH daemons close exec channels without sending ExitStatus; accept clean stdout-only output.
        None if !result.stdout.trim().is_empty() && result.stderr.trim().is_empty() => Ok(()),
        other => Err(format!("{label} failed (exit={other:?}): {}", truncate(&combine_output(result), 300))),
    }
}

fn combine_output(result: &SshExecResult) -> String {
    let mut parts = Vec::new();
    if !result.stderr.trim().is_empty() {
        parts.push(result.stderr.trim().to_string());
    }
    if !result.stdout.trim().is_empty() {
        parts.push(result.stdout.trim().to_string());
    }
    if parts.is_empty() {
        "no output".to_string()
    } else {
        parts.join(" | ")
    }
}

fn validate_container_ref(value: &str) -> Result<String, String> {
    let name = value.trim();
    if name.is_empty() {
        return Err("Docker container name/id is required".to_string());
    }
    if name.len() > 128 {
        return Err("Docker container name/id is too long".to_string());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':')) {
        return Err(format!("Invalid Docker container name/id (allowed: A-Za-z0-9_.:-): {name}"));
    }
    Ok(name.to_string())
}

fn parse_docker_ps_json_lines(stdout: &str) -> Result<Vec<DockerContainerInfo>, String> {
    let mut containers = Vec::new();
    for (index, line) in stdout.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
            format!("Failed to parse docker ps JSON at line {}: {error}; body={}", index + 1, truncate(line, 200))
        })?;
        containers.push(DockerContainerInfo {
            id: string_field(&value, &["ID", "Id", "id"]),
            name: first_name(&value),
            image: string_field(&value, &["Image", "image"]),
            status: string_field(&value, &["Status", "status"]),
            state: string_field(&value, &["State", "state"]),
            ports: string_field(&value, &["Ports", "ports"]),
            created_at: string_field(&value, &["CreatedAt", "Created", "created_at"]),
            command: string_field(&value, &["Command", "command"]),
        });
    }
    Ok(containers)
}

fn first_name(value: &serde_json::Value) -> String {
    let raw = string_field(value, &["Names", "Name", "names", "name"]);
    raw.split(',').next().unwrap_or("").trim().trim_start_matches('/').to_string()
}

fn string_field(value: &serde_json::Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(|v| v.as_str()) {
            return text.to_string();
        }
    }
    String::new()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SshHostStats {
    pub hostname: String,
    pub cpu_percent: Option<f64>,
    pub mem_used_mb: Option<u64>,
    pub mem_total_mb: Option<u64>,
    pub mem_percent: Option<f64>,
    pub disk_used_gb: Option<f64>,
    pub disk_total_gb: Option<f64>,
    pub disk_percent: Option<f64>,
    pub disk_mount: String,
    pub load_avg: Option<String>,
    pub uptime_secs: Option<u64>,
}

const HOST_STATS_SCRIPT: &str = r#"sh -c '
printf "HOST=%s\n" "$(hostname 2>/dev/null || uname -n)"
if [ -r /proc/stat ]; then
  read _ u1 n1 s1 i1 w1 q1 sq1 st1 _ < /proc/stat
  sleep 0.2 2>/dev/null || sleep 1
  read _ u2 n2 s2 i2 w2 q2 sq2 st2 _ < /proc/stat
  t1=$((u1+n1+s1+i1+w1+q1+sq1+st1))
  t2=$((u2+n2+s2+i2+w2+q2+sq2+st2))
  id1=$((i1+w1)); id2=$((i2+w2))
  printf "CPU_DELTA=%s %s\n" "$((t2-t1))" "$((id2-id1))"
fi
if [ -r /proc/meminfo ]; then
  awk "/^MemTotal:|^MemAvailable:|^MemFree:|^Buffers:|^Cached:/ {print \"MEM_\" \$1 \"=\" \$2}" /proc/meminfo
fi
if [ -r /proc/loadavg ]; then
  read l1 l5 l15 _ < /proc/loadavg
  printf "LOAD=%s %s %s\n" "$l1" "$l5" "$l15"
fi
if [ -r /proc/uptime ]; then
  read up _ < /proc/uptime
  printf "UPTIME=%s\n" "$up"
fi
df -Pk / 2>/dev/null | awk "NR==2 {print \"DISK=\" \$2 \" \" \$3 \" \" \$5 \" \" \$6}"
'"#;

pub async fn collect_host_stats(config: &ConnectionConfig) -> Result<SshHostStats, String> {
    let timeout = Duration::from_secs(config.effective_query_timeout_secs().clamp(5, 30));
    let result = exec_command(config, HOST_STATS_SCRIPT, timeout).await?;
    ensure_success(&result, "host stats")?;
    parse_host_stats_output(&result.stdout)
}

fn parse_host_stats_output(stdout: &str) -> Result<SshHostStats, String> {
    let mut hostname = String::new();
    let mut cpu_percent: Option<f64> = None;
    let mut mem_total_kb: Option<u64> = None;
    let mut mem_available_kb: Option<u64> = None;
    let mut mem_free_kb: Option<u64> = None;
    let mut mem_buffers_kb: Option<u64> = None;
    let mut mem_cached_kb: Option<u64> = None;
    let mut disk_used_gb: Option<f64> = None;
    let mut disk_total_gb: Option<f64> = None;
    let mut disk_percent: Option<f64> = None;
    let mut disk_mount = "/".to_string();
    let mut load_avg: Option<String> = None;
    let mut uptime_secs: Option<u64> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key {
            "HOST" => hostname = value.to_string(),
            "CPU_DELTA" => {
                let mut parts = value.split_whitespace();
                if let (Some(total_s), Some(idle_s)) = (parts.next(), parts.next()) {
                    if let (Ok(total), Ok(idle)) = (total_s.parse::<f64>(), idle_s.parse::<f64>()) {
                        if total > 0.0 {
                            let busy = ((total - idle) / total * 100.0).clamp(0.0, 100.0);
                            cpu_percent = Some((busy * 10.0).round() / 10.0);
                        }
                    }
                }
            }
            "MEM_MemTotal:" => mem_total_kb = value.parse::<u64>().ok(),
            "MEM_MemAvailable:" => mem_available_kb = value.parse::<u64>().ok(),
            "MEM_MemFree:" => mem_free_kb = value.parse::<u64>().ok(),
            "MEM_Buffers:" => mem_buffers_kb = value.parse::<u64>().ok(),
            "MEM_Cached:" => mem_cached_kb = value.parse::<u64>().ok(),
            "LOAD" if !value.is_empty() => load_avg = Some(value.to_string()),
            "UPTIME" => {
                if let Ok(seconds) = value.parse::<f64>() {
                    if seconds >= 0.0 {
                        uptime_secs = Some(seconds.floor() as u64);
                    }
                }
            }
            "DISK" => {
                let mut parts = value.split_whitespace();
                if let (Some(total_s), Some(used_s), Some(pct_s), Some(mount)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                {
                    if let (Ok(total_kb), Ok(used_kb)) = (total_s.parse::<f64>(), used_s.parse::<f64>()) {
                        if total_kb > 0.0 {
                            let total_gb = total_kb / (1024.0 * 1024.0);
                            let used_gb = used_kb / (1024.0 * 1024.0);
                            disk_total_gb = Some((total_gb * 10.0).round() / 10.0);
                            disk_used_gb = Some((used_gb * 10.0).round() / 10.0);
                            let parsed_pct = pct_s
                                .trim_end_matches('%')
                                .parse::<f64>()
                                .ok()
                                .unwrap_or_else(|| (used_kb / total_kb * 100.0).clamp(0.0, 100.0));
                            disk_percent = Some((parsed_pct * 10.0).round() / 10.0);
                            disk_mount = mount.to_string();
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let (mem_used_mb, mem_total_mb, mem_percent) = if let Some(total_kb) = mem_total_kb.filter(|v| *v > 0) {
        let avail_kb = mem_available_kb.unwrap_or_else(|| {
            mem_free_kb
                .unwrap_or(0)
                .saturating_add(mem_buffers_kb.unwrap_or(0))
                .saturating_add(mem_cached_kb.unwrap_or(0))
        });
        let used_kb = total_kb.saturating_sub(avail_kb.min(total_kb));
        let pct = ((used_kb as f64 / total_kb as f64) * 100.0).clamp(0.0, 100.0);
        (Some(used_kb / 1024), Some(total_kb / 1024), Some((pct * 10.0).round() / 10.0))
    } else {
        (None, None, None)
    };

    if hostname.is_empty() && cpu_percent.is_none() && mem_total_mb.is_none() && disk_total_gb.is_none() {
        return Err("Host stats output was empty or unrecognized".to_string());
    }

    Ok(SshHostStats {
        hostname,
        cpu_percent,
        mem_used_mb,
        mem_total_mb,
        mem_percent,
        disk_used_gb,
        disk_total_gb,
        disk_percent,
        disk_mount,
        load_avg,
        uptime_secs,
    })
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let clipped: String = text.chars().take(max_chars).collect();
    format!("{clipped}...")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SshHostProcessInfo {
    pub pid: u32,
    pub user: String,
    pub cpu_percent: f64,
    pub mem_percent: f64,
    pub rss_mb: f64,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SshListeningPortInfo {
    pub proto: String,
    pub local_addr: String,
    pub process: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SshHostInspection {
    pub processes: Vec<SshHostProcessInfo>,
    pub ports: Vec<SshListeningPortInfo>,
}

const HOST_INSPECTION_SCRIPT: &str = r#"sh -c '
printf "===PROCS===\n"
if ps -eo pid=,user=,pcpu=,pmem=,rss=,args= --sort=-pcpu >/dev/null 2>&1; then
  ps -eo pid=,user=,pcpu=,pmem=,rss=,args= --sort=-pcpu 2>/dev/null | head -n 14
else
  ps -eo pid,user,pcpu,pmem,rss,comm 2>/dev/null | tail -n +2 | head -n 14
fi
printf "===PORTS===\n"
if command -v ss >/dev/null 2>&1; then
  ss -lntupH 2>/dev/null || ss -lntup 2>/dev/null | tail -n +2
elif command -v netstat >/dev/null 2>&1; then
  netstat -lntup 2>/dev/null | tail -n +3
fi | head -n 40
'"#;

pub async fn collect_host_inspection(config: &ConnectionConfig) -> Result<SshHostInspection, String> {
    let timeout = Duration::from_secs(config.effective_query_timeout_secs().clamp(5, 30));
    let result = exec_command(config, HOST_INSPECTION_SCRIPT, timeout).await?;
    ensure_success(&result, "host inspection")?;
    parse_host_inspection_output(&result.stdout)
}

fn parse_host_inspection_output(stdout: &str) -> Result<SshHostInspection, String> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Section {
        None,
        Procs,
        Ports,
    }

    let mut section = Section::None;
    let mut saw_marker = false;
    let mut processes = Vec::new();
    let mut ports = Vec::new();

    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "===PROCS===" {
            section = Section::Procs;
            saw_marker = true;
            continue;
        }
        if line == "===PORTS===" {
            section = Section::Ports;
            saw_marker = true;
            continue;
        }
        match section {
            Section::Procs => {
                if processes.len() < 10 {
                    if let Some(proc_info) = parse_ps_line(line) {
                        if !proc_info.command.starts_with("ps -eo ") {
                            processes.push(proc_info);
                        }
                    }
                }
            }
            Section::Ports => {
                if ports.len() < 40 {
                    if let Some(port_info) = parse_listening_port_line(line) {
                        ports.push(port_info);
                    }
                }
            }
            Section::None => {}
        }
    }

    if !saw_marker && processes.is_empty() && ports.is_empty() {
        return Err("Host inspection output was empty or unrecognized".to_string());
    }

    Ok(SshHostInspection { processes, ports })
}

fn parse_ps_line(line: &str) -> Option<SshHostProcessInfo> {
    let mut iter = line.split_whitespace();
    let pid = iter.next()?.parse::<u32>().ok()?;
    let user = iter.next()?.to_string();
    let cpu_percent = iter.next()?.parse::<f64>().ok()?;
    let mem_percent = iter.next()?.parse::<f64>().ok()?;
    let rss_kb = iter.next()?.parse::<f64>().ok()?;
    let rest: Vec<&str> = iter.collect();
    if rest.is_empty() {
        return None;
    }
    let rss_mb = ((rss_kb / 1024.0) * 10.0).round() / 10.0;
    let command = truncate(&rest.join(" "), 160);
    Some(SshHostProcessInfo {
        pid,
        user,
        cpu_percent: (cpu_percent * 10.0).round() / 10.0,
        mem_percent: (mem_percent * 10.0).round() / 10.0,
        rss_mb,
        command,
    })
}

fn parse_listening_port_line(line: &str) -> Option<SshListeningPortInfo> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }
    let proto = parts[0].to_string();
    if proto.eq_ignore_ascii_case("Netid") || proto.eq_ignore_ascii_case("Proto") {
        return None;
    }
    let is_netstat = parts[1].chars().all(|c| c.is_ascii_digit());
    if is_netstat {
        let local_addr = parts[3].to_string();
        let process_raw = if parts.len() >= 7 && parts[5].eq_ignore_ascii_case("LISTEN") {
            parts[6..].join(" ")
        } else if parts.len() >= 6 && !parts[5].eq_ignore_ascii_case("LISTEN") {
            parts[5..].join(" ")
        } else {
            String::new()
        };
        let process = if process_raw == "-" { String::new() } else { process_raw };
        return Some(SshListeningPortInfo { proto, local_addr, process });
    }
    let local_addr = parts[4].to_string();
    let process_raw = if parts.len() >= 7 { parts[6..].join(" ") } else { String::new() };
    let process = clean_ss_process(&process_raw);
    Some(SshListeningPortInfo { proto, local_addr, process })
}

fn clean_ss_process(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(after_quote) = trimmed.split('"').nth(1) {
        let pid = trimmed.split("pid=").nth(1).and_then(|rest| {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                None
            } else {
                Some(digits)
            }
        });
        return match pid {
            Some(pid) => format!("{after_quote} (pid={pid})"),
            None => after_quote.to_string(),
        };
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_container_refs() {
        assert_eq!(validate_container_ref("nginx").unwrap(), "nginx");
        assert_eq!(validate_container_ref("my_app-1.2").unwrap(), "my_app-1.2");
        assert!(validate_container_ref("bad;rm").is_err());
        assert!(validate_container_ref("a b").is_err());
        assert!(validate_container_ref("").is_err());
    }

    #[test]
    fn parses_docker_ps_json_lines() {
        let stdout = r#"
{"ID":"abc123","Names":"nginx","Image":"nginx:latest","Status":"Up 2 hours","State":"running","Ports":"80/tcp","CreatedAt":"2026-07-01","Command":"\"nginx -g\""}
{"ID":"def456","Names":"/redis","Image":"redis:7","Status":"Exited (0) 1 day ago","State":"exited","Ports":"","CreatedAt":"2026-07-02","Command":"\"redis-server\""}
"#;
        let list = parse_docker_ps_json_lines(stdout).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "nginx");
        assert_eq!(list[0].state, "running");
        assert_eq!(list[1].name, "redis");
        assert_eq!(list[1].id, "def456");
    }

    #[test]
    fn parses_linux_host_stats_output() {
        let stdout = r#"
HOST=prod-app-01
CPU_DELTA=200 150
MEM_MemTotal:=16384000
MEM_MemAvailable:=8192000
LOAD=0.45 0.62 0.58
UPTIME=93784.12
DISK=104857600 41943040 40% /
"#;
        let stats = parse_host_stats_output(stdout).unwrap();
        assert_eq!(stats.hostname, "prod-app-01");
        assert_eq!(stats.cpu_percent, Some(25.0));
        assert_eq!(stats.mem_total_mb, Some(16000));
        assert_eq!(stats.mem_used_mb, Some(8000));
        assert_eq!(stats.mem_percent, Some(50.0));
        assert_eq!(stats.disk_total_gb, Some(100.0));
        assert_eq!(stats.disk_used_gb, Some(40.0));
        assert_eq!(stats.disk_percent, Some(40.0));
        assert_eq!(stats.disk_mount, "/");
        assert_eq!(stats.load_avg.as_deref(), Some("0.45 0.62 0.58"));
        assert_eq!(stats.uptime_secs, Some(93784));
    }

    #[test]
    fn rejects_empty_host_stats_output() {
        assert!(parse_host_stats_output("").is_err());
    }

    #[test]
    fn parses_host_inspection_ss_output() {
        let stdout = r#"
===PROCS===
  1024 root      12.5  3.4 204800 java -Xmx2g -jar app.jar
  2048 postgres   4.2  1.2  51200 postgres: writer process
  9999 root       0.1  0.0   2048 ps -eo pid=,user=,pcpu=,pmem=,rss=,args= --sort=-pcpu
===PORTS===
tcp   LISTEN 0      128          0.0.0.0:22         0.0.0.0:*    users:(("sshd",pid=812,fd=3))
tcp   LISTEN 0      4096               *:8080             *:*    users:(("java",pid=1024,fd=45))
udp   UNCONN 0      0       127.0.0.53%lo:53        0.0.0.0:*
"#;
        let inspection = parse_host_inspection_output(stdout).unwrap();
        assert_eq!(inspection.processes.len(), 2);
        assert_eq!(inspection.processes[0].pid, 1024);
        assert_eq!(inspection.processes[0].user, "root");
        assert_eq!(inspection.processes[0].cpu_percent, 12.5);
        assert_eq!(inspection.processes[0].rss_mb, 200.0);
        assert_eq!(inspection.processes[0].command, "java -Xmx2g -jar app.jar");

        assert_eq!(inspection.ports.len(), 3);
        assert_eq!(inspection.ports[0].proto, "tcp");
        assert_eq!(inspection.ports[0].local_addr, "0.0.0.0:22");
        assert_eq!(inspection.ports[0].process, "sshd (pid=812)");
        assert_eq!(inspection.ports[1].local_addr, "*:8080");
        assert_eq!(inspection.ports[1].process, "java (pid=1024)");
        assert_eq!(inspection.ports[2].process, "");
    }

    #[test]
    fn parses_host_inspection_netstat_fallback() {
        let stdout = r#"
===PROCS===
===PORTS===
tcp        0      0 0.0.0.0:3306            0.0.0.0:*               LISTEN      1520/mysqld
udp        0      0 0.0.0.0:68              0.0.0.0:*                           512/dhclient
tcp6       0      0 :::80                   :::*                    LISTEN      -
"#;
        let inspection = parse_host_inspection_output(stdout).unwrap();
        assert_eq!(inspection.ports.len(), 3);
        assert_eq!(inspection.ports[0].local_addr, "0.0.0.0:3306");
        assert_eq!(inspection.ports[0].process, "1520/mysqld");
        assert_eq!(inspection.ports[1].proto, "udp");
        assert_eq!(inspection.ports[1].process, "512/dhclient");
        assert_eq!(inspection.ports[2].process, "");
    }

    #[test]
    fn rejects_empty_host_inspection_output() {
        assert!(parse_host_inspection_output("").is_err());
    }

    #[test]
    fn ensure_success_handles_missing_exit_code_with_clean_stdout() {
        let clean_none = SshExecResult { exit_code: None, stdout: "HOST=node80\n".to_string(), stderr: String::new() };
        assert!(ensure_success(&clean_none, "host stats").is_ok());

        let err_none =
            SshExecResult { exit_code: None, stdout: String::new(), stderr: "permission denied".to_string() };
        assert!(ensure_success(&err_none, "host stats").is_err());

        let nonzero = SshExecResult { exit_code: Some(1), stdout: "x".repeat(500), stderr: String::new() };
        let msg = ensure_success(&nonzero, "docker logs").unwrap_err();
        assert!(msg.len() < 360);
    }
}
