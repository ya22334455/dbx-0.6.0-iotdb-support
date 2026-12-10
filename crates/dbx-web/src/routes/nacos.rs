use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use dbx_core::db::nacos_driver::{NacosConfigMutation, NacosConfigQuery};
use serde::Deserialize;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosServiceRequest {
    pub connection_id: String,
    pub namespace_id: Option<String>,
    pub group_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosInstanceRequest {
    pub connection_id: String,
    pub namespace_id: Option<String>,
    pub group_name: Option<String>,
    pub service_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosConfigListRequest {
    pub connection_id: String,
    pub query: NacosConfigQuery,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosConfigGetRequest {
    pub connection_id: String,
    pub namespace_id: Option<String>,
    pub data_id: String,
    pub group: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NacosConfigPublishRequest {
    pub connection_id: String,
    pub request: NacosConfigMutation,
}

pub async fn reconnect(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConnectionRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::nacos_ops::nacos_reconnect_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn list_namespaces(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::nacos_ops::nacos_list_namespaces_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_services(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosServiceRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::nacos_ops::nacos_list_services_core(
        &state.app,
        &req.connection_id,
        req.namespace_id.as_deref(),
        req.group_name.as_deref(),
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_instances(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosInstanceRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::nacos_ops::nacos_list_instances_core(
        &state.app,
        &req.connection_id,
        req.namespace_id.as_deref(),
        req.group_name.as_deref(),
        &req.service_name,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn list_configs(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConfigListRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::nacos_ops::nacos_list_configs_core(&state.app, &req.connection_id, req.query)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn get_config(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConfigGetRequest>,
) -> Result<Json<String>, AppError> {
    let result = dbx_core::nacos_ops::nacos_get_config_core(
        &state.app,
        &req.connection_id,
        req.namespace_id.as_deref(),
        &req.data_id,
        &req.group,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(result))
}

pub async fn publish_config(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConfigPublishRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::nacos_ops::nacos_publish_config_core(&state.app, &req.connection_id, req.request)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_config(
    State(state): State<Arc<WebState>>,
    Json(req): Json<NacosConfigGetRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::nacos_ops::nacos_delete_config_core(
        &state.app,
        &req.connection_id,
        req.namespace_id.as_deref(),
        &req.data_id,
        &req.group,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}
