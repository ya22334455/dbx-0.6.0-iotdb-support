use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use crate::commands::connection::AppState;
use dbx_core::db::ftp_driver::{
    FtpDeleteRequest, FtpDownloadRequest, FtpDownloadSummary, FtpEntry, FtpFileContent, FtpListOptions, FtpPathRequest,
    FtpReadFileOptions, FtpRenameRequest, FtpWriteFileRequest,
};

#[tauri::command]
pub async fn ftp_list(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: FtpListOptions,
) -> Result<Vec<FtpEntry>, String> {
    dbx_core::ftp_ops::ftp_list_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn ftp_read_file(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    options: FtpReadFileOptions,
) -> Result<FtpFileContent, String> {
    dbx_core::ftp_ops::ftp_read_file_core(&state, &connection_id, options).await
}

#[tauri::command]
pub async fn ftp_download_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: FtpDownloadRequest,
) -> Result<FtpDownloadSummary, String> {
    dbx_core::ftp_ops::ftp_download_file_with_progress(&state, &connection_id, request, |progress| {
        let _ = app.emit("ftp-transfer-progress", progress);
    })
    .await
}

#[tauri::command]
pub async fn ftp_write_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: FtpWriteFileRequest,
) -> Result<(), String> {
    dbx_core::ftp_ops::ftp_write_file_with_progress(&state, &connection_id, request, |progress| {
        let _ = app.emit("ftp-transfer-progress", progress);
    })
    .await
}

#[tauri::command]
pub async fn ftp_delete(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: FtpDeleteRequest,
) -> Result<(), String> {
    dbx_core::ftp_ops::ftp_delete_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn ftp_mkdir(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: FtpPathRequest,
) -> Result<(), String> {
    dbx_core::ftp_ops::ftp_mkdir_core(&state, &connection_id, request).await
}

#[tauri::command]
pub async fn ftp_rename(
    state: State<'_, Arc<AppState>>,
    connection_id: String,
    request: FtpRenameRequest,
) -> Result<(), String> {
    dbx_core::ftp_ops::ftp_rename_core(&state, &connection_id, request).await
}
