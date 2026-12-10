use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::zookeeper_driver::{ZooKeeperCreateNodeRequest, ZooKeeperSetDataRequest};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZooKeeperPathRequest {
    pub connection_id: String,
    pub path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZooKeeperSetDataBody {
    pub connection_id: String,
    pub request: ZooKeeperSetDataRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZooKeeperCreateNodeBody {
    pub connection_id: String,
    pub request: ZooKeeperCreateNodeRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZooKeeperDeleteNodeBody {
    pub connection_id: String,
    pub path: String,
    pub expected_version: Option<i32>,
}

pub async fn list_children(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperPathRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_list_children_core(&state.app, &req.connection_id, &req.path)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn get_data(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperPathRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_get_data_core(&state.app, &req.connection_id, &req.path)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn set_data(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperSetDataBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_set_data_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_node(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperCreateNodeBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_create_node_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn delete_node(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperDeleteNodeBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::zookeeper_ops::zookeeper_delete_node_core(
        &state.app,
        &req.connection_id,
        &req.path,
        req.expected_version,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn export_subtree(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperPathRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_export_subtree_core(&state.app, &req.connection_id, &req.path)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZooKeeperImportRequestBody {
    pub connection_id: String,
    pub request: dbx_core::db::zookeeper_driver::ZooKeeperImportRequest,
}

pub async fn import_nodes(
    State(state): State<Arc<WebState>>,
    Json(req): Json<ZooKeeperImportRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::zookeeper_ops::zookeeper_import_nodes_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
