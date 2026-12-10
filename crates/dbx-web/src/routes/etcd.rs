use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::etcd_driver::{EtcdDeleteRequest, EtcdPutRequest};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtcdListBody {
    pub connection_id: String,
    pub prefix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtcdGetBody {
    pub connection_id: String,
    pub key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtcdPutBody {
    pub connection_id: String,
    pub request: EtcdPutRequest,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtcdDeleteBody {
    pub connection_id: String,
    pub request: EtcdDeleteRequest,
}

pub async fn list_keys(
    State(state): State<Arc<WebState>>,
    Json(req): Json<EtcdListBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::etcd_ops::etcd_list_keys_core(&state.app, &req.connection_id, req.prefix).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn get_key(
    State(state): State<Arc<WebState>>,
    Json(req): Json<EtcdGetBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::etcd_ops::etcd_get_key_core(&state.app, &req.connection_id, req.key).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn put_key(State(state): State<Arc<WebState>>, Json(req): Json<EtcdPutBody>) -> Result<Json<()>, AppError> {
    dbx_core::etcd_ops::etcd_put_key_core(&state.app, &req.connection_id, req.request).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_key(
    State(state): State<Arc<WebState>>,
    Json(req): Json<EtcdDeleteBody>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::etcd_ops::etcd_delete_key_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}
