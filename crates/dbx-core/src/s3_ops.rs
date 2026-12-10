use crate::connection::{AppState, PoolKind};
use crate::db::s3_driver::{
    self, S3BucketInfo, S3Connection, S3CreatePrefixRequest, S3DeleteObjectRequest, S3DownloadObjectRequest,
    S3DownloadObjectResult, S3GetObjectOptions, S3ListObjectsOptions, S3ListObjectsResult, S3ObjectContent,
    S3PresignGetRequest, S3PresignGetResult, S3PutObjectRequest, S3TransferProgress,
};

pub async fn s3_list_buckets_core(state: &AppState, connection_id: &str) -> Result<Vec<S3BucketInfo>, String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::list_buckets(&s3).await
}

pub async fn s3_list_objects_core(
    state: &AppState,
    connection_id: &str,
    options: S3ListObjectsOptions,
) -> Result<S3ListObjectsResult, String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::list_objects(&s3, options).await
}

pub async fn s3_get_object_core(
    state: &AppState,
    connection_id: &str,
    options: S3GetObjectOptions,
) -> Result<S3ObjectContent, String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::get_object(&s3, options).await
}

pub async fn s3_presign_get_core(
    state: &AppState,
    connection_id: &str,
    request: S3PresignGetRequest,
) -> Result<S3PresignGetResult, String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::presign_get(&s3, request).await
}

pub async fn s3_put_object_core(
    state: &AppState,
    connection_id: &str,
    request: S3PutObjectRequest,
) -> Result<(), String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::put_object(&s3, request).await
}

pub async fn s3_delete_object_core(
    state: &AppState,
    connection_id: &str,
    request: S3DeleteObjectRequest,
) -> Result<(), String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::delete_object(&s3, request).await
}

pub async fn s3_download_object_core(
    state: &AppState,
    connection_id: &str,
    request: S3DownloadObjectRequest,
) -> Result<S3DownloadObjectResult, String> {
    s3_download_object_with_progress(state, connection_id, request, |_| {}).await
}

pub async fn s3_download_object_with_progress<F>(
    state: &AppState,
    connection_id: &str,
    request: S3DownloadObjectRequest,
    on_progress: F,
) -> Result<S3DownloadObjectResult, String>
where
    F: FnMut(S3TransferProgress) + Send,
{
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::download_object_to_path_with_progress(&s3, connection_id, request, on_progress).await
}

pub async fn s3_create_prefix_core(
    state: &AppState,
    connection_id: &str,
    request: S3CreatePrefixRequest,
) -> Result<(), String> {
    let s3 = s3_connection(state, connection_id).await?;
    s3_driver::create_prefix(&s3, request).await
}

async fn s3_connection(state: &AppState, connection_id: &str) -> Result<S3Connection, String> {
    let pool_key = state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(&pool_key).ok_or("Connection not found")? {
        PoolKind::S3(s3) => Ok(s3.clone()),
        _ => Err("Not an S3 connection".to_string()),
    }
}
