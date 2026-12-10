use std::sync::Arc;

use dbx_core::db::ssh_tunnel::{
    SshLocalForwardInfo, SshLocalForwardRequest, SshTunnelProbeRequest, SshTunnelProbeResult,
};
use tauri::State;

use crate::commands::connection::AppState;

#[tauri::command]
pub async fn ssh_tunnel_start(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SshLocalForwardRequest,
) -> Result<SshLocalForwardInfo, String> {
    dbx_core::ssh_tunnel_ops::ssh_local_forward_start_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn ssh_tunnel_list(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<SshLocalForwardInfo>, String> {
    dbx_core::ssh_tunnel_ops::ssh_local_forward_list_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn ssh_tunnel_stop(state: State<'_, Arc<AppState>>, tunnel_id: String) -> Result<bool, String> {
    dbx_core::ssh_tunnel_ops::ssh_local_forward_stop_core(&state, &tunnel_id).await
}

#[tauri::command]
pub async fn ssh_tunnel_probe(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: SshTunnelProbeRequest,
) -> Result<SshTunnelProbeResult, String> {
    dbx_core::ssh_tunnel_ops::ssh_tunnel_probe_core(&state, &connection_id, request).await
}
