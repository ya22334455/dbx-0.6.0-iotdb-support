use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::commands::connection::AppState;
use dbx_core::db::s3_driver::{
    S3BucketInfo, S3CreatePrefixRequest, S3DeleteObjectRequest, S3DownloadObjectRequest, S3DownloadObjectResult,
    S3GetObjectOptions, S3ListObjectsOptions, S3ListObjectsResult, S3ObjectContent, S3PresignGetRequest,
    S3PresignGetResult, S3PutObjectRequest,
};

#[tauri::command]
pub async fn s3_list_buckets(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<S3BucketInfo>, String> {
    dbx_core::s3_ops::s3_list_buckets_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn s3_list_objects(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: S3ListObjectsOptions,
) -> Result<S3ListObjectsResult, String> {
    dbx_core::s3_ops::s3_list_objects_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn s3_get_object(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: S3GetObjectOptions,
) -> Result<S3ObjectContent, String> {
    dbx_core::s3_ops::s3_get_object_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn s3_presign_get(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: S3PresignGetRequest,
) -> Result<S3PresignGetResult, String> {
    dbx_core::s3_ops::s3_presign_get_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn s3_put_object(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: S3PutObjectRequest,
) -> Result<(), String> {
    dbx_core::s3_ops::s3_put_object_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn s3_delete_object(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: S3DeleteObjectRequest,
) -> Result<(), String> {
    dbx_core::s3_ops::s3_delete_object_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn s3_download_object(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: S3DownloadObjectRequest,
) -> Result<S3DownloadObjectResult, String> {
    dbx_core::s3_ops::s3_download_object_with_progress(&state, &connection_id, request, |progress| {
        let _ = app.emit("s3-transfer-progress", progress);
    })
    .await
}

#[tauri::command]
pub async fn s3_create_prefix(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: S3CreatePrefixRequest,
) -> Result<(), String> {
    dbx_core::s3_ops::s3_create_prefix_core(&state, &connection_id, request).await
}
