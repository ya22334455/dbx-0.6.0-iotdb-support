use std::sync::Arc;

use tauri::State;

use crate::commands::connection::AppState;
use dbx_core::db::prometheus_driver::{
    PrometheusBuildInfo, PrometheusQueryRequest, PrometheusQueryResult, PrometheusTarget,
};

#[tauri::command]
pub async fn prometheus_build_info(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<PrometheusBuildInfo, String> {
    dbx_core::prometheus_ops::prometheus_build_info_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn prometheus_list_targets(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
) -> Result<Vec<PrometheusTarget>, String> {
    dbx_core::prometheus_ops::prometheus_list_targets_core(&state, &connection_id).await
}

#[tauri::command]
pub async fn prometheus_instant_query(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: PrometheusQueryRequest,
) -> Result<PrometheusQueryResult, String> {
    dbx_core::prometheus_ops::prometheus_instant_query_core(&state, &connection_id, request).await
}
