use crate::connection::AppState;
use crate::db::ssh_tunnel::{SshLocalForwardInfo, SshLocalForwardRequest, SshTunnelProbeRequest, SshTunnelProbeResult};

pub async fn ssh_local_forward_start_core(
    state: &AppState,
    connection_id: &str,
    request: SshLocalForwardRequest,
) -> Result<SshLocalForwardInfo, String> {
    let config = {
        let configs = state.configs.read().await;
        configs.get(connection_id).ok_or_else(|| "Connection config not found".to_string())?.canonicalized()
    };
    let hop = crate::db::ssh_tunnel::select_ssh_layer(&config)?;
    state.tunnels.start_local_forward(connection_id, &hop, request).await
}

pub async fn ssh_local_forward_list_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<SshLocalForwardInfo>, String> {
    Ok(state.tunnels.list_local_forwards(connection_id).await)
}

pub async fn ssh_local_forward_stop_core(state: &AppState, tunnel_id: &str) -> Result<bool, String> {
    Ok(state.tunnels.stop_local_forward(tunnel_id).await)
}

pub async fn ssh_tunnel_probe_core(
    state: &AppState,
    connection_id: &str,
    request: SshTunnelProbeRequest,
) -> Result<SshTunnelProbeResult, String> {
    let config = {
        let configs = state.configs.read().await;
        configs.get(connection_id).ok_or_else(|| "Connection config not found".to_string())?.canonicalized()
    };
    let hop = crate::db::ssh_tunnel::select_ssh_layer(&config)?;
    crate::db::ssh_tunnel::probe_remote_target(&hop, request).await
}
