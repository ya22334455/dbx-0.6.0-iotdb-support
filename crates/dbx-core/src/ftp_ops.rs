use crate::connection::{AppState, PoolKind};
use crate::db::ftp_driver::{
    self, FtpConnection, FtpDeleteRequest, FtpDownloadRequest, FtpDownloadSummary, FtpEntry, FtpFileContent,
    FtpListOptions, FtpPathRequest, FtpReadFileOptions, FtpRenameRequest, FtpTransferProgress, FtpWriteFileRequest,
};

pub async fn ftp_list_core(
    state: &AppState,
    connection_id: &str,
    options: FtpListOptions,
) -> Result<Vec<FtpEntry>, String> {
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::list(&ftp, options).await
}

pub async fn ftp_read_file_core(
    state: &AppState,
    connection_id: &str,
    options: FtpReadFileOptions,
) -> Result<FtpFileContent, String> {
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::read_file(&ftp, options).await
}

pub async fn ftp_download_file_core(
    state: &AppState,
    connection_id: &str,
    request: FtpDownloadRequest,
) -> Result<FtpDownloadSummary, String> {
    ftp_download_file_with_progress(state, connection_id, request, |_| {}).await
}

pub async fn ftp_download_file_with_progress<F>(
    state: &AppState,
    connection_id: &str,
    request: FtpDownloadRequest,
    on_progress: F,
) -> Result<FtpDownloadSummary, String>
where
    F: FnMut(FtpTransferProgress) + Send,
{
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::download_file_with_progress(&ftp, connection_id, request, on_progress).await
}

pub async fn ftp_write_file_core(
    state: &AppState,
    connection_id: &str,
    request: FtpWriteFileRequest,
) -> Result<(), String> {
    ftp_write_file_with_progress(state, connection_id, request, |_| {}).await
}

pub async fn ftp_write_file_with_progress<F>(
    state: &AppState,
    connection_id: &str,
    request: FtpWriteFileRequest,
    on_progress: F,
) -> Result<(), String>
where
    F: FnMut(FtpTransferProgress) + Send,
{
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::write_file_with_progress(&ftp, connection_id, request, on_progress).await
}

pub async fn ftp_delete_core(state: &AppState, connection_id: &str, request: FtpDeleteRequest) -> Result<(), String> {
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::delete_path(&ftp, request).await
}

pub async fn ftp_mkdir_core(state: &AppState, connection_id: &str, request: FtpPathRequest) -> Result<(), String> {
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::create_dir(&ftp, request).await
}

pub async fn ftp_rename_core(state: &AppState, connection_id: &str, request: FtpRenameRequest) -> Result<(), String> {
    let ftp = ftp_connection(state, connection_id).await?;
    ftp_driver::rename_path(&ftp, request).await
}

async fn ftp_connection(state: &AppState, connection_id: &str) -> Result<FtpConnection, String> {
    let pool_key = state.get_or_create_pool(connection_id, None).await?;
    let connections = state.connections.read().await;
    match connections.get(&pool_key).ok_or("Connection not found")? {
        PoolKind::Ftp(ftp) => Ok(ftp.clone()),
        _ => Err("Not an FTP connection".to_string()),
    }
}
