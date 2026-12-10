use std::collections::HashMap;
use std::sync::Arc;

use russh::ChannelMsg;
use serde::Serialize;
use tokio::sync::{mpsc, Mutex};

use crate::models::connection::{ConnectionConfig, SshTunnelConfig};

use super::ssh_tunnel::{connect_ssh_chain, ssh_hop_chain, validate_ssh_layer, SshChainSession};

#[derive(Debug, Clone)]
pub struct SshTerminalOpenOptions {
    pub cols: u32,
    pub rows: u32,
    pub term: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SshTerminalOpenResult {
    pub session_id: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub layer_id: String,
    pub layer_name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SshTerminalEvent {
    pub session_id: String,
    pub data: String,
    pub stream: String,
    pub done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_status: Option<u32>,
}

enum SshTerminalCommand {
    Write(String),
    Resize { cols: u32, rows: u32 },
    Close,
}

struct SshTerminalSession {
    command_tx: mpsc::UnboundedSender<SshTerminalCommand>,
}

#[derive(Clone, Default)]
pub struct SshTerminalManager {
    sessions: Arc<Mutex<HashMap<String, SshTerminalSession>>>,
}

impl SshTerminalManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn open(
        &self,
        config: &ConnectionConfig,
        options: SshTerminalOpenOptions,
        output_tx: mpsc::UnboundedSender<SshTerminalEvent>,
    ) -> Result<SshTerminalOpenResult, String> {
        let hops = ssh_hop_chain(config)?;
        for hop in &hops {
            validate_terminal_layer(hop)?;
        }
        let target_hop = hops.last().cloned().ok_or_else(|| "No enabled SSH transport layer configured".to_string())?;

        let session_id = uuid::Uuid::new_v4().to_string();
        let cols = options.cols.max(1);
        let rows = options.rows.max(1);
        let term = options.term.trim();
        if term.is_empty() {
            return Err("Terminal type is required".to_string());
        }

        let session = connect_ssh_chain(&hops).await?;

        let channel = session
            .target
            .channel_open_session()
            .await
            .map_err(|e| format!("SSH terminal channel open failed: {e}"))?;

        channel
            .request_pty(false, term, cols, rows, 0, 0, &[])
            .await
            .map_err(|e| format!("SSH terminal PTY request failed: {e}"))?;
        channel.request_shell(true).await.map_err(|e| format!("SSH terminal shell request failed: {e}"))?;

        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let sessions = self.sessions.clone();
        let task_session_id = session_id.clone();
        tokio::spawn(async move {
            terminal_loop(task_session_id.clone(), session, channel, command_rx, output_tx).await;
            sessions.lock().await.remove(&task_session_id);
        });

        self.sessions.lock().await.insert(session_id.clone(), SshTerminalSession { command_tx });

        Ok(SshTerminalOpenResult {
            session_id,
            host: target_hop.host.clone(),
            port: target_hop.port,
            user: target_hop.user.clone(),
            layer_id: target_hop.id.clone(),
            layer_name: target_hop.name.clone(),
        })
    }

    pub async fn write(&self, session_id: &str, data: String) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        self.send_command(session_id, SshTerminalCommand::Write(data)).await
    }

    pub async fn resize(&self, session_id: &str, cols: u32, rows: u32) -> Result<(), String> {
        self.send_command(session_id, SshTerminalCommand::Resize { cols: cols.max(1), rows: rows.max(1) }).await
    }

    pub async fn close(&self, session_id: &str) -> Result<bool, String> {
        let removed = self.sessions.lock().await.remove(session_id);
        let Some(session) = removed else {
            return Ok(false);
        };
        session
            .command_tx
            .send(SshTerminalCommand::Close)
            .map_err(|_| "SSH terminal session is already closed".to_string())?;
        Ok(true)
    }

    async fn send_command(&self, session_id: &str, command: SshTerminalCommand) -> Result<(), String> {
        let sessions = self.sessions.lock().await;
        let session = sessions.get(session_id).ok_or_else(|| "SSH terminal session not found".to_string())?;
        session.command_tx.send(command).map_err(|_| "SSH terminal session is already closed".to_string())
    }
}

async fn terminal_loop<S>(
    session_id: String,
    session: SshChainSession,
    channel: russh::Channel<S>,
    mut command_rx: mpsc::UnboundedReceiver<SshTerminalCommand>,
    output_tx: mpsc::UnboundedSender<SshTerminalEvent>,
) where
    S: From<(russh::ChannelId, ChannelMsg)> + Send + Sync + 'static,
{
    let (mut read_half, write_half) = channel.split();
    let mut exit_status = None;
    let mut final_error = None;
    let mut stdout_decoder = Utf8StreamDecoder::default();
    let mut stderr_decoder = Utf8StreamDecoder::default();

    loop {
        tokio::select! {
            command = command_rx.recv() => {
                match command {
                    Some(SshTerminalCommand::Write(data)) => {
                        if let Err(err) = write_half.data(data.as_bytes()).await {
                            final_error = Some(format!("SSH terminal write failed: {err}"));
                            break;
                        }
                    }
                    Some(SshTerminalCommand::Resize { cols, rows }) => {
                        if let Err(err) = write_half.window_change(cols, rows, 0, 0).await {
                            final_error = Some(format!("SSH terminal resize failed: {err}"));
                            break;
                        }
                    }
                    Some(SshTerminalCommand::Close) | None => {
                        let _ = write_half.eof().await;
                        let _ = write_half.close().await;
                        break;
                    }
                }
            }
            message = read_half.wait() => {
                match message {
                    Some(ChannelMsg::Data { data }) => {
                        let text = stdout_decoder.push(&data);
                        if !text.is_empty() {
                            emit_text(&output_tx, &session_id, "stdout", text);
                        }
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        let text = stderr_decoder.push(&data);
                        if !text.is_empty() {
                            emit_text(&output_tx, &session_id, "stderr", text);
                        }
                    }
                    Some(ChannelMsg::ExitStatus { exit_status: status }) => {
                        exit_status = Some(status);
                    }
                    Some(ChannelMsg::ExitSignal { error_message, .. }) => {
                        final_error = Some(error_message);
                        break;
                    }
                    Some(ChannelMsg::Eof) => {
                        // Drain remaining ExitStatus / Close frames sent right after Eof.
                    }
                    Some(ChannelMsg::Close) | None => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    let trailing_stdout = stdout_decoder.finish();
    if !trailing_stdout.is_empty() {
        emit_text(&output_tx, &session_id, "stdout", trailing_stdout);
    }
    let trailing_stderr = stderr_decoder.finish();
    if !trailing_stderr.is_empty() {
        emit_text(&output_tx, &session_id, "stderr", trailing_stderr);
    }

    let _ = write_half.close().await;
    session.disconnect().await;
    let _ = output_tx.send(SshTerminalEvent {
        session_id,
        data: String::new(),
        stream: "system".to_string(),
        done: true,
        error: final_error,
        exit_status,
    });
}

#[derive(Default)]
struct Utf8StreamDecoder {
    pending: Vec<u8>,
}

impl Utf8StreamDecoder {
    fn push(&mut self, bytes: &[u8]) -> String {
        if bytes.is_empty() {
            return String::new();
        }
        if self.pending.is_empty() {
            if let Ok(valid) = std::str::from_utf8(bytes) {
                return valid.to_string();
            }
        }

        let mut combined = Vec::with_capacity(self.pending.len() + bytes.len());
        combined.extend_from_slice(&self.pending);
        combined.extend_from_slice(bytes);
        self.pending.clear();

        let mut out = String::new();
        let mut cursor = 0;
        while cursor < combined.len() {
            match std::str::from_utf8(&combined[cursor..]) {
                Ok(valid) => {
                    out.push_str(valid);
                    break;
                }
                Err(err) => {
                    let valid_end = cursor + err.valid_up_to();
                    if valid_end > cursor {
                        if let Ok(valid) = std::str::from_utf8(&combined[cursor..valid_end]) {
                            out.push_str(valid);
                        }
                    }
                    match err.error_len() {
                        Some(invalid_len) => {
                            out.push('\u{FFFD}');
                            cursor = valid_end + invalid_len;
                        }
                        None => {
                            self.pending.extend_from_slice(&combined[valid_end..]);
                            break;
                        }
                    }
                }
            }
        }
        out
    }

    fn finish(&mut self) -> String {
        if self.pending.is_empty() {
            return String::new();
        }
        let text = String::from_utf8_lossy(&self.pending).to_string();
        self.pending.clear();
        text
    }
}

fn emit_text(output_tx: &mpsc::UnboundedSender<SshTerminalEvent>, session_id: &str, stream: &str, data: String) {
    let _ = output_tx.send(SshTerminalEvent {
        session_id: session_id.to_string(),
        data,
        stream: stream.to_string(),
        done: false,
        error: None,
        exit_status: None,
    });
}

fn validate_terminal_layer(hop: &SshTunnelConfig) -> Result<(), String> {
    validate_ssh_layer(hop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_stream_decoder_reassembles_split_multibyte_chinese_and_emoji() {
        let original = "你好世界🚀日志正常";
        let raw = original.as_bytes();
        let mut decoder = Utf8StreamDecoder::default();
        let mut reconstructed = String::new();
        // Feed 1 byte at a time to stress-test every multi-byte boundary.
        for byte in raw {
            reconstructed.push_str(&decoder.push(&[*byte]));
        }
        reconstructed.push_str(&decoder.finish());
        assert_eq!(reconstructed, original);
    }

    #[test]
    fn utf8_stream_decoder_replaces_truly_invalid_bytes_without_corrupting_neighbors() {
        let mut decoder = Utf8StreamDecoder::default();
        let mut payload = b"ok-".to_vec();
        payload.push(0xFF);
        payload.extend_from_slice("中文".as_bytes());
        let decoded = format!("{}{}", decoder.push(&payload), decoder.finish());
        assert_eq!(decoded, "ok-\u{FFFD}中文");
    }
}
