use std::io::{ErrorKind, Read as StdRead, Write as StdWrite};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::Mutex;

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct FtpConnection {
    pub config: ConnectionConfig,
    pub host: String,
    pub port: u16,
    pub connect_timeout: Duration,
    client: Arc<Mutex<Option<FtpClient>>>,
    passive_mode: Arc<Mutex<Option<FtpPassiveMode>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FtpEntryKind {
    File,
    Directory,
    Symlink,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FtpEntry {
    pub name: String,
    pub path: String,
    pub kind: FtpEntryKind,
    pub size: Option<u64>,
    pub modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpListOptions {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpReadFileOptions {
    pub path: String,
    pub max_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpWriteFileRequest {
    pub path: String,
    pub content_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpDeleteRequest {
    pub path: String,
    pub directory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpPathRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpRenameRequest {
    pub from_path: String,
    pub to_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpFileContent {
    pub path: String,
    pub content_base64: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpDownloadRequest {
    pub remote_path: String,
    pub local_path: String,
    #[serde(default)]
    pub transfer_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpDownloadSummary {
    pub remote_path: String,
    pub local_path: String,
    pub bytes_transferred: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtpTransferProgress {
    pub transfer_id: String,
    pub connection_id: String,
    pub direction: String,
    pub remote_path: String,
    pub local_path: String,
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug)]
struct FtpReply {
    code: u16,
    message: String,
}

struct FtpClient {
    reader: BufReader<TcpStream>,
    host: String,
    timeout: Duration,
    passive_mode: Arc<Mutex<Option<FtpPassiveMode>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FtpPassiveMode {
    Pasv,
    Epsv,
}

const DEFAULT_READ_LIMIT: usize = 20 * 1024 * 1024;

pub async fn connect(
    config: &ConnectionConfig,
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<FtpConnection, String> {
    let connection = FtpConnection {
        config: config.clone(),
        host: host.to_string(),
        port,
        connect_timeout: timeout,
        client: Arc::new(Mutex::new(None)),
        passive_mode: Arc::new(Mutex::new(None)),
    };
    let mut client = FtpClient::connect(&connection).await?;
    client.command_expect("PWD", &[257]).await?;
    *connection.client.lock().await = Some(client);
    Ok(connection)
}

pub async fn test_connection(connection: &FtpConnection) -> Result<(), String> {
    let mut client = FtpClient::connect(connection).await?;
    client.command_expect("PWD", &[257]).await?;
    client.quit().await;
    Ok(())
}

pub async fn list(connection: &FtpConnection, options: FtpListOptions) -> Result<Vec<FtpEntry>, String> {
    let path = normalize_remote_path(&options.path);
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result = client
        .read_list(&path)
        .await
        .and_then(|data| String::from_utf8(data).map_err(|e| e.to_string()))
        .map(|text| parse_list_entries(&path, &text));
    if result.is_err() {
        *client_guard = None;
    }
    result
}

pub async fn read_file(connection: &FtpConnection, options: FtpReadFileOptions) -> Result<FtpFileContent, String> {
    let path = normalize_remote_path(&options.path);
    let max_bytes = options.max_bytes.unwrap_or(DEFAULT_READ_LIMIT).clamp(1, DEFAULT_READ_LIMIT);
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result = async {
        client.command_expect("TYPE I", &[200]).await?;
        let data = client.read_data_command(&format!("RETR {}", ftp_path_arg(&path)?), max_bytes).await?;
        use base64::Engine as _;
        Ok(FtpFileContent {
            path,
            bytes: data.len(),
            content_base64: base64::engine::general_purpose::STANDARD.encode(data),
        })
    }
    .await;
    if result.is_err() {
        *client_guard = None;
    }
    result
}

pub async fn download_file(
    connection: &FtpConnection,
    request: FtpDownloadRequest,
) -> Result<FtpDownloadSummary, String> {
    download_file_with_progress(connection, "", request, |_| {}).await
}

pub async fn download_file_with_progress<F>(
    connection: &FtpConnection,
    connection_id: &str,
    request: FtpDownloadRequest,
    mut on_progress: F,
) -> Result<FtpDownloadSummary, String>
where
    F: FnMut(FtpTransferProgress) + Send,
{
    let remote_path = normalize_remote_path(&request.remote_path);
    let local_path = request.local_path.trim().to_string();
    if local_path.is_empty() {
        return Err("Local file path is required".to_string());
    }
    let transfer_id = request
        .transfer_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let emit = |on_progress: &mut F, bytes: u64, total: Option<u64>, status: &str, error: Option<String>| {
        on_progress(FtpTransferProgress {
            transfer_id: transfer_id.clone(),
            connection_id: connection_id.to_string(),
            direction: "download".to_string(),
            remote_path: remote_path.clone(),
            local_path: local_path.clone(),
            bytes_transferred: bytes,
            total_bytes: total,
            status: status.to_string(),
            error,
        });
    };
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result: Result<FtpDownloadSummary, String> = async {
        client.command_expect("TYPE I", &[200]).await?;
        let path_arg = ftp_path_arg(&remote_path)?;
        let total_bytes = client.try_file_size(path_arg).await;
        emit(&mut on_progress, 0, total_bytes, "started", None);
        let bytes = client
            .read_data_command_to_file(&format!("RETR {path_arg}"), &local_path, &mut |written| {
                on_progress(FtpTransferProgress {
                    transfer_id: transfer_id.clone(),
                    connection_id: connection_id.to_string(),
                    direction: "download".to_string(),
                    remote_path: remote_path.clone(),
                    local_path: local_path.clone(),
                    bytes_transferred: written,
                    total_bytes,
                    status: "running".to_string(),
                    error: None,
                });
            })
            .await?;
        emit(&mut on_progress, bytes, total_bytes.or(Some(bytes)), "done", None);
        Ok(FtpDownloadSummary {
            remote_path: remote_path.clone(),
            local_path: local_path.clone(),
            bytes_transferred: bytes,
        })
    }
    .await;
    if result.is_err() {
        if let Err(error) = &result {
            emit(&mut on_progress, 0, None, "error", Some(error.clone()));
        }
        *client_guard = None;
    }
    result
}

pub async fn write_file(connection: &FtpConnection, request: FtpWriteFileRequest) -> Result<(), String> {
    write_file_with_progress(connection, "", request, |_| {}).await
}

pub async fn write_file_with_progress<F>(
    connection: &FtpConnection,
    connection_id: &str,
    request: FtpWriteFileRequest,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(FtpTransferProgress) + Send,
{
    let path = normalize_remote_path(&request.path);
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD
        .decode(request.content_base64)
        .map_err(|e| format!("Invalid base64 file content: {e}"))?;
    let transfer_id = uuid::Uuid::new_v4().to_string();
    let total_bytes = Some(data.len() as u64);
    let emit = |on_progress: &mut F, bytes: u64, status: &str, error: Option<String>| {
        on_progress(FtpTransferProgress {
            transfer_id: transfer_id.clone(),
            connection_id: connection_id.to_string(),
            direction: "upload".to_string(),
            remote_path: path.clone(),
            local_path: String::new(),
            bytes_transferred: bytes,
            total_bytes,
            status: status.to_string(),
            error,
        });
    };
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    emit(&mut on_progress, 0, "started", None);
    let result: Result<(), String> = async {
        client.command_expect("TYPE I", &[200]).await?;
        client
            .write_data_command(&format!("STOR {}", ftp_path_arg(&path)?), &data, &mut |written| {
                on_progress(FtpTransferProgress {
                    transfer_id: transfer_id.clone(),
                    connection_id: connection_id.to_string(),
                    direction: "upload".to_string(),
                    remote_path: path.clone(),
                    local_path: String::new(),
                    bytes_transferred: written,
                    total_bytes,
                    status: "running".to_string(),
                    error: None,
                });
            })
            .await
    }
    .await;
    if let Err(error) = &result {
        emit(&mut on_progress, 0, "error", Some(error.clone()));
        *client_guard = None;
    } else {
        emit(&mut on_progress, data.len() as u64, "done", None);
    }
    result
}

pub async fn delete_path(connection: &FtpConnection, request: FtpDeleteRequest) -> Result<(), String> {
    let path = normalize_remote_path(&request.path);
    let command = if request.directory { "RMD" } else { "DELE" };
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result = async {
        client.command_expect(&format!("{command} {}", ftp_path_arg(&path)?), &[250, 257]).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        *client_guard = None;
    }
    result
}

pub async fn create_dir(connection: &FtpConnection, request: FtpPathRequest) -> Result<(), String> {
    let path = normalize_remote_path(&request.path);
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result = async {
        client.command_expect(&format!("MKD {}", ftp_path_arg(&path)?), &[257, 250]).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        *client_guard = None;
    }
    result
}

pub async fn rename_path(connection: &FtpConnection, request: FtpRenameRequest) -> Result<(), String> {
    let from_path = normalize_remote_path(&request.from_path);
    let to_path = normalize_remote_path(&request.to_path);
    let mut client_guard = connection.client.lock().await;
    if client_guard.is_none() {
        *client_guard = Some(FtpClient::connect(connection).await?);
    }
    let client = client_guard.as_mut().ok_or("FTP connection is not available")?;
    let result = async {
        client.command_expect(&format!("RNFR {}", ftp_path_arg(&from_path)?), &[350]).await?;
        client.command_expect(&format!("RNTO {}", ftp_path_arg(&to_path)?), &[250]).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        *client_guard = None;
    }
    result
}

impl FtpClient {
    async fn connect(connection: &FtpConnection) -> Result<Self, String> {
        let stream = tokio::time::timeout(
            connection.connect_timeout,
            TcpStream::connect((connection.host.as_str(), connection.port)),
        )
        .await
        .map_err(|_| format!("FTP connection timed out ({}s)", connection.config.effective_connect_timeout_secs()))?
        .map_err(|e| format!("FTP connection failed: {e}"))?;
        let mut client = Self {
            reader: BufReader::new(stream),
            host: connection.host.clone(),
            timeout: Duration::from_secs(connection.config.effective_query_timeout_secs().max(1)),
            passive_mode: connection.passive_mode.clone(),
        };
        client.read_reply_expect(&[220]).await?;
        let user =
            if connection.config.username.trim().is_empty() { "anonymous" } else { connection.config.username.trim() };
        let password = if connection.config.password.is_empty() { "anonymous@" } else { &connection.config.password };
        let user_reply = client.command(&format!("USER {user}")).await?;
        match user_reply.code {
            230 => Ok(client),
            331 => {
                client.command_expect(&format!("PASS {password}"), &[230, 202]).await?;
                Ok(client)
            }
            _ => Err(format!("FTP login failed: {}", user_reply.message)),
        }
    }

    async fn quit(&mut self) {
        let _ = self.command("QUIT").await;
    }

    async fn command_expect(&mut self, command: &str, expected: &[u16]) -> Result<FtpReply, String> {
        let reply = self.command(command).await?;
        if expected.contains(&reply.code) {
            Ok(reply)
        } else {
            Err(format!("FTP command `{command}` failed: {}", reply.message))
        }
    }

    async fn command(&mut self, command: &str) -> Result<FtpReply, String> {
        let line = format!("{command}\r\n");
        tokio::time::timeout(self.timeout, self.reader.get_mut().write_all(line.as_bytes()))
            .await
            .map_err(|_| "FTP command timed out".to_string())?
            .map_err(|e| format!("FTP command failed: {e}"))?;
        self.read_reply().await
    }

    async fn read_reply_expect(&mut self, expected: &[u16]) -> Result<FtpReply, String> {
        let reply = self.read_reply().await?;
        if expected.contains(&reply.code) {
            Ok(reply)
        } else {
            Err(format!("FTP server rejected command: {}", reply.message))
        }
    }

    async fn read_reply(&mut self) -> Result<FtpReply, String> {
        let mut line = String::new();
        tokio::time::timeout(self.timeout, self.reader.read_line(&mut line))
            .await
            .map_err(|_| "FTP reply timed out".to_string())?
            .map_err(|e| format!("FTP reply failed: {e}"))?;
        if line.len() < 3 {
            return Err("FTP server returned an invalid reply".to_string());
        }
        let code = line[..3].parse::<u16>().map_err(|_| format!("Invalid FTP reply code: {line}"))?;
        let mut message = trim_reply_line(&line).to_string();
        if line.as_bytes().get(3) == Some(&b'-') {
            loop {
                line.clear();
                tokio::time::timeout(self.timeout, self.reader.read_line(&mut line))
                    .await
                    .map_err(|_| "FTP multiline reply timed out".to_string())?
                    .map_err(|e| format!("FTP multiline reply failed: {e}"))?;
                if line.is_empty() {
                    break;
                }
                let trimmed = trim_reply_line(&line);
                message.push('\n');
                message.push_str(trimmed);
                if trimmed.starts_with(&format!("{code} ")) {
                    break;
                }
            }
        }
        Ok(FtpReply { code, message })
    }

    async fn open_passive_data(&mut self) -> Result<TcpStream, String> {
        let cached = *self.passive_mode.lock().await;
        let port = match cached {
            Some(FtpPassiveMode::Pasv) => self.open_pasv_port().await?,
            Some(FtpPassiveMode::Epsv) => self.open_epsv_port().await?,
            None => match self.open_pasv_port().await {
                Ok(port) => {
                    *self.passive_mode.lock().await = Some(FtpPassiveMode::Pasv);
                    port
                }
                Err(pasv_err) => match self.open_epsv_port().await {
                    Ok(port) => {
                        *self.passive_mode.lock().await = Some(FtpPassiveMode::Epsv);
                        port
                    }
                    Err(epsv_err) => {
                        return Err(format!("FTP passive mode failed: PASV: {pasv_err}; EPSV: {epsv_err}"));
                    }
                },
            },
        };
        tokio::time::timeout(self.timeout, TcpStream::connect((self.host.as_str(), port)))
            .await
            .map_err(|_| format!("FTP data connection timed out on port {port}"))?
            .map_err(|e| format!("FTP data connection failed: {e}"))
    }

    async fn open_pasv_port(&mut self) -> Result<u16, String> {
        let pasv = self.command_expect("PASV", &[227]).await?;
        parse_pasv_port(&pasv.message)
    }

    async fn open_epsv_port(&mut self) -> Result<u16, String> {
        let epsv = self.command_expect("EPSV", &[229]).await?;
        parse_epsv_port(&epsv.message)
    }

    async fn read_list(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.read_listing_data_command(&format!("LIST {}", ftp_path_arg(path)?)).await
    }

    async fn read_listing_data_command(&mut self, command: &str) -> Result<Vec<u8>, String> {
        self.read_data_command_with_idle_completion(
            command,
            DEFAULT_READ_LIMIT,
            Duration::from_millis(300),
            Duration::from_secs(1),
        )
        .await
    }

    async fn read_data_command(&mut self, command: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        self.read_data_command_with_idle_completion(command, max_bytes, self.timeout, Duration::from_secs(0)).await
    }

    async fn read_data_command_to_file<F>(
        &mut self,
        command: &str,
        local_path: &str,
        on_progress: &mut F,
    ) -> Result<u64, String>
    where
        F: FnMut(u64) + Send,
    {
        let data_stream = self.open_passive_data().await?;
        let reply = self.command(command).await?;
        if !matches!(reply.code, 125 | 150) {
            return Err(format!("FTP data command `{command}` failed: {}", reply.message));
        }
        let bytes =
            copy_data_stream_to_file_blocking(data_stream, local_path.to_string(), self.timeout, on_progress).await?;
        self.read_reply_expect(&[226, 250]).await?;
        Ok(bytes)
    }

    async fn try_file_size(&mut self, path: &str) -> Option<u64> {
        let reply = self.command(&format!("SIZE {path}")).await.ok()?;
        if reply.code != 213 {
            return None;
        }
        reply.message.split_whitespace().last()?.parse().ok()
    }

    async fn read_data_command_with_idle_completion(
        &mut self,
        command: &str,
        max_bytes: usize,
        idle_timeout: Duration,
        completion_reply_timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let data_stream = self.open_passive_data().await?;
        let reply = self.command(command).await?;
        if !matches!(reply.code, 125 | 150) {
            return Err(format!("FTP data command `{command}` failed: {}", reply.message));
        }
        let data = read_data_stream_blocking(data_stream, max_bytes, self.timeout, idle_timeout).await?;
        if !completion_reply_timeout.is_zero() && data.is_empty() {
            match tokio::time::timeout(completion_reply_timeout, self.read_reply_expect(&[226, 250])).await {
                Ok(Ok(_)) => return Ok(data),
                Ok(Err(e)) => return Err(e),
                Err(_) => return Err("FTP data read timed out".to_string()),
            }
        }
        self.read_reply_expect(&[226, 250]).await?;
        Ok(data)
    }

    async fn write_data_command<F>(&mut self, command: &str, data: &[u8], on_progress: &mut F) -> Result<(), String>
    where
        F: FnMut(u64) + Send,
    {
        let mut data_stream = self.open_passive_data().await?;
        let reply = self.command(command).await?;
        if !matches!(reply.code, 125 | 150) {
            return Err(format!("FTP data command `{command}` failed: {}", reply.message));
        }
        let mut written = 0u64;
        const CHUNK: usize = 64 * 1024;
        for chunk in data.chunks(CHUNK) {
            tokio::time::timeout(self.timeout, data_stream.write_all(chunk))
                .await
                .map_err(|_| "FTP data write timed out".to_string())?
                .map_err(|e| format!("FTP data write failed: {e}"))?;
            written += chunk.len() as u64;
            on_progress(written);
        }
        let _ = data_stream.shutdown().await;
        self.read_reply_expect(&[226, 250]).await?;
        Ok(())
    }
}

async fn read_data_stream_blocking(
    data_stream: TcpStream,
    max_bytes: usize,
    first_read_timeout: Duration,
    idle_timeout: Duration,
) -> Result<Vec<u8>, String> {
    tokio::task::spawn_blocking(move || {
        let mut stream = data_stream.into_std().map_err(|e| format!("FTP data stream failed: {e}"))?;
        stream.set_nonblocking(false).map_err(|e| format!("FTP data stream mode failed: {e}"))?;
        let mut data = Vec::new();
        let mut chunk = [0_u8; 8192];
        loop {
            let timeout = if data.is_empty() { first_read_timeout } else { idle_timeout };
            stream.set_read_timeout(Some(timeout)).map_err(|e| format!("FTP data timeout failed: {e}"))?;
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    if data.len() + read > max_bytes {
                        return Err(format!("FTP response is larger than {} bytes", max_bytes));
                    }
                    data.extend_from_slice(&chunk[..read]);
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) && !data.is_empty() => break,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Err("FTP data read timed out".to_string());
                }
                Err(e) => return Err(format!("FTP data read failed: {e}")),
            }
        }
        Ok(data)
    })
    .await
    .map_err(|e| format!("FTP data read task failed: {e}"))?
}

async fn copy_data_stream_to_file_blocking<F>(
    data_stream: TcpStream,
    local_path: String,
    read_timeout: Duration,
    on_progress: &mut F,
) -> Result<u64, String>
where
    F: FnMut(u64) + Send,
{
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<u64>();
    let handle = tokio::task::spawn_blocking(move || {
        let mut stream = data_stream.into_std().map_err(|e| format!("FTP data stream failed: {e}"))?;
        stream.set_nonblocking(false).map_err(|e| format!("FTP data stream mode failed: {e}"))?;
        stream.set_read_timeout(Some(read_timeout)).map_err(|e| format!("FTP data timeout failed: {e}"))?;
        let mut file = std::fs::File::create(&local_path).map_err(|e| format!("Local file create failed: {e}"))?;
        let mut buffer = [0_u8; 64 * 1024];
        let mut written = 0_u64;
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    file.write_all(&buffer[..read]).map_err(|e| format!("Local file write failed: {e}"))?;
                    written += read as u64;
                    let _ = tx.send(written);
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) && written > 0 => break,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Err("FTP data read timed out".to_string());
                }
                Err(e) => return Err(format!("FTP data read failed: {e}")),
            }
        }
        file.flush().map_err(|e| format!("Local file flush failed: {e}"))?;
        Ok(written)
    });
    while let Some(written) = rx.recv().await {
        on_progress(written);
    }
    handle.await.map_err(|e| format!("FTP download task failed: {e}"))?
}

fn trim_reply_line(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

fn ftp_path_arg(path: &str) -> Result<&str, String> {
    if path.contains('\r') || path.contains('\n') {
        return Err("FTP path cannot contain line breaks".to_string());
    }
    if path.trim().is_empty() {
        return Err("FTP path is required".to_string());
    }
    Ok(path)
}

pub fn normalize_remote_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let mut parts = Vec::new();
    for part in normalized.split('/') {
        match part.trim() {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value),
        }
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

pub fn join_remote_path(parent: &str, name: &str) -> String {
    let parent = normalize_remote_path(parent);
    if parent == "/" {
        normalize_remote_path(&format!("/{name}"))
    } else {
        normalize_remote_path(&format!("{parent}/{name}"))
    }
}

fn parse_epsv_port(message: &str) -> Result<u16, String> {
    let inner = message
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(inner, _)| inner)
        .ok_or_else(|| format!("Invalid EPSV reply: {message}"))?;
    let delimiter = inner.chars().next().ok_or_else(|| format!("Invalid EPSV reply: {message}"))?;
    inner
        .trim_matches(delimiter)
        .rsplit(delimiter)
        .find(|part| !part.is_empty())
        .ok_or_else(|| format!("Invalid EPSV reply: {message}"))?
        .parse::<u16>()
        .map_err(|_| format!("Invalid EPSV port: {message}"))
}

fn parse_pasv_port(message: &str) -> Result<u16, String> {
    let inner = message
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(inner, _)| inner)
        .ok_or_else(|| format!("Invalid PASV reply: {message}"))?;
    let numbers: Vec<u16> = inner.split(',').filter_map(|part| part.trim().parse::<u16>().ok()).collect();
    if numbers.len() < 6 {
        return Err(format!("Invalid PASV reply: {message}"));
    }
    Ok(numbers[4] * 256 + numbers[5])
}

fn parse_list_entries(parent: &str, text: &str) -> Vec<FtpEntry> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim_end();
            if trimmed.is_empty() || trimmed.starts_with("total ") {
                return None;
            }
            let parsed = parse_unix_list_line(trimmed);
            let (permissions, size, name) = match parsed {
                Some(value) => value,
                None if looks_like_unix_list_line(trimmed) => return None,
                None => ("", None, trimmed),
            };
            let name = name.trim();
            if name.is_empty() || name == "." || name == ".." || name.ends_with(" .") || name.ends_with(" ..") {
                return None;
            }
            let kind = match permissions.chars().next() {
                Some('d') => FtpEntryKind::Directory,
                Some('l') => FtpEntryKind::Symlink,
                Some('-') => FtpEntryKind::File,
                _ => FtpEntryKind::Unknown,
            };
            Some(FtpEntry { name: name.to_string(), path: join_remote_path(parent, name), kind, size, modified: None })
        })
        .collect()
}

fn parse_unix_list_line(line: &str) -> Option<(&str, Option<u64>, &str)> {
    let mut fields = Vec::with_capacity(8);
    let mut cursor = 0;
    for _ in 0..8 {
        cursor = skip_ascii_whitespace(line, cursor);
        let start = cursor;
        cursor = skip_ascii_non_whitespace(line, cursor);
        if start == cursor {
            return None;
        }
        fields.push(&line[start..cursor]);
    }
    cursor = skip_ascii_whitespace(line, cursor);
    if cursor >= line.len() {
        return None;
    }
    Some((fields[0], fields[4].parse::<u64>().ok(), &line[cursor..]))
}

fn skip_ascii_whitespace(value: &str, mut cursor: usize) -> usize {
    let bytes = value.as_bytes();
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn skip_ascii_non_whitespace(value: &str, mut cursor: usize) -> usize {
    let bytes = value.as_bytes();
    while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn looks_like_unix_list_line(line: &str) -> bool {
    line.len() >= 10
        && matches!(line.as_bytes().first(), Some(b'd' | b'l' | b'-'))
        && line.as_bytes()[1..10]
            .iter()
            .all(|byte| matches!(byte, b'r' | b'w' | b'x' | b's' | b't' | b'S' | b'T' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_remote_paths() {
        assert_eq!(normalize_remote_path(""), "/");
        assert_eq!(normalize_remote_path("foo/../bar"), "/bar");
        assert_eq!(join_remote_path("/root", "file.txt"), "/root/file.txt");
    }

    #[test]
    fn parses_passive_ports() {
        assert_eq!(parse_epsv_port("229 Entering Extended Passive Mode (|||6446|)").unwrap(), 6446);
        assert_eq!(parse_pasv_port("227 Entering Passive Mode (10,0,0,1,195,80)").unwrap(), 50000);
    }

    #[test]
    fn parses_unix_list_entries() {
        let entries = parse_list_entries(
            "/data",
            "drwxr-xr-x 2 user group 4096 Jan 01 12:00 logs\n-rw-r--r-- 1 user group 42 Jan 01 12:01 app.log\n",
        );

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, FtpEntryKind::Directory);
        assert_eq!(entries[1].path, "/data/app.log");
    }

    #[test]
    fn parses_unix_list_entries_with_repeated_spaces() {
        let entries = parse_list_entries(
            "/",
            "drwxr-xr-x   2 ftpuser  ftpuser   100 Jun  8 07:57 BJBN-26-617L-452C-13002353\n\
             drwxr-xr-x   2 ftpuser  ftpuser     6 Jun 14 04:11 folder with spaces\n",
        );

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "BJBN-26-617L-452C-13002353");
        assert_eq!(entries[0].path, "/BJBN-26-617L-452C-13002353");
        assert_eq!(entries[0].size, Some(100));
        assert_eq!(entries[1].name, "folder with spaces");
    }
}
