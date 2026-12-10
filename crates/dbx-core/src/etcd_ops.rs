use std::sync::Arc;

use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::connection::{AppState, PoolKind};
use crate::db::etcd_driver::{
    self, EtcdConnection, EtcdDeleteRequest, EtcdDeleteResult, EtcdKv, EtcdListResult, EtcdPutRequest, EtcdWatchEvent,
    EtcdWatchInfo, EtcdWatchRequest,
};

pub async fn etcd_list_keys_core(
    state: &AppState,
    connection_id: &str,
    prefix: String,
) -> Result<EtcdListResult, String> {
    let conn = etcd_connection(state, connection_id).await?;
    etcd_driver::list_keys(&conn, &prefix).await
}

pub async fn etcd_get_key_core(state: &AppState, connection_id: &str, key: String) -> Result<EtcdKv, String> {
    let conn = etcd_connection(state, connection_id).await?;
    etcd_driver::get_key(&conn, &key).await
}

pub async fn etcd_put_key_core(state: &AppState, connection_id: &str, request: EtcdPutRequest) -> Result<(), String> {
    let conn = etcd_connection(state, connection_id).await?;
    etcd_driver::put_key(&conn, request).await
}

pub async fn etcd_delete_key_core(
    state: &AppState,
    connection_id: &str,
    request: EtcdDeleteRequest,
) -> Result<EtcdDeleteResult, String> {
    let conn = etcd_connection(state, connection_id).await?;
    etcd_driver::delete_key(&conn, request).await
}

pub async fn etcd_watch_core<F>(
    state: Arc<AppState>,
    connection_id: String,
    request: EtcdWatchRequest,
    cancel_token: CancellationToken,
    mut emit: F,
    ready: Option<oneshot::Sender<Result<EtcdWatchInfo, String>>>,
) -> Result<(), String>
where
    F: FnMut(EtcdWatchEvent) + Send + 'static,
{
    let mut ready = ready;
    let conn = match etcd_connection(&state, &connection_id).await {
        Ok(connection) => connection,
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };
    let (key, mut watcher, mut stream) = match etcd_driver::start_watch(&conn, &request.key, request.mode).await {
        Ok(watch) => watch,
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };
    let info = EtcdWatchInfo {
        watch_id: request.watch_id,
        connection_id,
        key,
        mode: request.mode,
        started_at_ms: chrono::Utc::now().timestamp_millis(),
    };
    send_watch_ready(&mut ready, Ok(info.clone()));
    emit(EtcdWatchEvent::started(&info));

    loop {
        tokio::select! {
            _ = cancel_token.cancelled() => {
                let _ = watcher.cancel().await;
                emit(EtcdWatchEvent::stopped(&info));
                return Ok(());
            }
            next = stream.message() => {
                match next {
                    Ok(Some(resp)) => {
                        let header_revision = resp.header().map(|header| header.revision());
                        for event in resp.events() {
                            emit(EtcdWatchEvent::changed(&info, event, header_revision));
                        }
                        if resp.canceled() {
                            return Err(etcd_driver::format_watch_cancel_error(
                                resp.cancel_reason(),
                                resp.compact_revision(),
                            ));
                        }
                    }
                    Ok(None) => {
                        emit(EtcdWatchEvent::stopped(&info));
                        return Ok(());
                    }
                    Err(error) => {
                        return Err(format!("etcd watch stream failed: {error}"));
                    }
                }
            }
        }
    }
}

async fn etcd_connection(state: &AppState, connection_id: &str) -> Result<EtcdConnection, String> {
    state.get_or_create_pool(connection_id, None).await.map(|_| ())?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Etcd(conn) => Ok(conn.clone()),
        _ => Err("Not an etcd connection".to_string()),
    }
}

fn send_watch_ready(
    ready: &mut Option<oneshot::Sender<Result<EtcdWatchInfo, String>>>,
    result: Result<EtcdWatchInfo, String>,
) {
    if let Some(sender) = ready.take() {
        let _ = sender.send(result);
    }
}
