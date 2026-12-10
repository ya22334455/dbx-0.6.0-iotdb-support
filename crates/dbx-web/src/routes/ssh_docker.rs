use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::ssh_docker::{DockerContainerActionRequest, DockerListOptions, DockerLogsOptions};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostStatsBody {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerListBody {
    pub connection_id: String,
    #[serde(default)]
    pub options: DockerListOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerLogsBody {
    pub connection_id: String,
    pub options: DockerLogsOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerActionBody {
    pub connection_id: String,
    pub request: DockerContainerActionRequest,
}

pub async fn host_stats(
    State(state): State<Arc<WebState>>,
    Json(req): Json<SshHostStatsBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::ssh_docker_ops::ssh_host_stats_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn host_inspection(
    State(state): State<Arc<WebState>>,
    Json(req): Json<SshHostStatsBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::ssh_docker_ops::ssh_host_inspection_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_containers(
    State(state): State<Arc<WebState>>,
    Json(req): Json<DockerListBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::ssh_docker_ops::ssh_docker_list_containers_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn container_logs(
    State(state): State<Arc<WebState>>,
    Json(req): Json<DockerLogsBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::ssh_docker_ops::ssh_docker_container_logs_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn container_action(
    State(state): State<Arc<WebState>>,
    Json(req): Json<DockerActionBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::ssh_docker_ops::ssh_docker_container_action_core(&state.app, &req.connection_id, req.request)
            .await
            .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
