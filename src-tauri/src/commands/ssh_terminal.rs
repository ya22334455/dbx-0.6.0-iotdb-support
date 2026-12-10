use std::sync::Arc;

use dbx_core::connection::AppState;
use dbx_core::db::ssh_terminal::{SshTerminalEvent, SshTerminalOpenOptions, SshTerminalOpenResult};
use dbx_core::models::connection::ConnectionConfig;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub async fn ssh_terminal_open(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    config: ConnectionConfig,
    cols: u32,
    rows: u32,
    term: String,
) -> Result<SshTerminalOpenResult, String> {
    let (output_tx, mut output_rx) = tokio::sync::mpsc::unbounded_channel::<SshTerminalEvent>();
    let result = state
        .ssh_terminals
        .open(&config.canonicalized(), SshTerminalOpenOptions { cols, rows, term }, output_tx)
        .await?;

    tauri::async_runtime::spawn(async move {
        while let Some(event) = output_rx.recv().await {
            let _ = app.emit("ssh-terminal-event", event);
        }
    });

    Ok(result)
}

#[tauri::command]
pub async fn ssh_terminal_write(
    state: State<'_, Arc<AppState>>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    state.ssh_terminals.write(&session_id, data).await
}

#[tauri::command]
pub async fn ssh_terminal_resize(
    state: State<'_, Arc<AppState>>,
    session_id: String,
    cols: u32,
    rows: u32,
) -> Result<(), String> {
    state.ssh_terminals.resize(&session_id, cols, rows).await
}

#[tauri::command]
pub async fn ssh_terminal_close(state: State<'_, Arc<AppState>>, session_id: String) -> Result<bool, String> {
    state.ssh_terminals.close(&session_id).await
}
