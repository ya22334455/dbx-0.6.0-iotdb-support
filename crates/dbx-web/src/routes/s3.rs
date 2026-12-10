use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::s3_driver::{
    S3CreatePrefixRequest, S3DeleteObjectRequest, S3DownloadObjectRequest, S3GetObjectOptions, S3ListObjectsOptions,
    S3PresignGetRequest, S3PutObjectRequest,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3ConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3ListObjectsRequest {
    pub connection_id: String,
    pub options: S3ListObjectsOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3GetObjectRequest {
    pub connection_id: String,
    pub options: S3GetObjectOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3PresignGetHttpRequest {
    pub connection_id: String,
    pub request: S3PresignGetRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3PutObjectHttpRequest {
    pub connection_id: String,
    pub request: S3PutObjectRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3DeleteObjectHttpRequest {
    pub connection_id: String,
    pub request: S3DeleteObjectRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3DownloadObjectHttpRequest {
    pub connection_id: String,
    pub request: S3DownloadObjectRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3CreatePrefixHttpRequest {
    pub connection_id: String,
    pub request: S3CreatePrefixRequest,
}

pub async fn list_buckets(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3ConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::s3_ops::s3_list_buckets_core(&state.app, &req.connection_id).await.map_err(AppError::bad_request)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError::internal(e.to_string()))?))
}

pub async fn list_objects(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3ListObjectsRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::s3_ops::s3_list_objects_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError::internal(e.to_string()))?))
}

pub async fn get_object(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3GetObjectRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::s3_ops::s3_get_object_core(&state.app, &req.connection_id, req.options)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError::internal(e.to_string()))?))
}

pub async fn presign_get(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3PresignGetHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::s3_ops::s3_presign_get_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError::internal(e.to_string()))?))
}

pub async fn put_object(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3PutObjectHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    dbx_core::s3_ops::s3_put_object_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn delete_object(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3DeleteObjectHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    dbx_core::s3_ops::s3_delete_object_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn download_object(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3DownloadObjectHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::s3_ops::s3_download_object_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError::internal(e.to_string()))?))
}

pub async fn create_prefix(
    State(state): State<Arc<WebState>>,
    Json(req): Json<S3CreatePrefixHttpRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    dbx_core::s3_ops::s3_create_prefix_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError::bad_request)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
