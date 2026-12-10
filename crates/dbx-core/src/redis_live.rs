use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures::StreamExt;
use tokio::sync::{oneshot, Mutex};
use tokio_util::sync::CancellationToken;

use crate::connection::AppState;
use crate::db::redis_driver::{self, RedisStreamTarget};
use crate::models::connection::DatabaseType;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RedisLiveSessionInfo {
    pub session_id: String,
    pub endpoint: String,
    pub entry_only: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RedisMonitorEvent {
    pub session_id: String,
    pub connection_id: String,
    pub status: String,
    pub line: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RedisPubsubEvent {
    pub session_id: String,
    pub connection_id: String,
    pub status: String,
    pub channel: Option<String>,
    pub pattern: Option<String>,
    pub payload: Option<String>,
    pub error: Option<String>,
}

enum RedisLiveExit {
    StartupFailed,
    Stopped,
    Failed(String),
}

static LIVE_SESSIONS: OnceLock<Mutex<HashMap<String, CancellationToken>>> = OnceLock::new();

fn live_sessions() -> &'static Mutex<HashMap<String, CancellationToken>> {
    LIVE_SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn parse_subscribe_items(raw: &str) -> Result<Vec<String>, String> {
    let mut items = Vec::new();
    for item in raw.split([',', ';', '\n', '\r', ' ', '\t']) {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if item.len() > 256 {
            return Err("Redis channel name is too long".to_string());
        }
        if !items.iter().any(|existing: &String| existing == item) {
            items.push(item.to_string());
        }
        if items.len() > 32 {
            return Err("At most 32 Redis channels or patterns".to_string());
        }
    }
    Ok(items)
}

fn validate_session_id(session_id: &str) -> Result<(), String> {
    if (8..=64).contains(&session_id.len())
        && session_id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        Ok(())
    } else {
        Err("Redis live session id is invalid".to_string())
    }
}

async fn register_session(session_id: &str) -> Result<CancellationToken, String> {
    validate_session_id(session_id)?;
    let token = CancellationToken::new();
    let mut sessions = live_sessions().lock().await;
    if sessions.contains_key(session_id) {
        return Err(format!("Redis live session '{session_id}' already exists"));
    }
    sessions.insert(session_id.to_string(), token.clone());
    Ok(token)
}

pub async fn stop_redis_live_session(session_id: &str) -> bool {
    let token = live_sessions().lock().await.remove(session_id.trim());
    if let Some(token) = token {
        token.cancel();
        true
    } else {
        false
    }
}

async fn finish_session(session_id: &str) {
    if let Some(token) = live_sessions().lock().await.remove(session_id) {
        token.cancel();
    }
}

async fn redis_stream_target(state: &AppState, connection_id: &str) -> Result<RedisStreamTarget, String> {
    let config = {
        let configs = state.configs.read().await;
        configs.get(connection_id).cloned().ok_or_else(|| "Connection not found".to_string())?
    };
    if config.db_type != DatabaseType::Redis {
        return Err("Not a Redis connection".to_string());
    }

    let (host, port, entry_only) = if config.uses_redis_sentinel() {
        let master = redis_driver::sentinel_master_endpoint(&config).await?;
        (master.host, master.port, false)
    } else {
        let (host, port) = state.connection_host_port(connection_id, &config).await?;
        (host, port, config.uses_redis_cluster())
    };

    Ok(RedisStreamTarget {
        host,
        port,
        tls: config.ssl,
        tls_insecure: config.redis_tls_insecure(),
        username: config.username,
        password: config.password,
        entry_only,
    })
}

pub async fn redis_monitor_start<F>(
    state: &AppState,
    connection_id: &str,
    session_id: &str,
    on_event: F,
) -> Result<RedisLiveSessionInfo, String>
where
    F: Fn(RedisMonitorEvent) + Send + Sync + 'static,
{
    let session_id = session_id.trim().to_string();
    validate_session_id(&session_id)?;
    let connection_id = connection_id.to_string();
    let target = redis_stream_target(state, &connection_id).await?;
    let token = register_session(&session_id).await?;
    let info = RedisLiveSessionInfo {
        session_id: session_id.clone(),
        endpoint: target.endpoint_label(),
        entry_only: target.entry_only,
    };
    let (ready_tx, ready_rx) = oneshot::channel();
    let on_event = Arc::new(on_event);
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = stop.clone();
        let token = token.clone();
        tokio::spawn(async move {
            token.cancelled().await;
            stop.store(true, Ordering::Relaxed);
        });
    }

    let on_event_task = on_event.clone();
    let session_for_task = session_id.clone();
    let connection_for_task = connection_id.clone();
    tokio::spawn(async move {
        let on_line_event = on_event_task.clone();
        let session_for_line = session_for_task.clone();
        let connection_for_line = connection_for_task.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let mut ready_tx = Some(ready_tx);
            let (mut connection, prelude) = match redis_driver::monitor_attach(&target) {
                Ok(attached) => attached,
                Err(error) => {
                    if let Some(tx) = ready_tx.take() {
                        let _ = tx.send(Err(error.clone()));
                    }
                    return RedisLiveExit::StartupFailed;
                }
            };
            if stop.load(Ordering::Relaxed) {
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.send(Err("Redis monitor stopped".to_string()));
                }
                return RedisLiveExit::StartupFailed;
            }
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Ok(()));
            }
            if let Some(line) = prelude {
                on_line_event(monitor_line(&session_for_line, &connection_for_line, line));
            }
            match redis_driver::monitor_read(&mut connection, &stop, |line| {
                on_line_event(monitor_line(&session_for_line, &connection_for_line, line));
            }) {
                Ok(()) => RedisLiveExit::Stopped,
                Err(error) => RedisLiveExit::Failed(error),
            }
        })
        .await;

        let exit = match outcome {
            Ok(exit) => exit,
            Err(error) => RedisLiveExit::Failed(error.to_string()),
        };
        match exit {
            RedisLiveExit::StartupFailed => {}
            RedisLiveExit::Stopped => on_event_task(RedisMonitorEvent {
                session_id: session_for_task.clone(),
                connection_id: connection_for_task.clone(),
                status: "stopped".to_string(),
                line: None,
                error: None,
            }),
            RedisLiveExit::Failed(error) => on_event_task(RedisMonitorEvent {
                session_id: session_for_task.clone(),
                connection_id: connection_for_task,
                status: "error".to_string(),
                line: None,
                error: Some(error),
            }),
        }
        finish_session(&session_for_task).await;
    });

    match tokio::time::timeout(Duration::from_secs(10), ready_rx).await {
        Ok(Ok(Ok(()))) => Ok(info),
        Ok(Ok(Err(error))) => {
            token.cancel();
            Err(error)
        }
        Ok(Err(_)) => {
            token.cancel();
            Err("Redis monitor stopped before it started".to_string())
        }
        Err(_) => {
            token.cancel();
            Err("Redis monitor startup timed out".to_string())
        }
    }
}

fn monitor_line(session_id: &str, connection_id: &str, line: String) -> RedisMonitorEvent {
    RedisMonitorEvent {
        session_id: session_id.to_string(),
        connection_id: connection_id.to_string(),
        status: "line".to_string(),
        line: Some(line),
        error: None,
    }
}

pub async fn redis_pubsub_start<F>(
    state: &AppState,
    connection_id: &str,
    session_id: &str,
    channels: &str,
    patterns: &str,
    on_event: F,
) -> Result<RedisLiveSessionInfo, String>
where
    F: Fn(RedisPubsubEvent) + Send + Sync + 'static,
{
    let session_id = session_id.trim().to_string();
    validate_session_id(&session_id)?;
    let channels = parse_subscribe_items(channels)?;
    let patterns = parse_subscribe_items(patterns)?;
    if channels.is_empty() && patterns.is_empty() {
        return Err("Subscribe to a Redis channel or pattern".to_string());
    }
    let connection_id = connection_id.to_string();
    let target = redis_stream_target(state, &connection_id).await?;
    let token = register_session(&session_id).await?;
    let info = RedisLiveSessionInfo {
        session_id: session_id.clone(),
        endpoint: target.endpoint_label(),
        entry_only: target.entry_only,
    };
    let (ready_tx, ready_rx) = oneshot::channel();
    let on_event = Arc::new(on_event);
    let on_event_task = on_event.clone();
    let session_for_task = session_id.clone();
    let connection_for_task = connection_id.clone();
    let cancel = token.clone();
    tokio::spawn(async move {
        let exit = pubsub_listen(
            target,
            channels,
            patterns,
            cancel,
            ready_tx,
            on_event_task.clone(),
            session_for_task.clone(),
            connection_for_task.clone(),
        )
        .await;
        match exit {
            RedisLiveExit::StartupFailed => {}
            RedisLiveExit::Stopped => on_event_task(RedisPubsubEvent {
                session_id: session_for_task.clone(),
                connection_id: connection_for_task,
                status: "stopped".to_string(),
                channel: None,
                pattern: None,
                payload: None,
                error: None,
            }),
            RedisLiveExit::Failed(error) => on_event_task(RedisPubsubEvent {
                session_id: session_for_task.clone(),
                connection_id: connection_for_task,
                status: "error".to_string(),
                channel: None,
                pattern: None,
                payload: None,
                error: Some(error),
            }),
        }
        finish_session(&session_for_task).await;
    });

    match tokio::time::timeout(Duration::from_secs(10), ready_rx).await {
        Ok(Ok(Ok(()))) => Ok(info),
        Ok(Ok(Err(error))) => {
            token.cancel();
            Err(error)
        }
        Ok(Err(_)) => {
            token.cancel();
            Err("Redis subscribe stopped before it started".to_string())
        }
        Err(_) => {
            token.cancel();
            Err("Redis subscribe startup timed out".to_string())
        }
    }
}

async fn pubsub_listen<F>(
    target: RedisStreamTarget,
    channels: Vec<String>,
    patterns: Vec<String>,
    cancel: CancellationToken,
    ready_tx: oneshot::Sender<Result<(), String>>,
    on_event: Arc<F>,
    session_id: String,
    connection_id: String,
) -> RedisLiveExit
where
    F: Fn(RedisPubsubEvent) + Send + Sync,
{
    let mut ready_tx = Some(ready_tx);
    let client = match redis_driver::stream_client(&target) {
        Ok(client) => client,
        Err(error) => {
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Err(error.clone()));
            }
            return RedisLiveExit::StartupFailed;
        }
    };
    let mut pubsub = match client.get_async_pubsub().await {
        Ok(pubsub) => pubsub,
        Err(error) => {
            let error = format!("Redis connection failed: {error}");
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Err(error.clone()));
            }
            return RedisLiveExit::StartupFailed;
        }
    };
    for channel in &channels {
        if let Err(error) = pubsub.subscribe(channel).await {
            let error = format!("Redis subscribe failed: {error}");
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Err(error.clone()));
            }
            return RedisLiveExit::StartupFailed;
        }
    }
    for pattern in &patterns {
        if let Err(error) = pubsub.psubscribe(pattern).await {
            let error = format!("Redis subscribe failed: {error}");
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Err(error.clone()));
            }
            return RedisLiveExit::StartupFailed;
        }
    }
    if cancel.is_cancelled() {
        if let Some(tx) = ready_tx.take() {
            let _ = tx.send(Err("Redis subscribe stopped".to_string()));
        }
        return RedisLiveExit::StartupFailed;
    }
    if let Some(tx) = ready_tx.take() {
        let _ = tx.send(Ok(()));
    }

    let mut stream = pubsub.into_on_message();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return RedisLiveExit::Stopped,
            message = stream.next() => {
                let Some(message) = message else {
                    return RedisLiveExit::Stopped;
                };
                let pattern = message.get_pattern::<Option<String>>().ok().flatten();
                on_event(RedisPubsubEvent {
                    session_id: session_id.clone(),
                    connection_id: connection_id.clone(),
                    status: "message".to_string(),
                    channel: Some(message.get_channel_name().to_string()),
                    pattern,
                    payload: Some(redis_driver::display_redis_payload(message.get_payload_bytes())),
                    error: None,
                });
            }
        }
    }
}

pub async fn redis_publish_core(
    state: &AppState,
    connection_id: &str,
    channel: &str,
    message: &str,
) -> Result<i64, String> {
    let channel = channel.trim();
    if channel.is_empty() {
        return Err("Redis channel is required".to_string());
    }
    if channel.len() > 256 {
        return Err("Redis channel name is too long".to_string());
    }
    if message.len() > 256 * 1024 {
        return Err("Redis publish payload is too large".to_string());
    }
    let target = redis_stream_target(state, connection_id).await?;
    let client = redis_driver::stream_client(&target)?;
    let mut connection = tokio::time::timeout(Duration::from_secs(10), client.get_multiplexed_async_connection())
        .await
        .map_err(|_| "Redis connection timed out (10s)".to_string())?
        .map_err(|err| format!("Redis connection failed: {err}"))?;
    redis::cmd("PUBLISH")
        .arg(channel)
        .arg(message)
        .query_async(&mut connection)
        .await
        .map_err(|err| format!("Redis publish failed: {err}"))
}

#[cfg(test)]
mod tests {
    use super::{parse_subscribe_items, register_session, stop_redis_live_session, validate_session_id};

    #[test]
    fn parses_subscribe_lists_and_rejects_oversized_names() {
        assert_eq!(
            parse_subscribe_items(" orders, cache:invalidate \nuser:* ").unwrap(),
            vec!["orders", "cache:invalidate", "user:*"]
        );
        assert!(parse_subscribe_items("").unwrap().is_empty());
        assert!(parse_subscribe_items(&"x".repeat(257)).is_err());
    }

    #[test]
    fn rejects_invalid_live_session_ids() {
        assert!(validate_session_id("abcd1234").is_ok());
        assert!(validate_session_id("short").is_err());
        assert!(validate_session_id("bad id!!").is_err());
    }

    #[tokio::test]
    async fn cancelling_a_live_session_removes_it() {
        let session_id = format!("redis{}", uuid::Uuid::new_v4().simple());
        let token = register_session(&session_id).await.unwrap();
        assert!(register_session(&session_id).await.is_err());
        assert!(stop_redis_live_session(&session_id).await);
        assert!(token.is_cancelled());
        assert!(!stop_redis_live_session(&session_id).await);
    }
}
