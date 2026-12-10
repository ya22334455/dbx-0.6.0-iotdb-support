use crate::connection::AppState;
use crate::db::ssh_docker::{
    self, DockerContainerActionRequest, DockerContainerActionResult, DockerContainerInfo, DockerListOptions,
    DockerLogsOptions, DockerLogsResult, SshHostInspection, SshHostStats,
};
use crate::models::connection::ConnectionConfig;

pub async fn ssh_host_stats_core(state: &AppState, connection_id: &str) -> Result<SshHostStats, String> {
    let config = ssh_config(state, connection_id).await?;
    ssh_docker::collect_host_stats(&config).await
}

pub async fn ssh_host_inspection_core(state: &AppState, connection_id: &str) -> Result<SshHostInspection, String> {
    let config = ssh_config(state, connection_id).await?;
    ssh_docker::collect_host_inspection(&config).await
}

pub async fn ssh_docker_list_containers_core(
    state: &AppState,
    connection_id: &str,
    options: DockerListOptions,
) -> Result<Vec<DockerContainerInfo>, String> {
    let config = ssh_config(state, connection_id).await?;
    ssh_docker::list_containers(&config, options).await
}

pub async fn ssh_docker_container_logs_core(
    state: &AppState,
    connection_id: &str,
    options: DockerLogsOptions,
) -> Result<DockerLogsResult, String> {
    let config = ssh_config(state, connection_id).await?;
    ssh_docker::container_logs(&config, options).await
}

pub async fn ssh_docker_container_action_core(
    state: &AppState,
    connection_id: &str,
    request: DockerContainerActionRequest,
) -> Result<DockerContainerActionResult, String> {
    let config = ssh_config(state, connection_id).await?;
    ssh_docker::container_action(&config, request).await
}

async fn ssh_config(state: &AppState, connection_id: &str) -> Result<ConnectionConfig, String> {
    let configs = state.configs.read().await;
    configs.get(connection_id).cloned().ok_or_else(|| "Connection not found".to_string())
}
