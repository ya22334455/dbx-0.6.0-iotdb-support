use crate::connection::{AppState, PoolKind};
use crate::db::prometheus_driver::{
    self, PrometheusBuildInfo, PrometheusConnection, PrometheusQueryRequest, PrometheusQueryResult, PrometheusTarget,
};

pub async fn prometheus_build_info_core(state: &AppState, connection_id: &str) -> Result<PrometheusBuildInfo, String> {
    let conn = prometheus_connection(state, connection_id).await?;
    prometheus_driver::build_info(&conn).await
}

pub async fn prometheus_list_targets_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<PrometheusTarget>, String> {
    let conn = prometheus_connection(state, connection_id).await?;
    prometheus_driver::list_targets(&conn).await
}

pub async fn prometheus_instant_query_core(
    state: &AppState,
    connection_id: &str,
    request: PrometheusQueryRequest,
) -> Result<PrometheusQueryResult, String> {
    let conn = prometheus_connection(state, connection_id).await?;
    prometheus_driver::instant_query(&conn, request).await
}

async fn prometheus_connection(state: &AppState, connection_id: &str) -> Result<PrometheusConnection, String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Prometheus(conn) => Ok(conn.clone()),
        _ => Err("Not a Prometheus connection".to_string()),
    }
}
