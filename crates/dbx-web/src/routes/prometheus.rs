use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::prometheus_driver::PrometheusQueryRequest;
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrometheusConnectionIdBody {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrometheusQueryBody {
    pub connection_id: String,
    pub request: PrometheusQueryRequest,
}

pub async fn build_info(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PrometheusConnectionIdBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::prometheus_ops::prometheus_build_info_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_targets(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PrometheusConnectionIdBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::prometheus_ops::prometheus_list_targets_core(&state.app, &req.connection_id)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn instant_query(
    State(state): State<Arc<WebState>>,
    Json(req): Json<PrometheusQueryBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::prometheus_ops::prometheus_instant_query_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
