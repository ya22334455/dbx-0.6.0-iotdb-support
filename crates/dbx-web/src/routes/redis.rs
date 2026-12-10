use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{Path, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use futures::stream::Stream;
use serde::Deserialize;
use serde::Serialize;
use tokio::sync::broadcast;

use crate::error::AppError;
use crate::state::WebState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisConnectionRequest {
    pub connection_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisScanRequest {
    pub connection_id: String,
    pub db: u32,
    pub cursor: u64,
    pub pattern: String,
    pub count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisValueScanRequest {
    pub connection_id: String,
    pub db: u32,
    pub cursor: u64,
    pub pattern: String,
    pub query: String,
    pub count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeyRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisRenameKeyRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
    pub new_key_raw: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisSetStringRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
    pub value: String,
    pub ttl: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisHashRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
    pub field: String,
    pub value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisListRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
    pub value: Option<String>,
    pub index: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisSetRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raw: String,
    pub member: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeysRequest {
    pub connection_id: String,
    pub db: u32,
    pub key_raws: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisDbRequest {
    pub connection_id: String,
    pub db: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisCommandRequest {
    pub connection_id: String,
    pub db: u32,
    pub command: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisMonitorRequest {
    pub connection_id: String,
    pub seconds: u64,
}

pub async fn list_databases(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::redis_ops::redis_list_databases_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn scan_keys(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisScanRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_scan_keys_core(
        &state.app,
        &req.connection_id,
        req.db,
        req.cursor,
        &req.pattern,
        req.count,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn scan_values(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisValueScanRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_scan_values_core(
        &state.app,
        &req.connection_id,
        req.db,
        req.cursor,
        &req.pattern,
        &req.query,
        req.count,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn get_value(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisKeyRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_get_value_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn set_string(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisSetStringRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_set_string_in_db_core(
        &state.app,
        &req.connection_id,
        req.db,
        &req.key_raw,
        &req.value,
        req.ttl,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_key(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisKeyRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_delete_key_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn rename_key(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisRenameKeyRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_rename_key_in_db_core(
        &state.app,
        &req.connection_id,
        req.db,
        &req.key_raw,
        &req.new_key_raw,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn hash_set(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisHashRequest>,
) -> Result<Json<()>, AppError> {
    let value = req.value.as_deref().unwrap_or("");
    dbx_core::redis_ops::redis_hash_set_in_db_core(
        &state.app,
        &req.connection_id,
        req.db,
        &req.key_raw,
        &req.field,
        value,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn hash_del(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisHashRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_hash_del_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, &req.field)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn list_push(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisListRequest>,
) -> Result<Json<()>, AppError> {
    let value = req.value.as_deref().unwrap_or("");
    dbx_core::redis_ops::redis_list_push_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, value)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn list_set(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisListRequest>,
) -> Result<Json<()>, AppError> {
    let index = req.index.unwrap_or(0);
    let value = req.value.as_deref().unwrap_or("");
    dbx_core::redis_ops::redis_list_set_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, index, value)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn list_remove(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisListRequest>,
) -> Result<Json<()>, AppError> {
    let index = req.index.unwrap_or(0);
    dbx_core::redis_ops::redis_list_remove_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, index)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn set_add(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisSetRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_set_add_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, &req.member)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn set_remove(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisSetRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_set_remove_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raw, &req.member)
        .await
        .map_err(AppError)?;
    Ok(Json(()))
}

pub async fn delete_keys(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisKeysRequest>,
) -> Result<Json<u64>, AppError> {
    let result =
        dbx_core::redis_ops::redis_delete_keys_in_db_core(&state.app, &req.connection_id, req.db, &req.key_raws)
            .await
            .map_err(AppError)?;
    Ok(Json(result))
}

pub async fn flush_db(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisDbRequest>,
) -> Result<Json<()>, AppError> {
    dbx_core::redis_ops::redis_flush_db_core(&state.app, &req.connection_id, req.db).await.map_err(AppError)?;
    Ok(Json(()))
}

pub async fn monitor_sample(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisMonitorRequest>,
) -> Result<Json<Vec<String>>, AppError> {
    let lines = dbx_core::redis_ops::redis_monitor_sample_core(&state.app, &req.connection_id, req.seconds)
        .await
        .map_err(AppError)?;
    Ok(Json(lines))
}

pub async fn execute_command(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisCommandRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_execute_command_core(&state.app, &req.connection_id, req.db, &req.command)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisCopyKeysRequest {
    pub source_connection_id: String,
    pub source_db: u32,
    pub target_connection_id: String,
    pub target_db: u32,
    pub key_raws: Vec<String>,
    pub preserve_ttl: bool,
    pub overwrite: bool,
}

pub async fn copy_keys(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisCopyKeysRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_copy_keys_core(
        &state.app,
        &req.source_connection_id,
        req.source_db,
        &req.target_connection_id,
        req.target_db,
        &req.key_raws,
        req.preserve_ttl,
        req.overwrite,
    )
    .await
    .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisSlowlogRequest {
    pub connection_id: String,
    pub count: i64,
}

pub async fn slowlog_get(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisSlowlogRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_slowlog_get_core(&state.app, &req.connection_id, req.count)
        .await
        .map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn slowlog_len(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_slowlog_len_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn client_list(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = dbx_core::redis_ops::redis_client_list_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

pub async fn cluster_overview(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisConnectionRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result =
        dbx_core::redis_ops::redis_cluster_overview_core(&state.app, &req.connection_id).await.map_err(AppError)?;
    Ok(Json(serde_json::to_value(result).map_err(|e| AppError(e.to_string()))?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisLiveStartRequest {
    pub connection_id: String,
    pub session_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisLiveStopRequest {
    pub session_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisPubsubStartRequest {
    pub connection_id: String,
    pub session_id: String,
    pub channels: String,
    pub patterns: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisPublishRequest {
    pub connection_id: String,
    pub channel: String,
    pub message: String,
}

struct RedisLiveHub {
    tx: broadcast::Sender<String>,
    replay: Mutex<VecDeque<(u64, String)>>,
    seq: AtomicU64,
}

fn redis_live_hubs() -> &'static Mutex<HashMap<String, Arc<RedisLiveHub>>> {
    static HUBS: OnceLock<Mutex<HashMap<String, Arc<RedisLiveHub>>>> = OnceLock::new();
    HUBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn insert_live_hub(session_id: &str) -> Result<(), String> {
    let (tx, _) = broadcast::channel(512);
    let hub = Arc::new(RedisLiveHub { tx, replay: Mutex::new(VecDeque::new()), seq: AtomicU64::new(0) });
    let mut hubs = redis_live_hubs().lock().map_err(|_| "Redis live session lock failed".to_string())?;
    if hubs.contains_key(session_id) {
        return Err("Redis live session already exists".to_string());
    }
    hubs.insert(session_id.to_string(), hub);
    Ok(())
}

fn remove_live_hub(session_id: &str) {
    if let Ok(mut hubs) = redis_live_hubs().lock() {
        hubs.remove(session_id);
    }
}

fn push_live_event(session_id: &str, event: &impl Serialize) {
    let hub = {
        let Ok(hubs) = redis_live_hubs().lock() else {
            return;
        };
        hubs.get(session_id).cloned()
    };
    let Some(hub) = hub else {
        return;
    };
    let seq = hub.seq.fetch_add(1, Ordering::Relaxed) + 1;
    let mut value = serde_json::to_value(event).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert("seq".to_string(), serde_json::json!(seq));
    }
    let data = value.to_string();
    if let Ok(mut replay) = hub.replay.lock() {
        replay.push_back((seq, data.clone()));
        while replay.len() > 200 {
            replay.pop_front();
        }
    }
    let _ = hub.tx.send(data);
}

fn live_event_stream(
    replay: VecDeque<(u64, String)>,
    mut rx: broadcast::Receiver<String>,
) -> Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>> {
    let stream = async_stream::stream! {
        let mut seen = replay.back().map(|(seq, _)| *seq).unwrap_or(0);
        for (_seq, data) in replay {
            yield Ok(Event::default().data(data));
        }
        loop {
            match rx.recv().await {
                Ok(data) => {
                    let seq = serde_json::from_str::<serde_json::Value>(&data)
                        .ok()
                        .and_then(|value| value.get("seq").and_then(|item| item.as_u64()))
                        .unwrap_or(0);
                    if seq <= seen {
                        continue;
                    }
                    seen = seq;
                    yield Ok(Event::default().data(data));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    };
    Sse::new(stream).keep_alive(KeepAlive::default())
}

fn open_live_stream(
    session_id: &str,
) -> Result<Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>, AppError> {
    let hub = {
        let hubs = redis_live_hubs().lock().map_err(|err| AppError(err.to_string()))?;
        hubs.get(session_id).cloned().ok_or_else(|| AppError("Redis live session not found".to_string()))?
    };
    let rx = hub.tx.subscribe();
    let replay = hub.replay.lock().map_err(|err| AppError(err.to_string()))?.clone();
    Ok(live_event_stream(replay, rx))
}

pub async fn monitor_start(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisLiveStartRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let session_id = req.session_id.trim().to_string();
    insert_live_hub(&session_id).map_err(AppError)?;
    let session_for_events = session_id.clone();
    let started =
        dbx_core::redis_live::redis_monitor_start(&state.app, &req.connection_id, &session_id, move |event| {
            let terminal = event.status == "stopped" || event.status == "error";
            push_live_event(&session_for_events, &event);
            if terminal {
                remove_live_hub(&session_for_events);
            }
        })
        .await;
    match started {
        Ok(info) => Ok(Json(serde_json::to_value(info).map_err(|err| AppError(err.to_string()))?)),
        Err(error) => {
            remove_live_hub(&session_id);
            Err(AppError(error))
        }
    }
}

pub async fn monitor_stop(Json(req): Json<RedisLiveStopRequest>) -> Result<Json<serde_json::Value>, AppError> {
    let stopped = dbx_core::redis_live::stop_redis_live_session(req.session_id.trim()).await;
    Ok(Json(serde_json::json!({ "stopped": stopped })))
}

pub async fn monitor_events(
    Path(session_id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>, AppError> {
    open_live_stream(session_id.trim())
}

pub async fn pubsub_start(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisPubsubStartRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let session_id = req.session_id.trim().to_string();
    insert_live_hub(&session_id).map_err(AppError)?;
    let session_for_events = session_id.clone();
    let started = dbx_core::redis_live::redis_pubsub_start(
        &state.app,
        &req.connection_id,
        &session_id,
        &req.channels,
        &req.patterns,
        move |event| {
            let terminal = event.status == "stopped" || event.status == "error";
            push_live_event(&session_for_events, &event);
            if terminal {
                remove_live_hub(&session_for_events);
            }
        },
    )
    .await;
    match started {
        Ok(info) => Ok(Json(serde_json::to_value(info).map_err(|err| AppError(err.to_string()))?)),
        Err(error) => {
            remove_live_hub(&session_id);
            Err(AppError(error))
        }
    }
}

pub async fn pubsub_stop(Json(req): Json<RedisLiveStopRequest>) -> Result<Json<serde_json::Value>, AppError> {
    let stopped = dbx_core::redis_live::stop_redis_live_session(req.session_id.trim()).await;
    Ok(Json(serde_json::json!({ "stopped": stopped })))
}

pub async fn pubsub_events(
    Path(session_id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>, AppError> {
    open_live_stream(session_id.trim())
}

pub async fn publish(
    State(state): State<Arc<WebState>>,
    Json(req): Json<RedisPublishRequest>,
) -> Result<Json<i64>, AppError> {
    let subscribers =
        dbx_core::redis_live::redis_publish_core(&state.app, &req.connection_id, &req.channel, &req.message)
            .await
            .map_err(AppError)?;
    Ok(Json(subscribers))
}
