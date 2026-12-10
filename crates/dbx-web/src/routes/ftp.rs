use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::ftp_driver::{
    FtpDeleteRequest, FtpListOptions, FtpPathRequest, FtpReadFileOptions, FtpRenameRequest, FtpWriteFileRequest,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpListRequest {
    pub connection_id: String,
    pub options: FtpListOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpReadRequest {
    pub connection_id: String,
    pub options: FtpReadFileOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpWriteRequest {
    pub connection_id: String,
    pub request: FtpWriteFileRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpDeleteRequestBody {
    pub connection_id: String,
    pub request: FtpDeleteRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpMkdirRequest {
    pub connection_id: String,
    pub request: FtpPathRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FtpRenameRequestBody {
    pub connection_id: String,
    pub request: FtpRenameRequest,
}

pub async fn list(
    State(state): State<Arc<WebState>>,
    Json(req): Json<FtpListRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::ftp_ops::ftp_list_core(&state.app, &req.connection_id, req.options).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn read_file(
    State(state): State<Arc<WebState>>,
    Json(req): Json<FtpReadRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::ftp_ops::ftp_read_file_core(&state.app, &req.connection_id, req.options).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn write_file(
    State(state): State<Arc<WebState>>,
    Json(req): Json<FtpWriteRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::ftp_ops::ftp_write_file_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_path(
    State(state): State<Arc<WebState>>,
    Json(req): Json<FtpDeleteRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::ftp_ops::ftp_delete_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn mkdir(State(state): State<Arc<WebState>>, Json(req): Json<FtpMkdirRequest>) -> Result<Json<()>, AppError> {
    dbx_core::ftp_ops::ftp_mkdir_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn rename(
    State(state): State<Arc<WebState>>,
    Json(req): Json<FtpRenameRequestBody>,
) -> Result<Json<()>, AppError> {
    dbx_core::ftp_ops::ftp_rename_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}
