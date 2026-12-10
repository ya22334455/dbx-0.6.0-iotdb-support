use std::sync::Arc;

use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::connection::{AppState, PoolKind};
use crate::db::zookeeper_driver::{
    self, ZooKeeperConnection, ZooKeeperCreateNodeRequest, ZooKeeperExportPayload, ZooKeeperImportRequest,
    ZooKeeperImportResult, ZooKeeperNodeData, ZooKeeperNodeInfo, ZooKeeperNodeStat, ZooKeeperSetDataRequest,
    ZooKeeperWatchEvent, ZooKeeperWatchInfo, ZooKeeperWatchRequest,
};

pub async fn zookeeper_list_children_core(
    state: &AppState,
    connection_id: &str,
    path: &str,
) -> Result<ZooKeeperNodeInfo, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::list_children(&zookeeper, path).await
}

pub async fn zookeeper_get_data_core(
    state: &AppState,
    connection_id: &str,
    path: &str,
) -> Result<ZooKeeperNodeData, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::get_data(&zookeeper, path).await
}

pub async fn zookeeper_set_data_core(
    state: &AppState,
    connection_id: &str,
    request: ZooKeeperSetDataRequest,
) -> Result<ZooKeeperNodeStat, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::set_data(&zookeeper, request).await
}

pub async fn zookeeper_create_node_core(
    state: &AppState,
    connection_id: &str,
    request: ZooKeeperCreateNodeRequest,
) -> Result<ZooKeeperNodeStat, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::create_node(&zookeeper, request).await
}

pub async fn zookeeper_delete_node_core(
    state: &AppState,
    connection_id: &str,
    path: &str,
    expected_version: Option<i32>,
) -> Result<(), String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::delete_node(&zookeeper, path, expected_version).await
}

pub async fn zookeeper_export_subtree_core(
    state: &AppState,
    connection_id: &str,
    path: &str,
) -> Result<ZooKeeperExportPayload, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::export_subtree(&zookeeper, path).await
}

pub async fn zookeeper_import_nodes_core(
    state: &AppState,
    connection_id: &str,
    request: ZooKeeperImportRequest,
) -> Result<ZooKeeperImportResult, String> {
    let zookeeper = zookeeper_connection(state, connection_id).await?;
    zookeeper_driver::import_nodes(&zookeeper, request).await
}

pub async fn zookeeper_watch_core<F>(
    state: Arc<AppState>,
    connection_id: String,
    request: ZooKeeperWatchRequest,
    cancel_token: CancellationToken,
    mut emit: F,
    ready: Option<oneshot::Sender<Result<ZooKeeperWatchInfo, String>>>,
) -> Result<(), String>
where
    F: FnMut(ZooKeeperWatchEvent) + Send + 'static,
{
    let mut ready = ready;
    let zookeeper = match zookeeper_connection(&state, &connection_id).await {
        Ok(connection) => connection,
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };
    let (path, mut watcher) = match zookeeper_driver::start_watch(&zookeeper, &request.path, request.mode).await {
        Ok(watcher) => watcher,
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };
    let info = ZooKeeperWatchInfo {
        watch_id: request.watch_id,
        connection_id,
        path,
        mode: request.mode,
        started_at_ms: chrono::Utc::now().timestamp_millis(),
    };
    send_watch_ready(&mut ready, Ok(info.clone()));
    emit(ZooKeeperWatchEvent::started(&info));
    loop {
        tokio::select! {
            _ = cancel_token.cancelled() => {
                emit(ZooKeeperWatchEvent::stopped(&info));
                return Ok(());
            }
            event = watcher.changed() => {
                let terminal = zookeeper_driver::is_terminal_watch_event(&event);
                emit(ZooKeeperWatchEvent::changed(&info, event));
                if terminal {
                    return Ok(());
                }
            }
        }
    }
}

async fn zookeeper_connection(state: &AppState, connection_id: &str) -> Result<ZooKeeperConnection, String> {
    state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::ZooKeeper(zookeeper) => Ok(zookeeper.clone()),
        _ => Err("Not a ZooKeeper connection".to_string()),
    }
}

fn send_watch_ready(
    ready: &mut Option<oneshot::Sender<Result<ZooKeeperWatchInfo, String>>>,
    result: Result<ZooKeeperWatchInfo, String>,
) {
    if let Some(sender) = ready.take() {
        let _ = sender.send(result);
    }
}
