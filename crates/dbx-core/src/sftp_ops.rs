use crate::connection::AppState;
use crate::db::sftp_driver::{
    SftpDeleteRequest, SftpEntry, SftpFileContent, SftpListOptions, SftpLogContent, SftpPathRequest,
    SftpReadFileOptions, SftpReadLogOptions, SftpRenameRequest, SftpSearchOptions, SftpSearchResult,
    SftpTransferProgress, SftpTransferRequest, SftpTransferSummary, SftpWriteFileRequest,
};
use crate::models::connection::ConnectionConfig;
use tokio_util::sync::CancellationToken;

pub async fn sftp_list_core(
    state: &AppState,
    connection_id: &str,
    options: SftpListOptions,
) -> Result<Vec<SftpEntry>, String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.list(connection_id, &config, options).await
}

pub async fn sftp_read_file_core(
    state: &AppState,
    connection_id: &str,
    options: SftpReadFileOptions,
) -> Result<SftpFileContent, String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.read_file(connection_id, &config, options).await
}

pub async fn sftp_read_log_core(
    state: &AppState,
    connection_id: &str,
    options: SftpReadLogOptions,
) -> Result<SftpLogContent, String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.read_log(connection_id, &config, options).await
}

pub async fn sftp_search_core(
    state: &AppState,
    connection_id: &str,
    options: SftpSearchOptions,
    cancel_token: CancellationToken,
) -> Result<SftpSearchResult, String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.search(connection_id, &config, options, cancel_token).await
}

pub async fn sftp_write_file_core(
    state: &AppState,
    connection_id: &str,
    request: SftpWriteFileRequest,
) -> Result<(), String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.write_file(connection_id, &config, request).await
}

pub async fn sftp_delete_core(state: &AppState, connection_id: &str, request: SftpDeleteRequest) -> Result<(), String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.delete_path(connection_id, &config, request).await
}

pub async fn sftp_mkdir_core(state: &AppState, connection_id: &str, request: SftpPathRequest) -> Result<(), String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.create_dir(connection_id, &config, request).await
}

pub async fn sftp_rename_core(state: &AppState, connection_id: &str, request: SftpRenameRequest) -> Result<(), String> {
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.rename_path(connection_id, &config, request).await
}

pub async fn sftp_download_file_core<F>(
    state: &AppState,
    connection_id: &str,
    request: SftpTransferRequest,
    cancel_token: CancellationToken,
    on_progress: F,
) -> Result<SftpTransferSummary, String>
where
    F: FnMut(SftpTransferProgress) + Send,
{
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.download_file(connection_id, &config, request, cancel_token, on_progress).await
}

pub async fn sftp_upload_file_core<F>(
    state: &AppState,
    connection_id: &str,
    request: SftpTransferRequest,
    cancel_token: CancellationToken,
    on_progress: F,
) -> Result<SftpTransferSummary, String>
where
    F: FnMut(SftpTransferProgress) + Send,
{
    let config = sftp_config(state, connection_id).await?;
    state.sftp_sessions.upload_file(connection_id, &config, request, cancel_token, on_progress).await
}

async fn sftp_config(state: &AppState, connection_id: &str) -> Result<ConnectionConfig, String> {
    let configs = state.configs.read().await;
    let config = configs.get(connection_id).ok_or_else(|| "Connection config not found".to_string())?.canonicalized();
    crate::db::ssh_tunnel::select_ssh_layer(&config)?;
    Ok(config)
}
