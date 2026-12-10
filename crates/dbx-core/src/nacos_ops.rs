use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::connection::{AppState, PoolKind};
use crate::db::nacos_driver::{
    self, NacosConfigHistoryInfo, NacosConfigHistoryQuery, NacosConfigMutation, NacosConfigQuery,
    NacosConfigWatchEvent, NacosConfigWatchInfo, NacosConfigWatchRequest, NacosConnection, NacosInstanceInfo,
    NacosInstanceMutation, NacosNamespaceInfo, NacosNamespaceMutation, NacosServiceInfo, NacosServiceMutation,
};

pub async fn nacos_reconnect_core(state: &AppState, connection_id: &str) -> Result<(), String> {
    state.reconnect_pool(connection_id, None).await.map(|_| ())
}

pub async fn nacos_list_namespaces_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<NacosNamespaceInfo>, String> {
    with_nacos_read_retry(state, connection_id, |nacos| async move { nacos_driver::list_namespaces(&nacos).await })
        .await
}

pub async fn nacos_list_services_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
) -> Result<Vec<NacosServiceInfo>, String> {
    let namespace_id = namespace_id.map(str::to_string);
    let group_name = group_name.map(str::to_string);
    with_nacos_read_retry(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let group_name = group_name.clone();
        async move { nacos_driver::list_services(&nacos, namespace_id.as_deref(), group_name.as_deref()).await }
    })
    .await
}

pub async fn nacos_create_namespace_core(
    state: &AppState,
    connection_id: &str,
    request: NacosNamespaceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::create_namespace(&nacos, request).await }
    })
    .await
}

pub async fn nacos_update_namespace_core(
    state: &AppState,
    connection_id: &str,
    request: NacosNamespaceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::update_namespace(&nacos, request).await }
    })
    .await
}

pub async fn nacos_delete_namespace_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: &str,
) -> Result<(), String> {
    let namespace_id = namespace_id.to_string();
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        async move { nacos_driver::delete_namespace(&nacos, &namespace_id).await }
    })
    .await
}

pub async fn nacos_create_service_core(
    state: &AppState,
    connection_id: &str,
    request: NacosServiceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::create_service(&nacos, request).await }
    })
    .await
}

pub async fn nacos_get_service_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<NacosServiceInfo, String> {
    let namespace_id = namespace_id.map(str::to_string);
    let group_name = group_name.map(str::to_string);
    let service_name = service_name.to_string();
    with_nacos_read_retry(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let group_name = group_name.clone();
        let service_name = service_name.clone();
        async move {
            nacos_driver::get_service(&nacos, namespace_id.as_deref(), group_name.as_deref(), &service_name).await
        }
    })
    .await
}

pub async fn nacos_update_service_core(
    state: &AppState,
    connection_id: &str,
    request: NacosServiceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::update_service(&nacos, request).await }
    })
    .await
}

pub async fn nacos_delete_service_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<(), String> {
    let namespace_id = namespace_id.map(str::to_string);
    let group_name = group_name.map(str::to_string);
    let service_name = service_name.to_string();
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let group_name = group_name.clone();
        let service_name = service_name.clone();
        async move {
            nacos_driver::delete_service(&nacos, namespace_id.as_deref(), group_name.as_deref(), &service_name).await
        }
    })
    .await
}

pub async fn nacos_list_instances_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    group_name: Option<&str>,
    service_name: &str,
) -> Result<Vec<NacosInstanceInfo>, String> {
    let namespace_id = namespace_id.map(str::to_string);
    let group_name = group_name.map(str::to_string);
    let service_name = service_name.to_string();
    with_nacos_read_retry(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let group_name = group_name.clone();
        let service_name = service_name.clone();
        async move {
            nacos_driver::list_instances(&nacos, namespace_id.as_deref(), group_name.as_deref(), &service_name).await
        }
    })
    .await
}

pub async fn nacos_update_instance_core(
    state: &AppState,
    connection_id: &str,
    request: NacosInstanceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::update_instance(&nacos, request).await }
    })
    .await
}

pub async fn nacos_delete_instance_core(
    state: &AppState,
    connection_id: &str,
    request: NacosInstanceMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::delete_instance(&nacos, request).await }
    })
    .await
}

pub async fn nacos_list_configs_core(
    state: &AppState,
    connection_id: &str,
    query: NacosConfigQuery,
) -> Result<nacos_driver::NacosConfigPage, String> {
    with_nacos_read_retry(state, connection_id, |nacos| {
        let query = query.clone();
        async move { nacos_driver::list_configs(&nacos, query).await }
    })
    .await
}

pub async fn nacos_get_config_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
) -> Result<String, String> {
    let namespace_id = namespace_id.map(str::to_string);
    let data_id = data_id.to_string();
    let group = group.to_string();
    with_nacos_read_retry(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let data_id = data_id.clone();
        let group = group.clone();
        async move { nacos_driver::get_config(&nacos, namespace_id.as_deref(), &data_id, &group).await }
    })
    .await
}

pub async fn nacos_publish_config_core(
    state: &AppState,
    connection_id: &str,
    request: NacosConfigMutation,
) -> Result<(), String> {
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let request = request.clone();
        async move { nacos_driver::publish_config(&nacos, request).await }
    })
    .await
}

pub async fn nacos_delete_config_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
) -> Result<(), String> {
    let namespace_id = namespace_id.map(str::to_string);
    let data_id = data_id.to_string();
    let group = group.to_string();
    with_nacos_write_recovery(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let data_id = data_id.clone();
        let group = group.clone();
        async move { nacos_driver::delete_config(&nacos, namespace_id.as_deref(), &data_id, &group).await }
    })
    .await
}

pub async fn nacos_list_config_history_core(
    state: &AppState,
    connection_id: &str,
    query: NacosConfigHistoryQuery,
) -> Result<Vec<NacosConfigHistoryInfo>, String> {
    with_nacos_read_retry(state, connection_id, |nacos| {
        let query = query.clone();
        async move { nacos_driver::list_config_history(&nacos, query).await }
    })
    .await
}

pub async fn nacos_get_config_history_core(
    state: &AppState,
    connection_id: &str,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
    history_id: &str,
) -> Result<NacosConfigHistoryInfo, String> {
    let namespace_id = namespace_id.map(str::to_string);
    let data_id = data_id.to_string();
    let group = group.to_string();
    let history_id = history_id.to_string();
    with_nacos_read_retry(state, connection_id, |nacos| {
        let namespace_id = namespace_id.clone();
        let data_id = data_id.clone();
        let group = group.clone();
        let history_id = history_id.clone();
        async move {
            nacos_driver::get_config_history(&nacos, namespace_id.as_deref(), &data_id, &group, &history_id).await
        }
    })
    .await
}

pub async fn nacos_config_watch_core<F>(
    state: Arc<AppState>,
    connection_id: String,
    request: NacosConfigWatchRequest,
    cancel_token: CancellationToken,
    mut emit: F,
    ready: Option<oneshot::Sender<Result<NacosConfigWatchInfo, String>>>,
) -> Result<(), String>
where
    F: FnMut(NacosConfigWatchEvent) + Send + 'static,
{
    let mut ready = ready;
    let data_id = request.data_id.trim().to_string();
    let group = request.group.trim().to_string();
    if data_id.is_empty() {
        let error = "Nacos Data ID is required".to_string();
        send_watch_ready(&mut ready, Err(error.clone()));
        return Err(error);
    }
    if group.is_empty() {
        let error = "Nacos Group is required".to_string();
        send_watch_ready(&mut ready, Err(error.clone()));
        return Err(error);
    }

    let namespace_id = nacos_driver::normalize_watch_namespace(request.namespace_id.as_deref());
    let ns_opt = if namespace_id.is_empty() { None } else { Some(namespace_id.as_str()) };
    let long_poll_timeout_ms = request.long_poll_timeout_ms.unwrap_or(30_000).clamp(5_000, 30_000);

    let mut nacos = match nacos_connection(&state, &connection_id).await {
        Ok(connection) => connection,
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };

    let mut current_md5 = match request.initial_content {
        Some(content) => nacos_driver::config_content_md5(&content),
        None => match nacos_driver::get_config_optional(&nacos, ns_opt, &data_id, &group).await {
            Ok(Some(content)) => nacos_driver::config_content_md5(&content),
            Ok(None) => String::new(),
            Err(error) if should_reconnect_nacos(&error) => {
                match nacos_reconnect_connection(&state, &connection_id).await {
                    Ok(rebuilt) => {
                        nacos = rebuilt;
                        match nacos_driver::get_config_optional(&nacos, ns_opt, &data_id, &group).await {
                            Ok(Some(content)) => nacos_driver::config_content_md5(&content),
                            Ok(None) => String::new(),
                            Err(retry_err) => {
                                send_watch_ready(&mut ready, Err(retry_err.clone()));
                                return Err(retry_err);
                            }
                        }
                    }
                    Err(reconnect_err) => {
                        send_watch_ready(&mut ready, Err(reconnect_err.clone()));
                        return Err(reconnect_err);
                    }
                }
            }
            Err(error) => {
                send_watch_ready(&mut ready, Err(error.clone()));
                return Err(error);
            }
        },
    };

    // Validate listener endpoint & permissions immediately without hanging up.
    let initial_changed = match nacos_driver::poll_config_listener(
        &nacos,
        ns_opt,
        &data_id,
        &group,
        &current_md5,
        long_poll_timeout_ms,
        true,
    )
    .await
    {
        Ok(changed) => changed,
        Err(error) if should_reconnect_nacos(&error) => {
            match nacos_reconnect_connection(&state, &connection_id).await {
                Ok(rebuilt) => {
                    nacos = rebuilt;
                    match nacos_driver::poll_config_listener(
                        &nacos,
                        ns_opt,
                        &data_id,
                        &group,
                        &current_md5,
                        long_poll_timeout_ms,
                        true,
                    )
                    .await
                    {
                        Ok(changed) => changed,
                        Err(retry_err) => {
                            send_watch_ready(&mut ready, Err(retry_err.clone()));
                            return Err(retry_err);
                        }
                    }
                }
                Err(reconnect_err) => {
                    send_watch_ready(&mut ready, Err(reconnect_err.clone()));
                    return Err(reconnect_err);
                }
            }
        }
        Err(error) => {
            send_watch_ready(&mut ready, Err(error.clone()));
            return Err(error);
        }
    };

    let info = NacosConfigWatchInfo {
        watch_id: request.watch_id,
        connection_id: connection_id.clone(),
        namespace_id: namespace_id.clone(),
        data_id: data_id.clone(),
        group: group.clone(),
        initial_md5: current_md5.clone(),
        started_at_ms: chrono::Utc::now().timestamp_millis(),
    };
    send_watch_ready(&mut ready, Ok(info.clone()));
    emit(NacosConfigWatchEvent::started(&info));

    if initial_changed {
        apply_nacos_change(&nacos, ns_opt, &data_id, &group, &info, &mut current_md5, &mut emit).await?;
    }

    const WATCH_RECONNECT_BACKOFF_SECS: [u64; 5] = [2, 4, 8, 10, 10];
    let mut consecutive_reconnects = 0usize;

    loop {
        let poll_result = tokio::select! {
            _ = cancel_token.cancelled() => {
                emit(NacosConfigWatchEvent::stopped(&info));
                return Ok(());
            }
            result = nacos_driver::poll_config_listener(
                &nacos,
                ns_opt,
                &data_id,
                &group,
                &current_md5,
                long_poll_timeout_ms,
                false,
            ) => result,
        };

        let changed = match poll_result {
            Ok(changed) => {
                consecutive_reconnects = 0;
                changed
            }
            Err(error)
                if should_reconnect_nacos(&error) && consecutive_reconnects < WATCH_RECONNECT_BACKOFF_SECS.len() =>
            {
                let wait_secs = WATCH_RECONNECT_BACKOFF_SECS[consecutive_reconnects];
                consecutive_reconnects += 1;
                tokio::select! {
                    _ = cancel_token.cancelled() => {
                        emit(NacosConfigWatchEvent::stopped(&info));
                        return Ok(());
                    }
                    _ = tokio::time::sleep(Duration::from_secs(wait_secs)) => {}
                }
                match nacos_reconnect_connection(&state, &connection_id).await {
                    Ok(rebuilt) => {
                        nacos = rebuilt;
                        continue;
                    }
                    Err(reconnect_err) => {
                        if consecutive_reconnects >= WATCH_RECONNECT_BACKOFF_SECS.len() {
                            return Err(reconnect_err);
                        }
                        continue;
                    }
                }
            }
            Err(error) => return Err(error),
        };

        if !changed {
            continue;
        }
        if cancel_token.is_cancelled() {
            emit(NacosConfigWatchEvent::stopped(&info));
            return Ok(());
        }

        let updated =
            match apply_nacos_change(&nacos, ns_opt, &data_id, &group, &info, &mut current_md5, &mut emit).await {
                Ok(updated) => updated,
                Err(error) if should_reconnect_nacos(&error) => {
                    nacos = nacos_reconnect_connection(&state, &connection_id).await?;
                    apply_nacos_change(&nacos, ns_opt, &data_id, &group, &info, &mut current_md5, &mut emit).await?
                }
                Err(error) => return Err(error),
            };
        if !updated {
            tokio::select! {
                _ = cancel_token.cancelled() => {
                    emit(NacosConfigWatchEvent::stopped(&info));
                    return Ok(());
                }
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
            }
        }
    }
}

fn should_reconnect_nacos(error: &str) -> bool {
    nacos_driver::is_nacos_transport_error(error) || nacos_driver::is_nacos_auth_error_text(error)
}

async fn with_nacos_read_retry<T, F, Fut>(state: &AppState, connection_id: &str, mut op: F) -> Result<T, String>
where
    F: FnMut(NacosConnection) -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let nacos = nacos_connection(state, connection_id).await?;
    match op(nacos).await {
        Ok(value) => Ok(value),
        Err(error) if should_reconnect_nacos(&error) => {
            let rebuilt = nacos_reconnect_connection(state, connection_id).await?;
            op(rebuilt).await
        }
        Err(error) => Err(error),
    }
}

async fn with_nacos_write_recovery<T, F, Fut>(state: &AppState, connection_id: &str, mut op: F) -> Result<T, String>
where
    F: FnMut(NacosConnection) -> Fut,
    Fut: std::future::Future<Output = Result<T, String>>,
{
    let nacos = nacos_connection(state, connection_id).await?;
    match op(nacos).await {
        Ok(value) => Ok(value),
        Err(error) if nacos_driver::is_nacos_connect_refused(&error) => {
            let rebuilt = nacos_reconnect_connection(state, connection_id).await?;
            op(rebuilt).await
        }
        Err(error) if should_reconnect_nacos(&error) => {
            let _ = state.reconnect_pool(connection_id, None).await;
            Err(error)
        }
        Err(error) => Err(error),
    }
}

async fn nacos_reconnect_connection(state: &AppState, connection_id: &str) -> Result<NacosConnection, String> {
    state.reconnect_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Nacos(nacos) => Ok(nacos.clone()),
        _ => Err("Not a Nacos connection".to_string()),
    }
}

async fn apply_nacos_change<F>(
    nacos: &NacosConnection,
    namespace_id: Option<&str>,
    data_id: &str,
    group: &str,
    info: &NacosConfigWatchInfo,
    current_md5: &mut String,
    emit: &mut F,
) -> Result<bool, String>
where
    F: FnMut(NacosConfigWatchEvent),
{
    match nacos_driver::get_config_optional(nacos, namespace_id, data_id, group).await? {
        Some(content) => {
            let new_md5 = nacos_driver::config_content_md5(&content);
            if new_md5 != *current_md5 {
                *current_md5 = new_md5.clone();
                emit(NacosConfigWatchEvent::changed(info, content, new_md5));
                Ok(true)
            } else {
                Ok(false)
            }
        }
        None => {
            if !current_md5.is_empty() {
                current_md5.clear();
                emit(NacosConfigWatchEvent::deleted(info));
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }
}

fn send_watch_ready(
    ready: &mut Option<oneshot::Sender<Result<NacosConfigWatchInfo, String>>>,
    result: Result<NacosConfigWatchInfo, String>,
) {
    if let Some(sender) = ready.take() {
        let _ = sender.send(result);
    }
}

async fn nacos_connection(state: &AppState, connection_id: &str) -> Result<NacosConnection, String> {
    state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(connection_id).ok_or("Connection not found")? {
        PoolKind::Nacos(nacos) => Ok(nacos.clone()),
        _ => Err("Not a Nacos connection".to_string()),
    }
}
