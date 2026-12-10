use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db;
use dbx_core::iotdb_ops::{
    IotdbCreateAlignedTimeseriesRequest, IotdbCreateTimeseriesRequest, IotdbCsvImportRequest, IotdbCsvImportSummary,
    IotdbDatabaseInfo, IotdbDeleteDataRequest, IotdbDeviceInfo, IotdbInsertRecordRequest, IotdbPreviewRequest,
    IotdbPreviewResponse, IotdbSetTtlRequest, IotdbTimeseriesInfo,
};

#[tauri::command]
pub async fn iotdb_list_databases(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<IotdbDatabaseInfo>, String> {
    dbx_core::iotdb_ops::iotdb_list_databases_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn iotdb_list_devices(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    prefix: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<IotdbDeviceInfo>, String> {
    dbx_core::iotdb_ops::iotdb_list_devices_core(&state, &connection_id, prefix.as_deref(), limit, offset).await
}

#[tauri::command]
pub async fn iotdb_list_timeseries(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    prefix: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<IotdbTimeseriesInfo>, String> {
    dbx_core::iotdb_ops::iotdb_list_timeseries_core(&state, &connection_id, prefix.as_deref(), limit, offset).await
}

#[tauri::command]
pub async fn iotdb_preview_data(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbPreviewRequest,
) -> Result<IotdbPreviewResponse, String> {
    dbx_core::iotdb_ops::iotdb_preview_data_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_create_timeseries(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbCreateTimeseriesRequest,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_create_timeseries_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_delete_timeseries(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    path: String,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_delete_timeseries_core(&state, &connection_id, &path).await
}

#[tauri::command]
pub async fn iotdb_create_aligned_timeseries(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbCreateAlignedTimeseriesRequest,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_create_aligned_timeseries_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_insert_record(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbInsertRecordRequest,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_insert_record_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_delete_data(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbDeleteDataRequest,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_delete_data_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_set_ttl(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbSetTtlRequest,
) -> Result<db::QueryResult, String> {
    dbx_core::iotdb_ops::iotdb_set_ttl_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn iotdb_import_csv(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: IotdbCsvImportRequest,
) -> Result<IotdbCsvImportSummary, String> {
    dbx_core::iotdb_ops::iotdb_import_csv_core(&state, &connection_id, request).await
}
