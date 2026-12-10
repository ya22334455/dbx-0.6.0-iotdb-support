use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::iotdb_ops::{
    IotdbCreateAlignedTimeseriesRequest, IotdbCreateTimeseriesRequest, IotdbCsvImportRequest, IotdbDeleteDataRequest,
    IotdbInsertRecordRequest, IotdbPreviewRequest, IotdbSetTtlRequest,
};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbMetadataRequest {
    pub connection_id: String,
    pub prefix: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbPreviewRequestBody {
    pub connection_id: String,
    pub request: IotdbPreviewRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCreateTimeseriesRequestBody {
    pub connection_id: String,
    pub request: IotdbCreateTimeseriesRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCreateAlignedTimeseriesRequestBody {
    pub connection_id: String,
    pub request: IotdbCreateAlignedTimeseriesRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbDeleteTimeseriesRequestBody {
    pub connection_id: String,
    pub path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbInsertRecordRequestBody {
    pub connection_id: String,
    pub request: IotdbInsertRecordRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbDeleteDataRequestBody {
    pub connection_id: String,
    pub request: IotdbDeleteDataRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbSetTtlRequestBody {
    pub connection_id: String,
    pub request: IotdbSetTtlRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbImportCsvRequestBody {
    pub connection_id: String,
    pub request: IotdbCsvImportRequest,
}

pub async fn list_databases(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::iotdb_ops::iotdb_list_databases_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_devices(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbMetadataRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_list_devices_core(
        &state.app,
        &req.connection_id,
        req.prefix.as_deref(),
        req.limit,
        req.offset,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_timeseries(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbMetadataRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_list_timeseries_core(
        &state.app,
        &req.connection_id,
        req.prefix.as_deref(),
        req.limit,
        req.offset,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn preview_data(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbPreviewRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_preview_data_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_timeseries(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbCreateTimeseriesRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_create_timeseries_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn create_aligned_timeseries(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbCreateAlignedTimeseriesRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_create_aligned_timeseries_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn delete_timeseries(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbDeleteTimeseriesRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_delete_timeseries_core(&state.app, &req.connection_id, &req.path)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn insert_record(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbInsertRecordRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_insert_record_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn delete_data(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbDeleteDataRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_delete_data_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn set_ttl(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbSetTtlRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::iotdb_ops::iotdb_set_ttl_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn import_csv(
    State(state): State<Arc<WebState>>,
    Json(req): Json<IotdbImportCsvRequestBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::iotdb_ops::iotdb_import_csv_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
