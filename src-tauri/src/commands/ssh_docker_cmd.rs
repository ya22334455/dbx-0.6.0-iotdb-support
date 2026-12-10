use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::ssh_docker::{
    DockerContainerActionRequest, DockerContainerActionResult, DockerContainerInfo, DockerListOptions,
    DockerLogsOptions, DockerLogsResult, SshHostInspection, SshHostStats,
};

#[tauri::command]
pub async fn ssh_host_stats(state: State<'_, Arc<AppState>>, connection_id: String) -> Result<SshHostStats, String> {
    dbx_core::ssh_docker_ops::ssh_host_stats_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn ssh_host_inspection(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<SshHostInspection, String> {
    dbx_core::ssh_docker_ops::ssh_host_inspection_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn ssh_docker_list_containers(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: DockerListOptions,
) -> Result<Vec<DockerContainerInfo>, String> {
    dbx_core::ssh_docker_ops::ssh_docker_list_containers_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn ssh_docker_container_logs(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: DockerLogsOptions,
) -> Result<DockerLogsResult, String> {
    dbx_core::ssh_docker_ops::ssh_docker_container_logs_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn ssh_docker_container_action(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: DockerContainerActionRequest,
) -> Result<DockerContainerActionResult, String> {
    dbx_core::ssh_docker_ops::ssh_docker_container_action_core(&state, &connection_id, request).await
}
