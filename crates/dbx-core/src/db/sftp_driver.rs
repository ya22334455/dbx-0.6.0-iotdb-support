use std::collections::{HashMap, VecDeque};
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::FileType;
use serde::{Deserialize, Serialize};
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::models::connection::ConnectionConfig;

use super::ftp_driver::{join_remote_path, normalize_remote_path};
use super::ssh_tunnel::{connect_ssh_chain, effective_hop_timeout, ssh_hop_chain, SshChainSession};

const DEFAULT_READ_LIMIT: usize = 20 * 1024 * 1024;
const MAX_LOG_READ_BYTES: usize = 1024 * 1024;
const MAX_LOG_TAIL_LINES: usize = 5000;
const MAX_SEARCH_DEPTH: u32 = 20;
const MAX_SEARCH_RESULTS: usize = 1000;
const TRANSFER_CHUNK_SIZE: usize = 128 * 1024;
const TRANSFER_PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const SFTP_TRANSFER_CANCELLED: &str = "SFTP transfer cancelled";

type SharedSftpSlot = Arc<Mutex<Option<CachedSftpSession>>>;

struct CachedSftpSession {
    ssh: SshChainSession,
    sftp: SftpSession,
}

#[derive(Clone, Default)]
pub struct SftpSessionManager {
    sessions: Arc<Mutex<HashMap<String, SharedSftpSlot>>>,
}

impl SftpSessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn list(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        options: SftpListOptions,
    ) -> Result<Vec<SftpEntry>, String> {
        let path = normalize_remote_path(&options.path);
        self.with_session(connection_id, config, |sftp| Box::pin(list_entries(sftp, path))).await
    }

    pub async fn read_file(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        options: SftpReadFileOptions,
    ) -> Result<SftpFileContent, String> {
        let path = required_file_path(&options.path)?;
        let max_bytes = options.max_bytes.unwrap_or(DEFAULT_READ_LIMIT).clamp(1, DEFAULT_READ_LIMIT);
        self.with_session(connection_id, config, |sftp| Box::pin(read_file_content(sftp, path, max_bytes))).await
    }

    pub async fn read_log(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        options: SftpReadLogOptions,
    ) -> Result<SftpLogContent, String> {
        let path = required_file_path(&options.path)?;
        validate_log_read_options(&options.mode, options.max_bytes)?;
        self.with_session(connection_id, config, |sftp| {
            Box::pin(read_log_content(sftp, path, options.mode, options.max_bytes))
        })
        .await
    }

    pub async fn search(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        options: SftpSearchOptions,
        cancel_token: CancellationToken,
    ) -> Result<SftpSearchResult, String> {
        let options = validate_search_options(options)?;
        self.with_session(connection_id, config, move |sftp| Box::pin(search_entries(sftp, options, cancel_token)))
            .await
    }

    pub async fn write_file(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpWriteFileRequest,
    ) -> Result<(), String> {
        let path = required_file_path(&request.path)?;
        let data = decode_file_content(&request.content_base64)?;
        self.with_session(connection_id, config, |sftp| Box::pin(write_file_content(sftp, path, data))).await
    }

    pub async fn delete_path(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpDeleteRequest,
    ) -> Result<(), String> {
        let path = required_non_root_path(&request.path)?;
        self.with_session(connection_id, config, |sftp| {
            Box::pin(async move {
                if request.directory {
                    sftp.remove_dir(path).await.map_err(|e| format!("SFTP delete directory failed: {e}"))
                } else {
                    sftp.remove_file(path).await.map_err(|e| format!("SFTP delete file failed: {e}"))
                }
            })
        })
        .await
    }

    pub async fn create_dir(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpPathRequest,
    ) -> Result<(), String> {
        let path = required_non_root_path(&request.path)?;
        self.with_session(connection_id, config, |sftp| {
            Box::pin(
                async move { sftp.create_dir(path).await.map_err(|e| format!("SFTP create directory failed: {e}")) },
            )
        })
        .await
    }

    pub async fn rename_path(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpRenameRequest,
    ) -> Result<(), String> {
        let from_path = required_non_root_path(&request.from_path)?;
        let to_path = required_non_root_path(&request.to_path)?;
        self.with_session(connection_id, config, |sftp| {
            Box::pin(
                async move { sftp.rename(from_path, to_path).await.map_err(|e| format!("SFTP rename failed: {e}")) },
            )
        })
        .await
    }

    pub async fn download_file<F>(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpTransferRequest,
        cancel_token: CancellationToken,
        mut on_progress: F,
    ) -> Result<SftpTransferSummary, String>
    where
        F: FnMut(SftpTransferProgress) + Send,
    {
        let remote_path = required_file_path(&request.remote_path);
        let local_path = required_local_path(&request.local_path);
        if let Err(error) = remote_path.as_ref().and(local_path.as_ref()).map(|_| ()) {
            let error = error.clone();
            let ctx = TransferContext::new(connection_id, &request, SftpTransferDirection::Download);
            ctx.emit(&mut on_progress, 0, None, SftpTransferStatus::Error, Some(error.clone()));
            return Err(error);
        }
        let remote_path = remote_path?;
        let local_path = local_path?;
        let ctx = TransferContext::new(connection_id, &request, SftpTransferDirection::Download);

        let slot = self.slot(connection_id).await;
        let mut guard = slot.lock().await;
        let result = match ensure_cached_session(&mut guard, config).await {
            Ok(cached) => {
                download_file_content(&cached.sftp, &ctx, remote_path, local_path, &cancel_token, &mut on_progress)
                    .await
            }
            Err(error) => Err(error),
        };
        if result.is_err() {
            let cached = guard.take();
            drop(guard);
            close_cached_sftp(cached).await;
        }
        result
    }

    pub async fn upload_file<F>(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        request: SftpTransferRequest,
        cancel_token: CancellationToken,
        mut on_progress: F,
    ) -> Result<SftpTransferSummary, String>
    where
        F: FnMut(SftpTransferProgress) + Send,
    {
        let remote_path = required_file_path(&request.remote_path);
        let local_path = required_local_path(&request.local_path);
        if let Err(error) = remote_path.as_ref().and(local_path.as_ref()).map(|_| ()) {
            let error = error.clone();
            let ctx = TransferContext::new(connection_id, &request, SftpTransferDirection::Upload);
            ctx.emit(&mut on_progress, 0, None, SftpTransferStatus::Error, Some(error.clone()));
            return Err(error);
        }
        let remote_path = remote_path?;
        let local_path = local_path?;
        let ctx = TransferContext::new(connection_id, &request, SftpTransferDirection::Upload);

        let slot = self.slot(connection_id).await;
        let mut guard = slot.lock().await;
        let result = match ensure_cached_session(&mut guard, config).await {
            Ok(cached) => {
                upload_file_content(&cached.sftp, &ctx, remote_path, local_path, &cancel_token, &mut on_progress).await
            }
            Err(error) => Err(error),
        };
        if result.is_err() {
            let cached = guard.take();
            drop(guard);
            close_cached_sftp(cached).await;
        }
        result
    }

    pub async fn close(&self, connection_id: &str) -> bool {
        let slot = self.sessions.lock().await.remove(connection_id);
        let Some(slot) = slot else {
            return false;
        };
        let cached = slot.lock().await.take();
        close_cached_sftp(cached).await;
        true
    }

    async fn with_session<T, F>(
        &self,
        connection_id: &str,
        config: &ConnectionConfig,
        operation: F,
    ) -> Result<T, String>
    where
        F: for<'a> FnOnce(
                &'a SftpSession,
            )
                -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>> + Send + 'a>>
            + Send,
        T: Send,
    {
        let slot = self.slot(connection_id).await;
        let mut guard = slot.lock().await;
        let result = match ensure_cached_session(&mut guard, config).await {
            Ok(cached) => operation(&cached.sftp).await,
            Err(error) => Err(error),
        };
        if result.is_err() {
            let cached = guard.take();
            drop(guard);
            close_cached_sftp(cached).await;
        }
        result
    }

    async fn slot(&self, connection_id: &str) -> SharedSftpSlot {
        let mut sessions = self.sessions.lock().await;
        sessions.entry(connection_id.to_string()).or_insert_with(|| Arc::new(Mutex::new(None))).clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SftpEntryKind {
    File,
    Directory,
    Symlink,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SftpEntry {
    pub name: String,
    pub path: String,
    pub kind: SftpEntryKind,
    pub size: Option<u64>,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpListOptions {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpReadFileOptions {
    pub path: String,
    pub max_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum SftpLogReadMode {
    Tail { lines: usize },
    Follow { offset: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpReadLogOptions {
    pub path: String,
    pub mode: SftpLogReadMode,
    pub max_bytes: usize,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SftpSearchKind {
    All,
    File,
    Directory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpSearchOptions {
    pub path: String,
    pub query: String,
    pub max_depth: u32,
    pub max_results: usize,
    pub kind: SftpSearchKind,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpSearchResult {
    pub entries: Vec<SftpEntry>,
    pub scanned_directories: usize,
    pub limit_reached: bool,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpWriteFileRequest {
    pub path: String,
    pub content_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpDeleteRequest {
    pub path: String,
    pub directory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpPathRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpRenameRequest {
    pub from_path: String,
    pub to_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpFileContent {
    pub path: String,
    pub content_base64: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpLogContent {
    pub path: String,
    pub content_base64: String,
    pub bytes: usize,
    pub start_offset: u64,
    pub next_offset: u64,
    pub file_size: u64,
    pub has_more: bool,
    pub reset: bool,
    pub truncated_start: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SftpTransferDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SftpTransferStatus {
    Started,
    Running,
    Done,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpTransferRequest {
    pub transfer_id: String,
    pub remote_path: String,
    pub local_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpTransferProgress {
    pub transfer_id: String,
    pub connection_id: String,
    pub direction: SftpTransferDirection,
    pub remote_path: String,
    pub local_path: String,
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
    pub status: SftpTransferStatus,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SftpTransferSummary {
    pub transfer_id: String,
    pub remote_path: String,
    pub local_path: String,
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
}

struct TransferContext<'a> {
    connection_id: &'a str,
    request: &'a SftpTransferRequest,
    direction: SftpTransferDirection,
}

impl<'a> TransferContext<'a> {
    fn new(connection_id: &'a str, request: &'a SftpTransferRequest, direction: SftpTransferDirection) -> Self {
        Self { connection_id, request, direction }
    }

    fn emit<F>(
        &self,
        on_progress: &mut F,
        bytes_transferred: u64,
        total_bytes: Option<u64>,
        status: SftpTransferStatus,
        error: Option<String>,
    ) where
        F: FnMut(SftpTransferProgress),
    {
        on_progress(SftpTransferProgress {
            transfer_id: self.request.transfer_id.clone(),
            connection_id: self.connection_id.to_string(),
            direction: self.direction.clone(),
            remote_path: self.request.remote_path.clone(),
            local_path: self.request.local_path.clone(),
            bytes_transferred,
            total_bytes,
            status,
            error,
        });
    }
}

pub async fn list(config: &ConnectionConfig, options: SftpListOptions) -> Result<Vec<SftpEntry>, String> {
    let path = normalize_remote_path(&options.path);
    let (ssh, sftp) = open_sftp(config).await?;
    let result = list_entries(&sftp, path).await;
    close_sftp(ssh, sftp).await;
    result
}

pub async fn read_file(config: &ConnectionConfig, options: SftpReadFileOptions) -> Result<SftpFileContent, String> {
    let path = required_file_path(&options.path)?;
    let max_bytes = options.max_bytes.unwrap_or(DEFAULT_READ_LIMIT).clamp(1, DEFAULT_READ_LIMIT);
    let (ssh, sftp) = open_sftp(config).await?;
    let result = read_file_content(&sftp, path, max_bytes).await;
    close_sftp(ssh, sftp).await;
    result
}

pub async fn write_file(config: &ConnectionConfig, request: SftpWriteFileRequest) -> Result<(), String> {
    let path = required_file_path(&request.path)?;
    let data = decode_file_content(&request.content_base64)?;
    let (ssh, sftp) = open_sftp(config).await?;
    let result = write_file_content(&sftp, path, data).await;
    close_sftp(ssh, sftp).await;
    result
}

pub async fn delete_path(config: &ConnectionConfig, request: SftpDeleteRequest) -> Result<(), String> {
    let path = required_non_root_path(&request.path)?;
    let (ssh, sftp) = open_sftp(config).await?;
    let result = if request.directory {
        sftp.remove_dir(path).await.map_err(|e| format!("SFTP delete directory failed: {e}"))
    } else {
        sftp.remove_file(path).await.map_err(|e| format!("SFTP delete file failed: {e}"))
    };
    close_sftp(ssh, sftp).await;
    result
}

pub async fn create_dir(config: &ConnectionConfig, request: SftpPathRequest) -> Result<(), String> {
    let path = required_non_root_path(&request.path)?;
    let (ssh, sftp) = open_sftp(config).await?;
    let result = sftp.create_dir(path).await.map_err(|e| format!("SFTP create directory failed: {e}"));
    close_sftp(ssh, sftp).await;
    result
}

pub async fn rename_path(config: &ConnectionConfig, request: SftpRenameRequest) -> Result<(), String> {
    let from_path = required_non_root_path(&request.from_path)?;
    let to_path = required_non_root_path(&request.to_path)?;
    let (ssh, sftp) = open_sftp(config).await?;
    let result = sftp.rename(from_path, to_path).await.map_err(|e| format!("SFTP rename failed: {e}"));
    close_sftp(ssh, sftp).await;
    result
}

pub fn child_path(parent: &str, name: &str) -> String {
    join_remote_path(parent, name)
}

async fn list_entries(sftp: &SftpSession, path: String) -> Result<Vec<SftpEntry>, String> {
    let mut entries = Vec::new();
    for entry in sftp.read_dir(path).await.map_err(|e| format!("SFTP list failed: {e}"))? {
        let metadata = entry.metadata();
        entries.push(SftpEntry {
            name: entry.file_name(),
            path: entry.path(),
            kind: sftp_entry_kind(entry.file_type()),
            size: metadata.size,
            modified: metadata.mtime.map(|value| value.to_string()),
        });
    }
    Ok(entries)
}

async fn search_entries(
    sftp: &SftpSession,
    options: SftpSearchOptions,
    cancel_token: CancellationToken,
) -> Result<SftpSearchResult, String> {
    let mut pending = VecDeque::from([(options.path.clone(), 0_u32)]);
    let mut entries = Vec::new();
    let mut scanned_directories = 0;
    let mut limit_reached = false;
    let mut cancelled = false;

    'search: while let Some((path, depth)) = pending.pop_front() {
        if cancel_token.is_cancelled() {
            cancelled = true;
            break;
        }

        let directory_entries = list_entries(sftp, path.clone())
            .await
            .map_err(|error| format!("SFTP search failed in '{path}': {error}"))?;
        scanned_directories += 1;

        for entry in directory_entries {
            if cancel_token.is_cancelled() {
                cancelled = true;
                break 'search;
            }
            if entry.name == "." || entry.name == ".." {
                continue;
            }
            if search_entry_matches(&entry, &options) {
                entries.push(entry.clone());
                if entries.len() >= options.max_results {
                    limit_reached = true;
                    break 'search;
                }
            }
            if entry.kind == SftpEntryKind::Directory && depth < options.max_depth {
                pending.push_back((entry.path, depth + 1));
            }
        }
    }

    Ok(SftpSearchResult { entries, scanned_directories, limit_reached, cancelled })
}

fn validate_search_options(mut options: SftpSearchOptions) -> Result<SftpSearchOptions, String> {
    options.path = normalize_remote_path(&options.path);
    options.query = options.query.trim().to_lowercase();
    if options.query.is_empty() {
        return Err("SFTP search query is required".to_string());
    }
    if options.max_depth > MAX_SEARCH_DEPTH {
        return Err(format!("SFTP search max_depth must be between 0 and {MAX_SEARCH_DEPTH}"));
    }
    if !(1..=MAX_SEARCH_RESULTS).contains(&options.max_results) {
        return Err(format!("SFTP search max_results must be between 1 and {MAX_SEARCH_RESULTS}"));
    }
    options.extension = options
        .extension
        .take()
        .map(|extension| extension.trim().trim_start_matches('.').to_lowercase())
        .filter(|extension| !extension.is_empty());
    if options.kind == SftpSearchKind::Directory && options.extension.is_some() {
        return Err("SFTP search extension cannot be used with the directory filter".to_string());
    }
    Ok(options)
}

fn search_entry_matches(entry: &SftpEntry, options: &SftpSearchOptions) -> bool {
    if !entry.name.to_lowercase().contains(&options.query) {
        return false;
    }
    let kind_matches = match options.kind {
        SftpSearchKind::All => true,
        SftpSearchKind::File => entry.kind == SftpEntryKind::File,
        SftpSearchKind::Directory => entry.kind == SftpEntryKind::Directory,
    };
    if !kind_matches {
        return false;
    }
    match options.extension.as_deref() {
        None => true,
        Some(extension) => {
            entry.kind == SftpEntryKind::File
                && entry.name.rsplit_once('.').is_some_and(|(_, value)| value.eq_ignore_ascii_case(extension))
        }
    }
}

async fn read_file_content(sftp: &SftpSession, path: String, max_bytes: usize) -> Result<SftpFileContent, String> {
    let file = sftp.open(path.clone()).await.map_err(|e| format!("SFTP read failed: {e}"))?;
    let mut reader = file.take((max_bytes + 1) as u64);
    let mut data = Vec::new();
    reader.read_to_end(&mut data).await.map_err(|e| format!("SFTP read failed: {e}"))?;
    if data.len() > max_bytes {
        return Err(format!("SFTP file is larger than {max_bytes} bytes"));
    }
    Ok(SftpFileContent {
        path,
        bytes: data.len(),
        content_base64: base64::engine::general_purpose::STANDARD.encode(data),
    })
}

async fn read_log_content(
    sftp: &SftpSession,
    path: String,
    mode: SftpLogReadMode,
    max_bytes: usize,
) -> Result<SftpLogContent, String> {
    let file_size = sftp
        .metadata(path.clone())
        .await
        .map_err(|error| format!("SFTP log metadata failed: {error}"))?
        .size
        .ok_or_else(|| format!("SFTP log size is unavailable: {path}"))?;

    match mode {
        SftpLogReadMode::Tail { lines } => {
            let window_start = file_size.saturating_sub(max_bytes as u64);
            let probe_start = window_start.saturating_sub(1);
            let probe_bytes = (file_size - probe_start) as usize;
            let data = read_file_range(sftp, &path, probe_start, probe_bytes).await?;
            let prefix_bytes = (window_start - probe_start) as usize;
            let previous_is_newline = prefix_bytes == 0 || data.first() == Some(&b'\n');
            let candidate = data.get(prefix_bytes..).unwrap_or_default();
            let (relative_start, truncated_start) =
                select_tail_start(candidate, lines, window_start == 0, previous_is_newline);
            let selected = candidate.get(relative_start..).unwrap_or_default();
            let start_offset = window_start + relative_start as u64;
            Ok(SftpLogContent {
                path,
                content_base64: base64::engine::general_purpose::STANDARD.encode(selected),
                bytes: selected.len(),
                start_offset,
                next_offset: file_size,
                file_size,
                has_more: false,
                reset: false,
                truncated_start,
            })
        }
        SftpLogReadMode::Follow { offset } => {
            let plan = plan_follow_read(file_size, offset, max_bytes);
            let data = read_file_range(sftp, &path, plan.start_offset, plan.requested_bytes).await?;
            let next_offset = plan.start_offset + data.len() as u64;
            Ok(SftpLogContent {
                path,
                content_base64: base64::engine::general_purpose::STANDARD.encode(&data),
                bytes: data.len(),
                start_offset: plan.start_offset,
                next_offset,
                file_size,
                has_more: next_offset < file_size,
                reset: plan.reset,
                truncated_start: false,
            })
        }
    }
}

async fn read_file_range(
    sftp: &SftpSession,
    path: &str,
    start_offset: u64,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    if max_bytes == 0 {
        return Ok(Vec::new());
    }
    let mut file = sftp.open(path.to_string()).await.map_err(|error| format!("SFTP log read failed: {error}"))?;
    if start_offset > 0 {
        file.seek(SeekFrom::Start(start_offset)).await.map_err(|error| format!("SFTP log seek failed: {error}"))?;
    }
    let mut data = Vec::with_capacity(max_bytes);
    file.take(max_bytes as u64)
        .read_to_end(&mut data)
        .await
        .map_err(|error| format!("SFTP log read failed: {error}"))?;
    Ok(data)
}

fn validate_log_read_options(mode: &SftpLogReadMode, max_bytes: usize) -> Result<(), String> {
    if !(1..=MAX_LOG_READ_BYTES).contains(&max_bytes) {
        return Err(format!("SFTP log max_bytes must be between 1 and {MAX_LOG_READ_BYTES}"));
    }
    if let SftpLogReadMode::Tail { lines } = mode {
        if !(1..=MAX_LOG_TAIL_LINES).contains(lines) {
            return Err(format!("SFTP log lines must be between 1 and {MAX_LOG_TAIL_LINES}"));
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct FollowReadPlan {
    start_offset: u64,
    requested_bytes: usize,
    reset: bool,
}

fn plan_follow_read(file_size: u64, offset: u64, max_bytes: usize) -> FollowReadPlan {
    let reset = file_size < offset;
    let start_offset = if reset { 0 } else { offset };
    let requested_bytes = file_size.saturating_sub(start_offset).min(max_bytes as u64) as usize;
    FollowReadPlan { start_offset, requested_bytes, reset }
}

fn select_tail_start(
    data: &[u8],
    lines: usize,
    starts_at_file_start: bool,
    previous_is_newline: bool,
) -> (usize, bool) {
    if data.is_empty() {
        return (0, !starts_at_file_start);
    }

    let mut line_starts = vec![0];
    for (index, byte) in data.iter().enumerate() {
        if *byte == b'\n' && index + 1 < data.len() {
            line_starts.push(index + 1);
        }
    }

    let has_requested_lines = line_starts.len() >= lines;
    let start = if has_requested_lines { line_starts[line_starts.len() - lines] } else { 0 };
    if start > 0 {
        return (start, false);
    }

    if starts_at_file_start || previous_is_newline {
        return (0, !starts_at_file_start && !has_requested_lines);
    }

    let first_complete_line = data.iter().position(|byte| *byte == b'\n').map_or(data.len(), |index| index + 1);
    (first_complete_line, true)
}

async fn write_file_content(sftp: &SftpSession, path: String, data: Vec<u8>) -> Result<(), String> {
    let mut file = sftp.create(path).await.map_err(|e| format!("SFTP write failed: {e}"))?;
    file.write_all(&data).await.map_err(|e| format!("SFTP write failed: {e}"))?;
    file.flush().await.map_err(|e| format!("SFTP write failed: {e}"))?;
    file.shutdown().await.map_err(|e| format!("SFTP write failed: {e}"))
}

async fn download_file_content<F>(
    sftp: &SftpSession,
    ctx: &TransferContext<'_>,
    remote_path: String,
    local_path: String,
    cancel_token: &CancellationToken,
    on_progress: &mut F,
) -> Result<SftpTransferSummary, String>
where
    F: FnMut(SftpTransferProgress),
{
    let total_bytes = match sftp.metadata(remote_path.clone()).await {
        Ok(metadata) => metadata.size,
        Err(error) => {
            let message = format!("SFTP download metadata failed: {error}");
            ctx.emit(on_progress, 0, None, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };
    let mut remote_file = match sftp.open(remote_path.clone()).await {
        Ok(file) => file,
        Err(error) => {
            let message = format!("SFTP download failed: {error}");
            ctx.emit(on_progress, 0, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };
    let mut local_file = match File::create(PathBuf::from(&local_path)).await {
        Ok(file) => file,
        Err(error) => {
            let message = format!("Local file create failed: {error}");
            ctx.emit(on_progress, 0, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };

    let bytes_transferred = transfer_chunks(
        &mut remote_file,
        &mut local_file,
        ctx,
        total_bytes,
        cancel_token,
        on_progress,
        "SFTP download failed",
        "Local file write failed",
        "Local file flush failed",
    )
    .await?;
    Ok(SftpTransferSummary {
        transfer_id: ctx.request.transfer_id.clone(),
        remote_path,
        local_path,
        bytes_transferred,
        total_bytes,
    })
}

async fn upload_file_content<F>(
    sftp: &SftpSession,
    ctx: &TransferContext<'_>,
    remote_path: String,
    local_path: String,
    cancel_token: &CancellationToken,
    on_progress: &mut F,
) -> Result<SftpTransferSummary, String>
where
    F: FnMut(SftpTransferProgress),
{
    let total_bytes = match tokio::fs::metadata(PathBuf::from(&local_path)).await {
        Ok(metadata) => Some(metadata.len()),
        Err(error) => {
            let message = format!("Local file metadata failed: {error}");
            ctx.emit(on_progress, 0, None, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };
    let mut local_file = match File::open(PathBuf::from(&local_path)).await {
        Ok(file) => file,
        Err(error) => {
            let message = format!("Local file open failed: {error}");
            ctx.emit(on_progress, 0, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };
    let mut remote_file = match sftp.create(remote_path.clone()).await {
        Ok(file) => file,
        Err(error) => {
            let message = format!("SFTP upload failed: {error}");
            ctx.emit(on_progress, 0, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
    };

    let bytes_transferred = transfer_chunks(
        &mut local_file,
        &mut remote_file,
        ctx,
        total_bytes,
        cancel_token,
        on_progress,
        "Local file read failed",
        "SFTP upload failed",
        "SFTP upload failed",
    )
    .await?;
    if let Err(error) = remote_file.shutdown().await {
        let message = format!("SFTP upload failed: {error}");
        ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
        return Err(message);
    }

    Ok(SftpTransferSummary {
        transfer_id: ctx.request.transfer_id.clone(),
        remote_path,
        local_path,
        bytes_transferred,
        total_bytes,
    })
}

async fn transfer_chunks<R, W, F>(
    reader: &mut R,
    writer: &mut W,
    ctx: &TransferContext<'_>,
    total_bytes: Option<u64>,
    cancel_token: &CancellationToken,
    on_progress: &mut F,
    read_error_label: &str,
    write_error_label: &str,
    flush_error_label: &str,
) -> Result<u64, String>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    F: FnMut(SftpTransferProgress),
{
    ctx.emit(on_progress, 0, total_bytes, SftpTransferStatus::Started, None);

    let mut bytes_transferred = 0_u64;
    let mut buffer = vec![0_u8; TRANSFER_CHUNK_SIZE];
    let mut last_emit = Instant::now();
    loop {
        if cancel_token.is_cancelled() {
            ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Cancelled, None);
            return Err(SFTP_TRANSFER_CANCELLED.to_string());
        }

        let read = match reader.read(&mut buffer).await {
            Ok(read) => read,
            Err(error) => {
                let message = format!("{read_error_label}: {error}");
                ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
                return Err(message);
            }
        };
        if read == 0 {
            break;
        }
        if let Err(error) = writer.write_all(&buffer[..read]).await {
            let message = format!("{write_error_label}: {error}");
            ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
            return Err(message);
        }
        bytes_transferred += read as u64;
        if should_emit_transfer_progress(&mut last_emit, bytes_transferred, total_bytes) {
            ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Running, None);
        }
    }

    if let Err(error) = writer.flush().await {
        let message = format!("{flush_error_label}: {error}");
        ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Error, Some(message.clone()));
        return Err(message);
    }

    ctx.emit(on_progress, bytes_transferred, total_bytes, SftpTransferStatus::Done, None);
    Ok(bytes_transferred)
}

async fn ensure_cached_session<'a>(
    cached: &'a mut Option<CachedSftpSession>,
    config: &ConnectionConfig,
) -> Result<&'a mut CachedSftpSession, String> {
    let is_stale = match cached.as_ref() {
        Some(session) => session.ssh.is_closed() || session.sftp.canonicalize(".").await.is_err(),
        None => false,
    };
    if is_stale {
        close_cached_sftp(cached.take()).await;
    }
    if cached.is_none() {
        *cached = Some(open_cached_sftp(config).await?);
    }
    match cached {
        Some(session) => Ok(session),
        None => Err("SFTP session was not opened".to_string()),
    }
}

fn decode_file_content(content_base64: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(content_base64)
        .map_err(|e| format!("Invalid base64 file content: {e}"))
}

async fn open_sftp(config: &ConnectionConfig) -> Result<(SshChainSession, SftpSession), String> {
    let cached = open_cached_sftp(config).await?;
    Ok((cached.ssh, cached.sftp))
}

async fn open_cached_sftp(config: &ConnectionConfig) -> Result<CachedSftpSession, String> {
    let hops = ssh_hop_chain(config)?;
    let timeout_secs = hops.last().map(effective_hop_timeout).unwrap_or(10);
    let ssh = connect_ssh_chain(&hops).await?;
    let channel = ssh.target.channel_open_session().await.map_err(|e| format!("SFTP channel open failed: {e}"))?;
    channel.request_subsystem(true, "sftp").await.map_err(|e| format!("SFTP subsystem request failed: {e}"))?;
    let sftp = SftpSession::new(channel.into_stream()).await.map_err(|e| format!("SFTP init failed: {e}"))?;
    sftp.set_timeout(timeout_secs.max(1));
    Ok(CachedSftpSession { ssh, sftp })
}

async fn close_sftp(ssh: SshChainSession, sftp: SftpSession) {
    let _ = sftp.close().await;
    ssh.disconnect().await;
}

async fn close_cached_sftp(cached: Option<CachedSftpSession>) {
    if let Some(cached) = cached {
        close_sftp(cached.ssh, cached.sftp).await;
    }
}

fn required_file_path(path: &str) -> Result<String, String> {
    let normalized = normalize_remote_path(path);
    if normalized == "/" {
        return Err("SFTP file path is required".to_string());
    }
    Ok(normalized)
}

fn required_local_path(path: &str) -> Result<String, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Local file path is required".to_string());
    }
    Ok(trimmed.to_string())
}

fn should_emit_transfer_progress(last_emit: &mut Instant, bytes_transferred: u64, total_bytes: Option<u64>) -> bool {
    if total_bytes == Some(bytes_transferred) {
        return true;
    }
    if last_emit.elapsed() >= TRANSFER_PROGRESS_INTERVAL {
        *last_emit = Instant::now();
        return true;
    }
    false
}

fn required_non_root_path(path: &str) -> Result<String, String> {
    let normalized = required_file_path(path)?;
    if normalized == "/" {
        return Err("SFTP path cannot be root".to_string());
    }
    Ok(normalized)
}

fn sftp_entry_kind(file_type: FileType) -> SftpEntryKind {
    match file_type {
        FileType::File => SftpEntryKind::File,
        FileType::Dir => SftpEntryKind::Directory,
        FileType::Symlink => SftpEntryKind::Symlink,
        FileType::Other => SftpEntryKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_child_paths_like_remote_files() {
        assert_eq!(child_path("/", "app.log"), "/app.log");
        assert_eq!(child_path("/var/log", "app.log"), "/var/log/app.log");
        assert_eq!(child_path("/var/log", "../tmp/app.log"), "/var/tmp/app.log");
    }

    #[test]
    fn rejects_root_for_file_mutations() {
        assert!(required_file_path("/").is_err());
        assert!(required_file_path("").is_err());
        assert_eq!(required_file_path("/tmp/a.txt").unwrap(), "/tmp/a.txt");
    }

    #[test]
    fn selects_requested_tail_lines() {
        let data = b"one\ntwo\nthree\n";

        let (start, truncated) = select_tail_start(data, 2, true, true);

        assert_eq!(&data[start..], b"two\nthree\n");
        assert!(!truncated);
    }

    #[test]
    fn reports_tail_window_truncation_without_returning_a_partial_line() {
        let data = b"rtial line\ncomplete one\ncomplete two\n";

        let (start, truncated) = select_tail_start(data, 3, false, false);

        assert_eq!(&data[start..], b"complete one\ncomplete two\n");
        assert!(truncated);
    }

    #[test]
    fn accepts_a_tail_window_that_starts_on_a_line_boundary() {
        let data = b"complete one\ncomplete two\n";

        let (start, truncated) = select_tail_start(data, 2, false, true);

        assert_eq!(start, 0);
        assert!(!truncated);
    }

    #[test]
    fn validates_log_read_limits() {
        assert!(validate_log_read_options(&SftpLogReadMode::Tail { lines: 0 }, 1024).is_err());
        assert!(validate_log_read_options(&SftpLogReadMode::Tail { lines: 100 }, 0).is_err());
        assert!(validate_log_read_options(&SftpLogReadMode::Follow { offset: 0 }, 1024).is_ok());
    }

    #[test]
    fn plans_bounded_incremental_log_reads() {
        let plan = plan_follow_read(300, 120, 64);

        assert_eq!(plan, FollowReadPlan { start_offset: 120, requested_bytes: 64, reset: false });
    }

    #[test]
    fn resets_follow_offset_when_remote_log_shrinks() {
        let plan = plan_follow_read(40, 120, 64);

        assert_eq!(plan, FollowReadPlan { start_offset: 0, requested_bytes: 40, reset: true });
    }

    #[test]
    fn validates_and_normalizes_search_options() {
        let options = validate_search_options(SftpSearchOptions {
            path: "/var//log".to_string(),
            query: " App ".to_string(),
            max_depth: 3,
            max_results: 50,
            kind: SftpSearchKind::File,
            extension: Some(".LOG".to_string()),
        })
        .unwrap();

        assert_eq!(options.path, "/var/log");
        assert_eq!(options.query, "app");
        assert_eq!(options.extension.as_deref(), Some("log"));
    }

    #[test]
    fn rejects_invalid_search_limits_and_filter_combinations() {
        let options = SftpSearchOptions {
            path: "/".to_string(),
            query: "log".to_string(),
            max_depth: MAX_SEARCH_DEPTH + 1,
            max_results: 50,
            kind: SftpSearchKind::All,
            extension: None,
        };
        assert!(validate_search_options(options).is_err());

        let options = SftpSearchOptions {
            path: "/".to_string(),
            query: "log".to_string(),
            max_depth: 1,
            max_results: 50,
            kind: SftpSearchKind::Directory,
            extension: Some("log".to_string()),
        };
        assert!(validate_search_options(options).is_err());
    }

    #[test]
    fn matches_search_query_kind_and_extension() {
        let entry = SftpEntry {
            name: "Application.LOG".to_string(),
            path: "/var/log/Application.LOG".to_string(),
            kind: SftpEntryKind::File,
            size: Some(12),
            modified: None,
        };
        let options = validate_search_options(SftpSearchOptions {
            path: "/var/log".to_string(),
            query: "cation".to_string(),
            max_depth: 1,
            max_results: 50,
            kind: SftpSearchKind::File,
            extension: Some("log".to_string()),
        })
        .unwrap();

        assert!(search_entry_matches(&entry, &options));
    }
}
