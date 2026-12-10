use crate::connection::{AppState, PoolKind};
use crate::db::redis_driver::{
    self, RedisClientEntry, RedisClusterOverview, RedisCommandResult, RedisConnection, RedisCopyKeyItemResult,
    RedisCopyKeysResult, RedisDatabaseInfo, RedisDumpedKey, RedisScanResult, RedisSlowlogEntry, RedisValue,
};

pub async fn redis_list_databases_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<RedisDatabaseInfo>, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::list_databases(&mut *con).await
            }
            RedisConnection::Cluster(cluster) => redis_driver::list_cluster_databases(cluster).await,
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_scan_keys_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    cursor: u64,
    pattern: &str,
    count: usize,
) -> Result<RedisScanResult, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::select_db(&mut *con, db).await?;
                redis_driver::scan_keys_page(&mut *con, cursor, pattern, count).await
            }
            RedisConnection::Cluster(cluster) => {
                redis_driver::ensure_cluster_db(db)?;
                redis_driver::scan_cluster_keys_page(cluster, cursor, pattern, count).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_scan_values_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    cursor: u64,
    pattern: &str,
    query: &str,
    count: usize,
) -> Result<RedisScanResult, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::select_db(&mut *con, db).await?;
                redis_driver::scan_values_page(&mut *con, cursor, pattern, query, count).await
            }
            RedisConnection::Cluster(cluster) => {
                redis_driver::ensure_cluster_db(db)?;
                redis_driver::scan_cluster_values_page(cluster, cursor, pattern, query, count).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_get_value_core(state: &AppState, connection_id: &str, key: &str) -> Result<RedisValue, String> {
    redis_get_value_in_db_core(state, connection_id, 0, key).await
}

pub async fn redis_get_value_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
) -> Result<RedisValue, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::get_value(&mut *con, &key).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::get_value(&mut *con, &key).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_set_string_core(
    state: &AppState,
    connection_id: &str,
    key: &str,
    value: &str,
    ttl: Option<i64>,
) -> Result<(), String> {
    redis_set_string_in_db_core(state, connection_id, 0, key, value, ttl).await
}

pub async fn redis_set_string_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    value: &str,
    ttl: Option<i64>,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::set_string(&mut *con, &key, value, ttl).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::set_string(&mut *con, &key, value, ttl).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_delete_key_core(state: &AppState, connection_id: &str, key: &str) -> Result<(), String> {
    redis_delete_key_in_db_core(state, connection_id, 0, key).await
}

pub async fn redis_delete_key_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::delete_key(&mut *con, &key).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::delete_key(&mut *con, &key).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_rename_key_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    new_key_raw: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
    let new_key = redis_driver::redis_key_raw_to_bytes(new_key_raw)?;
    if key == new_key {
        return Ok(());
    }
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::select_db(&mut *con, db).await?;
                redis_driver::rename_key(&mut *con, &key, &new_key).await
            }
            RedisConnection::Cluster(cluster) => {
                redis_driver::ensure_cluster_db(db)?;
                let mut con = cluster.connection.lock().await;
                redis_driver::rename_key(&mut *con, &key, &new_key).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_hash_set_core(
    state: &AppState,
    connection_id: &str,
    key: &str,
    field: &str,
    value: &str,
) -> Result<(), String> {
    redis_hash_set_in_db_core(state, connection_id, 0, key, field, value).await
}

pub async fn redis_hash_set_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    field: &str,
    value: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::hash_set(&mut *con, &key, field, value).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::hash_set(&mut *con, &key, field, value).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_hash_del_core(state: &AppState, connection_id: &str, key: &str, field: &str) -> Result<(), String> {
    redis_hash_del_in_db_core(state, connection_id, 0, key, field).await
}

pub async fn redis_hash_del_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    field: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::hash_del(&mut *con, &key, field).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::hash_del(&mut *con, &key, field).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_list_push_core(state: &AppState, connection_id: &str, key: &str, value: &str) -> Result<(), String> {
    redis_list_push_in_db_core(state, connection_id, 0, key, value).await
}

pub async fn redis_list_push_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    value: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::list_push(&mut *con, &key, value).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::list_push(&mut *con, &key, value).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_list_set_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    index: i64,
    value: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::list_set(&mut *con, &key, index, value).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::list_set(&mut *con, &key, index, value).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_list_remove_core(
    state: &AppState,
    connection_id: &str,
    key: &str,
    index: i64,
) -> Result<(), String> {
    redis_list_remove_in_db_core(state, connection_id, 0, key, index).await
}

pub async fn redis_list_remove_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    index: i64,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::list_remove(&mut *con, &key, index).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::list_remove(&mut *con, &key, index).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_set_add_core(state: &AppState, connection_id: &str, key: &str, member: &str) -> Result<(), String> {
    redis_set_add_in_db_core(state, connection_id, 0, key, member).await
}

pub async fn redis_set_add_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    member: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::set_add(&mut *con, &key, member).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::set_add(&mut *con, &key, member).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_set_remove_core(
    state: &AppState,
    connection_id: &str,
    key: &str,
    member: &str,
) -> Result<(), String> {
    redis_set_remove_in_db_core(state, connection_id, 0, key, member).await
}

pub async fn redis_set_remove_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    member: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::set_remove(&mut *con, &key, member).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::set_remove(&mut *con, &key, member).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_zadd_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    member: &str,
    score: f64,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::zadd(&mut *con, &key, member, score).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::zadd(&mut *con, &key, member, score).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_zrem_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    member: &str,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::zrem(&mut *con, &key, member).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::zrem(&mut *con, &key, member).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_set_ttl_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    ttl: i64,
) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::set_ttl(&mut *con, &key, ttl).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::set_ttl(&mut *con, &key, ttl).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_delete_keys_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raws: &[String],
) -> Result<u64, String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let keys: Result<Vec<Vec<u8>>, String> =
                key_raws.iter().map(|k| redis_driver::redis_key_raw_to_bytes(k)).collect();
            let keys = keys?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::delete_keys(&mut *con, &keys).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    let mut deleted = 0;
                    for key in &keys {
                        deleted += redis_driver::delete_keys(&mut *con, std::slice::from_ref(key)).await?;
                    }
                    Ok(deleted)
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_flush_db_core(state: &AppState, connection_id: &str, db: u32) -> Result<(), String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::select_db(&mut *con, db).await?;
                redis_driver::flush_db(&mut *con).await
            }
            RedisConnection::Cluster(cluster) => {
                redis_driver::ensure_cluster_db(db)?;
                redis_driver::flush_cluster(cluster).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_monitor_sample_core(state: &AppState, connection_id: &str, seconds: u64) -> Result<Vec<String>, String> {
    let (host, port, tls, insecure, username, password) = {
        let configs = state.configs.read().await;
        let config = configs.get(connection_id).ok_or("Not found")?;
        if config.db_type != crate::models::connection::DatabaseType::Redis {
            return Err("Not a Redis connection".to_string());
        }
        (
            config.host.clone(),
            config.port,
            config.ssl,
            config.redis_tls_insecure(),
            config.username.clone(),
            config.password.clone(),
        )
    };
    let seconds = seconds.clamp(1, 30);
    tokio::task::spawn_blocking(move || {
        redis_driver::monitor_lines(&host, port, tls, insecure, &username, &password, seconds, 400)
    })
    .await
    .map_err(|err| err.to_string())?
}

pub async fn redis_execute_command_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    command: &str,
) -> Result<RedisCommandResult, String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::select_db(&mut *con, db).await?;
                redis_driver::execute_command(&mut *con, command).await
            }
            RedisConnection::Cluster(cluster) => {
                redis_driver::ensure_cluster_db(db)?;
                if let Ok(argv) = redis_driver::parse_command_argv(command) {
                    if argv.first().is_some_and(|name| name.eq_ignore_ascii_case("SELECT")) {
                        return Err("Redis Cluster only supports db0; SELECT is not available".to_string());
                    }
                }
                let mut con = cluster.connection.lock().await;
                redis_driver::execute_command(&mut *con, command).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_load_more_in_db_core(
    state: &AppState,
    connection_id: &str,
    db: u32,
    key_raw: &str,
    key_type: &str,
    cursor: u64,
    count: usize,
) -> Result<redis_driver::RedisValue, String> {
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Not found")? {
        PoolKind::Redis(redis) => {
            let key = redis_driver::redis_key_raw_to_bytes(key_raw)?;
            match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, db).await?;
                    redis_driver::load_more_collection(&mut *con, &key, key_type, cursor, count).await
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::load_more_collection(&mut *con, &key, key_type, cursor, count).await
                }
            }
        }
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_copy_keys_core(
    state: &AppState,
    source_connection_id: &str,
    source_db: u32,
    target_connection_id: &str,
    target_db: u32,
    key_raws: &[String],
    preserve_ttl: bool,
    overwrite: bool,
) -> Result<RedisCopyKeysResult, String> {
    const MAX_KEYS: usize = 200;
    if key_raws.is_empty() {
        return Err("key list is empty".to_string());
    }
    if key_raws.len() > MAX_KEYS {
        return Err(format!("too many keys to copy at once (max {MAX_KEYS})"));
    }

    // Dump phase first, then restore phase, to avoid holding two connection locks at once.
    let mut dump_results: Vec<Result<RedisDumpedKey, RedisCopyKeyItemResult>> = {
        let connections = state.connections.read().await;
        match connections.get(source_connection_id).ok_or("Source connection not found")? {
            PoolKind::Redis(redis) => match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, source_db).await?;
                    redis_driver::dump_keys_with_ttl(&mut *con, key_raws, preserve_ttl).await?
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(source_db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::dump_keys_with_ttl(&mut *con, key_raws, preserve_ttl).await?
                }
            },
            _ => return Err("Source is not a Redis connection".to_string()),
        }
    };

    let mut items: Vec<RedisCopyKeyItemResult> = Vec::with_capacity(dump_results.len());
    let mut dumped: Vec<RedisDumpedKey> = Vec::new();
    for result in dump_results.drain(..) {
        match result {
            Ok(item) => dumped.push(item),
            Err(item) => items.push(item),
        }
    }

    if !dumped.is_empty() {
        let connections = state.connections.read().await;
        let restore_items = match connections.get(target_connection_id).ok_or("Target connection not found")? {
            PoolKind::Redis(redis) => match redis {
                RedisConnection::Direct(con) => {
                    let mut con = con.lock().await;
                    redis_driver::select_db(&mut *con, target_db).await?;
                    redis_driver::restore_dumped_keys(&mut *con, &dumped, overwrite).await?
                }
                RedisConnection::Cluster(cluster) => {
                    redis_driver::ensure_cluster_db(target_db)?;
                    let mut con = cluster.connection.lock().await;
                    redis_driver::restore_dumped_keys(&mut *con, &dumped, overwrite).await?
                }
            },
            _ => return Err("Target is not a Redis connection".to_string()),
        };
        items.extend(restore_items);
    }

    // Keep output ordered roughly by input key order when possible.
    let order: std::collections::HashMap<&str, usize> =
        key_raws.iter().enumerate().map(|(idx, key)| (key.as_str(), idx)).collect();
    items.sort_by_key(|item| order.get(item.key_raw.as_str()).copied().unwrap_or(usize::MAX));

    let copied = items.iter().filter(|item| item.status == "copied").count();
    let skipped = items.iter().filter(|item| item.status == "skipped").count();
    let failed = items.iter().filter(|item| item.status == "failed").count();
    Ok(RedisCopyKeysResult { total: items.len(), copied, skipped, failed, items })
}

pub async fn redis_slowlog_get_core(
    state: &AppState,
    connection_id: &str,
    count: i64,
) -> Result<Vec<RedisSlowlogEntry>, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::slowlog_get(&mut *con, count).await
            }
            RedisConnection::Cluster(cluster) => {
                let mut con = cluster.connection.lock().await;
                redis_driver::slowlog_get(&mut *con, count).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_slowlog_len_core(state: &AppState, connection_id: &str) -> Result<i64, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::slowlog_len(&mut *con).await
            }
            RedisConnection::Cluster(cluster) => {
                let mut con = cluster.connection.lock().await;
                redis_driver::slowlog_len(&mut *con).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_client_list_core(state: &AppState, connection_id: &str) -> Result<Vec<RedisClientEntry>, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::client_list(&mut *con).await
            }
            RedisConnection::Cluster(cluster) => {
                let mut con = cluster.connection.lock().await;
                redis_driver::client_list(&mut *con).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}

pub async fn redis_cluster_overview_core(
    state: &AppState,
    connection_id: &str,
) -> Result<RedisClusterOverview, String> {
    let connections = state.connections.read().await;
    let pool = connections.get(connection_id).ok_or("Connection not found")?;
    match pool {
        PoolKind::Redis(redis) => match redis {
            RedisConnection::Direct(con) => {
                let mut con = con.lock().await;
                redis_driver::cluster_overview(&mut *con).await
            }
            RedisConnection::Cluster(cluster) => {
                let mut con = cluster.connection.lock().await;
                redis_driver::cluster_overview(&mut *con).await
            }
        },
        _ => Err("Not a Redis connection".to_string()),
    }
}
