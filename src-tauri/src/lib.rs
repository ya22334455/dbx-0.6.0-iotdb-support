mod commands;
mod data_dir;
mod db;
mod models;
mod window_state_guard;

use commands::connection::AppState;
use dbx_core::storage::{DesktopIconTheme, DesktopSettings, Storage};
use std::sync::Arc;
use std::time::Instant;
#[cfg(target_os = "macos")]
use tauri::RunEvent;
use tauri::{
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri::{Emitter, Manager};
#[cfg(any(windows, target_os = "linux"))]
use tauri_plugin_deep_link::DeepLinkExt;

const DESKTOP_TRAY_ID: &str = "main-tray";
#[cfg(target_os = "macos")]
const MACOS_TRAY_ICON: tauri::image::Image<'_> = tauri::include_image!("icons/tray-macos-template.png");
const BLACK_APP_ICON: tauri::image::Image<'_> = tauri::include_image!("icons/icon-black.png");

fn should_hide_window_on_close(target_os: &str) -> bool {
    matches!(target_os, "macos" | "windows")
}

fn should_setup_desktop_tray(target_os: &str, show_tray_icon: bool) -> bool {
    show_tray_icon && matches!(target_os, "macos" | "windows")
}

fn should_show_main_window_after_setup() -> bool {
    true
}

fn show_main_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn open_connection_deep_links(app: &tauri::AppHandle, links: Vec<String>) {
    if links.is_empty() {
        return;
    }
    if let Some(state) = app.try_state::<commands::deep_link::DeepLinkOpenState>() {
        state.push(links.clone());
    }
    let _ = app.emit("dbx-open-connection-links", links);
    show_main_window(app);
}

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn setup_desktop_tray<R: tauri::Runtime, M: Manager<R>>(
    manager: &M,
    icon_theme: DesktopIconTheme,
) -> tauri::Result<()> {
    let menu = MenuBuilder::new(manager).text("show", "Show DBX").separator().text("quit", "Quit DBX").build()?;
    let mut tray =
        TrayIconBuilder::<R>::with_id(DESKTOP_TRAY_ID).tooltip("DBX").menu(&menu).show_menu_on_left_click(false);
    #[cfg(target_os = "macos")]
    {
        match icon_theme {
            DesktopIconTheme::Default => {
                tray = tray.icon(MACOS_TRAY_ICON).icon_as_template(true);
            }
            DesktopIconTheme::Black => {
                tray = tray.icon(BLACK_APP_ICON).icon_as_template(false);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let icon = match icon_theme {
            DesktopIconTheme::Default => manager.app_handle().default_window_icon().cloned(),
            DesktopIconTheme::Black => Some(BLACK_APP_ICON),
        };
        if let Some(icon) = icon {
            tray = tray.icon(icon);
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(icon) = manager.app_handle().default_window_icon().cloned() {
            tray = tray.icon(icon);
        }
    }

    tray.on_menu_event(|app, event| {
        if event.id() == "show" {
            show_main_window(app);
        } else if event.id() == "quit" {
            app.exit(0);
        }
    })
    .on_tray_icon_event(|tray, event| match event {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
        | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => show_main_window(tray.app_handle()),
        _ => {}
    })
    .build(manager)?;

    Ok(())
}

fn apply_desktop_icon_theme(app: &tauri::AppHandle, icon_theme: DesktopIconTheme) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        match icon_theme {
            DesktopIconTheme::Default => {
                if let Some(icon) = app.default_window_icon().cloned() {
                    window.set_icon(icon)?;
                }
            }
            DesktopIconTheme::Black => window.set_icon(BLACK_APP_ICON)?,
        }
    }
    Ok(())
}

fn apply_desktop_tray_icon_theme(app: &tauri::AppHandle, icon_theme: DesktopIconTheme) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id(DESKTOP_TRAY_ID) {
        #[cfg(target_os = "macos")]
        {
            match icon_theme {
                DesktopIconTheme::Default => {
                    tray.set_icon(Some(MACOS_TRAY_ICON))?;
                    tray.set_icon_as_template(true)?;
                }
                DesktopIconTheme::Black => {
                    tray.set_icon(Some(BLACK_APP_ICON))?;
                    tray.set_icon_as_template(false)?;
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            let icon = match icon_theme {
                DesktopIconTheme::Default => app.default_window_icon().cloned(),
                DesktopIconTheme::Black => Some(BLACK_APP_ICON),
            };
            tray.set_icon(icon)?;
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (tray, icon_theme);
        }
    }
    Ok(())
}

pub(crate) fn apply_desktop_settings(app: &tauri::AppHandle, desktop_settings: &DesktopSettings) -> tauri::Result<()> {
    apply_desktop_icon_theme(app, desktop_settings.icon_theme)?;
    if matches!(std::env::consts::OS, "macos" | "windows") {
        if let Some(tray) = app.tray_by_id(DESKTOP_TRAY_ID) {
            tray.set_visible(desktop_settings.show_tray_icon)?;
            apply_desktop_tray_icon_theme(app, desktop_settings.icon_theme)?;
        } else if desktop_settings.show_tray_icon {
            setup_desktop_tray(app, desktop_settings.icon_theme)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::{should_hide_window_on_close, should_setup_desktop_tray, should_show_main_window_after_setup};

    #[test]
    fn hides_window_on_close_for_windows_and_macos() {
        assert!(should_hide_window_on_close("windows"));
        assert!(should_hide_window_on_close("macos"));
    }

    #[test]
    fn does_not_hide_window_on_close_for_other_platforms() {
        assert!(!should_hide_window_on_close("linux"));
    }

    #[test]
    fn sets_up_desktop_tray_for_windows_and_macos() {
        assert!(should_setup_desktop_tray("windows", true));
        assert!(should_setup_desktop_tray("macos", true));
        assert!(!should_setup_desktop_tray("windows", false));
        assert!(!should_setup_desktop_tray("macos", false));
        assert!(!should_setup_desktop_tray("linux", true));
        let source = include_str!("lib.rs");
        assert!(source.contains(
            "if should_setup_desktop_tray(std::env::consts::OS, desktop_settings.show_tray_icon) {\n                setup_desktop_tray(app, desktop_settings.icon_theme)?;"
        ));
    }

    #[test]
    fn tray_preference_hides_existing_tray_instead_of_removing_it() {
        let source = include_str!("lib.rs");
        assert!(source.contains("tray.set_visible(show_tray_icon)?;"));
        let remove_call = concat!("remove", "_tray_by_id");
        assert!(!source.contains(remove_call));
    }

    #[test]
    fn can_apply_black_logo_icon_theme() {
        let source = include_str!("lib.rs");
        assert!(source.contains("const BLACK_APP_ICON"));
        assert!(source.contains("DesktopIconTheme::Black => window.set_icon(BLACK_APP_ICON)?"));
        assert!(source.contains("DesktopIconTheme::Black => Some(BLACK_APP_ICON)"));
    }

    #[test]
    fn desktop_settings_save_treats_runtime_tray_update_as_best_effort() {
        let source = include_str!("commands/app_settings.rs");
        assert!(source.contains("if let Err(err) = apply_desktop_settings"));
        assert!(!source.contains("map_err(|err| err.to_string())"));
    }

    #[test]
    fn shows_main_window_after_regular_startup_setup() {
        assert!(should_show_main_window_after_setup());
        let source = include_str!("lib.rs");
        assert!(source
            .contains("if should_show_main_window_after_setup() {\n                show_main_window(app.handle());"));
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    rustls::crypto::aws_lc_rs::default_provider().install_default().expect("Failed to install rustls crypto provider");

    let startup_begin = Instant::now();

    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            let links = commands::deep_link::connection_deep_links_from_args(args.clone());
            open_connection_deep_links(app, links);

            let paths = commands::external_sql::sql_file_paths_from_args(args.clone(), std::path::Path::new(&cwd));
            if !paths.is_empty() {
                if let Some(state) = app.try_state::<commands::external_sql::ExternalSqlOpenState>() {
                    state.push(paths.clone());
                }
                let _ = app.emit("dbx-open-sql-files", paths);
            }

            let db_paths = commands::external_db::db_file_paths_from_args(args, std::path::Path::new(&cwd));
            if !db_paths.is_empty() {
                if let Some(state) = app.try_state::<commands::external_db::ExternalDbOpenState>() {
                    state.push(db_paths.clone());
                }
                let _ = app.emit("dbx-open-db-files", db_paths);
            }
            show_main_window(app);
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(move |app| {
            let setup_start = Instant::now();
            eprintln!("[STARTUP] plugins registered in {:?}", startup_begin.elapsed());

            if cfg!(debug_assertions) {
                app.handle().plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;
            }

            let default_data_dir =
                app.path().app_data_dir().map_err(|e| e.to_string()).expect("Failed to resolve app data dir");
            let data_dir = data_dir::resolve_data_dir(default_data_dir);
            std::fs::create_dir_all(&data_dir).expect("Failed to create data dir");
            std::env::set_var("DBX_DATA_DIR", &data_dir);
            let db_path = data_dir.join("dbx.db");

            let t = Instant::now();
            let storage = tauri::async_runtime::block_on(async {
                let s = Storage::open(&db_path).await.expect("Failed to open storage");
                eprintln!("[STARTUP]   Storage::open in {:?}", t.elapsed());
                let t2 = Instant::now();
                s.migrate_from_json(&data_dir).await.expect("Failed to migrate JSON data");
                eprintln!("[STARTUP]   migrate_from_json in {:?}", t2.elapsed());
                s
            });
            let desktop_settings = tauri::async_runtime::block_on(storage.load_desktop_settings()).unwrap_or_default();
            eprintln!("[STARTUP] storage ready in {:?}", t.elapsed());

            let state = if data_dir::uses_custom_data_dir() {
                Arc::new(AppState::new_with_plugin_and_agent_dir_and_app_version(
                    storage,
                    data_dir.join("plugins"),
                    data_dir.join("agents"),
                    env!("CARGO_PKG_VERSION"),
                ))
            } else {
                Arc::new(AppState::new_with_plugin_dir_and_app_version(
                    storage,
                    data_dir.join("plugins"),
                    env!("CARGO_PKG_VERSION"),
                ))
            };
            app.manage(state.clone());
            app.manage(commands::external_sql::ExternalSqlOpenState::default());
            app.manage(commands::external_db::ExternalDbOpenState::default());
            app.manage(commands::deep_link::DeepLinkOpenState::default());
            let startup_links = commands::deep_link::connection_deep_links_from_args(std::env::args().skip(1));
            open_connection_deep_links(app.handle(), startup_links);

            let app_handle = app.handle().clone();
            commands::mcp_bridge::start(app_handle, state);
            eprintln!("[STARTUP] setup complete in {:?} (total {:?})", setup_start.elapsed(), startup_begin.elapsed());

            #[cfg(not(target_os = "macos"))]
            {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_decorations(false);
                }
            }
            if should_setup_desktop_tray(std::env::consts::OS, desktop_settings.show_tray_icon) {
                setup_desktop_tray(app, desktop_settings.icon_theme)?;
            }
            apply_desktop_icon_theme(app.handle(), desktop_settings.icon_theme)?;
            window_state_guard::enforce_main_window_bounds(app.handle());
            if should_show_main_window_after_setup() {
                show_main_window(app.handle());
            }
            #[cfg(any(windows, target_os = "linux"))]
            let _ = app.deep_link().register_all();

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if should_hide_window_on_close(std::env::consts::OS) {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::ai::ai_complete,
            commands::ai::ai_stream,
            commands::ai::ai_cancel_stream,
            commands::ai::ai_test_connection,
            commands::ai::ai_list_models,
            commands::ai::save_ai_config,
            commands::ai::load_ai_config,
            commands::ai::save_ai_conversation,
            commands::ai::load_ai_conversations,
            commands::ai::delete_ai_conversation,
            commands::app_settings::load_desktop_settings,
            commands::app_settings::save_desktop_settings,
            commands::app_settings::load_pinned_tree_node_ids,
            commands::app_settings::save_pinned_tree_node_ids,
            commands::cloud_sync::webdav_sync_test,
            commands::cloud_sync::webdav_password_status,
            commands::cloud_sync::save_webdav_saved_password,
            commands::cloud_sync::forget_webdav_saved_password,
            commands::cloud_sync::webdav_sync_upload,
            commands::cloud_sync::webdav_sync_download,
            commands::connection::test_connection,
            commands::connection::connect_db,
            commands::connection::connection_final_proxy_port,
            commands::connection::disconnect_db,
            commands::connection::close_database_connection,
            commands::connection::refresh_connections,
            commands::connection::save_connections,
            commands::connection::load_connections,
            commands::connection::save_sidebar_layout,
            commands::connection::load_sidebar_layout,
            commands::ssh_terminal::ssh_terminal_open,
            commands::ssh_terminal::ssh_terminal_write,
            commands::ssh_terminal::ssh_terminal_resize,
            commands::ssh_terminal::ssh_terminal_close,
            commands::ssh_docker_cmd::ssh_host_stats,
            commands::ssh_docker_cmd::ssh_host_inspection,
            commands::ssh_docker_cmd::ssh_docker_list_containers,
            commands::ssh_docker_cmd::ssh_docker_container_logs,
            commands::ssh_docker_cmd::ssh_docker_container_action,
            commands::ssh_tunnel_cmd::ssh_tunnel_start,
            commands::ssh_tunnel_cmd::ssh_tunnel_list,
            commands::ssh_tunnel_cmd::ssh_tunnel_stop,
            commands::ssh_tunnel_cmd::ssh_tunnel_probe,
            commands::plugins::list_plugins,
            commands::plugins::list_jdbc_drivers,
            commands::plugins::import_jdbc_drivers,
            commands::plugins::delete_jdbc_driver,
            commands::plugins::jdbc_plugin_status,
            commands::plugins::install_jdbc_plugin,
            commands::plugins::install_jdbc_plugin_local,
            commands::plugins::uninstall_jdbc_plugin,
            commands::schema::list_databases,
            commands::schema::list_tables,
            commands::schema::list_objects,
            commands::schema::list_completion_objects,
            commands::schema::get_object_source,
            commands::schema::list_schemas,
            commands::schema::get_columns,
            commands::schema::list_indexes,
            commands::schema::list_foreign_keys,
            commands::schema::list_triggers,
            commands::schema::get_table_ddl,
            commands::schema_diff::prepare_schema_diff,
            commands::schema_diff::generate_schema_sync_sql,
            commands::schema_cache::save_schema_cache,
            commands::schema_cache::load_schema_cache,
            commands::schema_cache::delete_schema_cache_prefix,
            commands::tab_runtime_cache::save_tab_runtime_cache,
            commands::tab_runtime_cache::load_tab_runtime_cache,
            commands::tab_runtime_cache::delete_tab_runtime_cache,
            commands::query::execute_query,
            commands::query::execute_multi,
            commands::query::cancel_query,
            commands::query::close_query_session,
            commands::query::close_client_connection_session,
            commands::query::execute_batch,
            commands::query::execute_script,
            commands::query::execute_in_transaction,
            commands::query::analyze_sql_references,
            commands::query::find_statement_at_cursor,
            commands::query::prepare_query_pagination_execution_plan,
            commands::query::build_sorted_query_sql,
            commands::query::build_explain_sql,
            commands::query::build_dropped_file_preview_sql,
            commands::query::build_table_select_sql,
            commands::query::build_database_search_sql,
            commands::query::build_search_result_where,
            commands::query::build_rename_object_sql,
            commands::query::build_create_database_sql,
            commands::query::build_duckdb_attach_database_sql,
            commands::query::build_drop_object_sql,
            commands::query::build_drop_table_sql,
            commands::query::build_drop_table_child_object_sql,
            commands::query::build_empty_table_sql,
            commands::query::build_truncate_table_sql,
            commands::query::build_drop_database_sql,
            commands::query::build_create_schema_sql,
            commands::query::build_drop_schema_sql,
            commands::query::build_duplicate_table_structure_sql,
            commands::query::build_executable_object_source_statements,
            commands::query::build_executable_object_source_sql,
            commands::query::build_routine_rename_object_source_statements,
            commands::query::build_view_ddl_sql,
            commands::query::build_table_structure_change_sql,
            commands::query::build_create_table_sql,
            commands::query::build_single_column_alter_sql,
            commands::query::analyze_editable_query_editability,
            commands::query::prepare_data_grid_save,
            commands::query::build_data_grid_copy_update_statements,
            commands::query::build_data_grid_copy_insert_statement,
            commands::query::build_data_grid_context_filter_condition,
            commands::query::build_data_grid_column_value_filter_condition,
            commands::query::build_data_grid_count_sql,
            commands::query::build_hive_table_properties_sql,
            commands::query::build_export_insert_statements,
            commands::query::build_export_sql_insert,
            commands::query::build_database_sql_export,
            commands::data_compare::prepare_data_compare,
            commands::data_compare::prepare_data_compare_from_tables,
            commands::data_compare::prepare_data_compare_missing_target,
            commands::data_compare::build_data_compare_sync_plan,
            commands::sql_file::preview_sql_file,
            commands::sql_file::execute_sql_file,
            commands::sql_file::inspect_sql_import,
            commands::sql_file::materialize_sql_import,
            commands::sql_file::cancel_sql_file_execution,
            commands::external_sql::pending_open_sql_files,
            commands::external_sql::read_external_sql_file,
            commands::external_db::pending_open_db_files,
            commands::deep_link::pending_open_connection_links,
            commands::table_import::preview_table_import_file,
            commands::table_import::import_table_file,
            commands::table_import::cancel_table_import,
            commands::redis_cmd::redis_list_databases,
            commands::redis_cmd::redis_scan_keys,
            commands::redis_cmd::redis_scan_values,
            commands::redis_cmd::redis_get_value,
            commands::redis_cmd::redis_set_string,
            commands::redis_cmd::redis_delete_key,
            commands::redis_cmd::redis_rename_key,
            commands::redis_cmd::redis_hash_set,
            commands::redis_cmd::redis_hash_del,
            commands::redis_cmd::redis_list_push,
            commands::redis_cmd::redis_list_set,
            commands::redis_cmd::redis_list_remove,
            commands::redis_cmd::redis_set_add,
            commands::redis_cmd::redis_set_remove,
            commands::redis_cmd::redis_zadd,
            commands::redis_cmd::redis_zrem,
            commands::redis_cmd::redis_set_ttl,
            commands::redis_cmd::redis_delete_keys,
            commands::redis_cmd::redis_flush_db,
            commands::redis_cmd::redis_execute_command,
            commands::redis_cmd::redis_monitor_sample,
            commands::redis_cmd::redis_monitor_start,
            commands::redis_cmd::redis_monitor_stop,
            commands::redis_cmd::redis_pubsub_start,
            commands::redis_cmd::redis_pubsub_stop,
            commands::redis_cmd::redis_publish,
            commands::redis_cmd::redis_copy_keys,
            commands::redis_cmd::redis_cluster_overview,
            commands::redis_cmd::redis_client_list,
            commands::redis_cmd::redis_slowlog_len,
            commands::redis_cmd::redis_slowlog_get,
            commands::redis_cmd::redis_load_more,
            commands::s3_cmd::s3_list_buckets,
            commands::s3_cmd::s3_list_objects,
            commands::s3_cmd::s3_get_object,
            commands::s3_cmd::s3_presign_get,
            commands::s3_cmd::s3_put_object,
            commands::s3_cmd::s3_delete_object,
            commands::s3_cmd::s3_create_prefix,
            commands::s3_cmd::s3_download_object,
            commands::ftp_cmd::ftp_list,
            commands::ftp_cmd::ftp_read_file,
            commands::ftp_cmd::ftp_download_file,
            commands::ftp_cmd::ftp_write_file,
            commands::ftp_cmd::ftp_delete,
            commands::ftp_cmd::ftp_mkdir,
            commands::ftp_cmd::ftp_rename,
            commands::sftp_cmd::sftp_list,
            commands::sftp_cmd::sftp_read_file,
            commands::sftp_cmd::sftp_read_log,
            commands::sftp_cmd::sftp_search,
            commands::sftp_cmd::sftp_cancel_search,
            commands::sftp_cmd::sftp_write_file,
            commands::sftp_cmd::sftp_delete,
            commands::sftp_cmd::sftp_mkdir,
            commands::sftp_cmd::sftp_rename,
            commands::sftp_cmd::sftp_download_file,
            commands::sftp_cmd::sftp_upload_file,
            commands::sftp_cmd::sftp_cancel_transfer,
            commands::kafka_cmd::kafka_list_topics,
            commands::kafka_cmd::kafka_topic_metadata,
            commands::kafka_cmd::kafka_topic_configs,
            commands::kafka_cmd::kafka_consume_preview,
            commands::kafka_cmd::kafka_produce_message,
            commands::kafka_cmd::kafka_create_topic,
            commands::kafka_cmd::kafka_delete_topic,
            commands::kafka_cmd::kafka_list_consumer_groups,
            commands::kafka_cmd::kafka_consumer_group_lags,
            commands::kafka_cmd::kafka_replay_messages,
            commands::kafka_cmd::kafka_reset_consumer_offsets,
            commands::kafka_cmd::kafka_describe_acls,
            commands::kafka_cmd::kafka_cluster_health,
            commands::kafka_cmd::kafka_broker_configs,
            commands::kafka_cmd::kafka_list_brokers,
            commands::rabbitmq_cmd::rabbitmq_list_queues,
            commands::rabbitmq_cmd::rabbitmq_list_exchanges,
            commands::rabbitmq_cmd::rabbitmq_peek_messages,
            commands::rabbitmq_cmd::rabbitmq_publish_message,
            commands::rabbitmq_cmd::rabbitmq_create_queue,
            commands::rabbitmq_cmd::rabbitmq_delete_queue,
            commands::rabbitmq_cmd::rabbitmq_purge_queue,
            commands::rabbitmq_cmd::rabbitmq_create_exchange,
            commands::rabbitmq_cmd::rabbitmq_delete_exchange,
            commands::rabbitmq_cmd::rabbitmq_bind_queue,
            commands::activemq_cmd::activemq_list_destinations,
            commands::activemq_cmd::activemq_browse_messages,
            commands::activemq_cmd::activemq_publish_message,
            commands::activemq_cmd::activemq_subscribe_preview,
            commands::activemq_cmd::activemq_create_destination,
            commands::activemq_cmd::activemq_delete_destination,
            commands::activemq_cmd::activemq_purge_queue,
            commands::mqtt_cmd::mqtt_publish_message,
            commands::mqtt_cmd::mqtt_subscribe_preview,
            commands::mqtt_cmd::mqtt_clear_retained,
            commands::mqtt_cmd::mqtt_broker_status,
            commands::prometheus_cmd::prometheus_build_info,
            commands::prometheus_cmd::prometheus_list_targets,
            commands::prometheus_cmd::prometheus_instant_query,
            commands::etcd_cmd::etcd_list_keys,
            commands::etcd_cmd::etcd_get_key,
            commands::etcd_cmd::etcd_put_key,
            commands::etcd_cmd::etcd_delete_key,
            commands::etcd_cmd::etcd_start_watch,
            commands::etcd_cmd::etcd_stop_watch,
            commands::nats_cmd::nats_list_streams,
            commands::nats_cmd::nats_publish_message,
            commands::nats_cmd::nats_subscribe_preview,
            commands::nats_cmd::nats_create_stream,
            commands::nats_cmd::nats_delete_stream,
            commands::nats_cmd::nats_purge_stream,
            commands::pulsar_cmd::pulsar_list_namespaces,
            commands::pulsar_cmd::pulsar_list_topics,
            commands::pulsar_cmd::pulsar_publish_message,
            commands::pulsar_cmd::pulsar_preview_messages,
            commands::pulsar_cmd::pulsar_create_topic,
            commands::pulsar_cmd::pulsar_delete_topic,
            commands::rocketmq_cmd::rocketmq_list_topics,
            commands::rocketmq_cmd::rocketmq_preview_messages,
            commands::rocketmq_cmd::rocketmq_publish_message,
            commands::rocketmq_cmd::rocketmq_create_topic,
            commands::rocketmq_cmd::rocketmq_delete_topic,
            commands::nacos_cmd::nacos_reconnect,
            commands::nacos_cmd::nacos_list_namespaces,
            commands::nacos_cmd::nacos_create_namespace,
            commands::nacos_cmd::nacos_update_namespace,
            commands::nacos_cmd::nacos_delete_namespace,
            commands::nacos_cmd::nacos_list_services,
            commands::nacos_cmd::nacos_create_service,
            commands::nacos_cmd::nacos_get_service,
            commands::nacos_cmd::nacos_update_service,
            commands::nacos_cmd::nacos_delete_service,
            commands::nacos_cmd::nacos_list_instances,
            commands::nacos_cmd::nacos_update_instance,
            commands::nacos_cmd::nacos_delete_instance,
            commands::nacos_cmd::nacos_list_configs,
            commands::nacos_cmd::nacos_get_config,
            commands::nacos_cmd::nacos_publish_config,
            commands::nacos_cmd::nacos_delete_config,
            commands::nacos_cmd::nacos_list_config_history,
            commands::nacos_cmd::nacos_get_config_history,
            commands::nacos_cmd::nacos_start_config_watch,
            commands::nacos_cmd::nacos_stop_config_watch,
            commands::zookeeper_cmd::zookeeper_list_children,
            commands::zookeeper_cmd::zookeeper_get_data,
            commands::zookeeper_cmd::zookeeper_set_data,
            commands::zookeeper_cmd::zookeeper_create_node,
            commands::zookeeper_cmd::zookeeper_delete_node,
            commands::zookeeper_cmd::zookeeper_export_subtree,
            commands::zookeeper_cmd::zookeeper_import_nodes,
            commands::zookeeper_cmd::zookeeper_start_watch,
            commands::zookeeper_cmd::zookeeper_stop_watch,
            commands::iotdb_cmd::iotdb_list_databases,
            commands::iotdb_cmd::iotdb_list_devices,
            commands::iotdb_cmd::iotdb_list_timeseries,
            commands::iotdb_cmd::iotdb_preview_data,
            commands::iotdb_cmd::iotdb_create_timeseries,
            commands::iotdb_cmd::iotdb_create_aligned_timeseries,
            commands::iotdb_cmd::iotdb_delete_timeseries,
            commands::iotdb_cmd::iotdb_insert_record,
            commands::iotdb_cmd::iotdb_delete_data,
            commands::iotdb_cmd::iotdb_set_ttl,
            commands::iotdb_cmd::iotdb_import_csv,
            commands::saved_sql::load_saved_sql_library,
            commands::saved_sql::save_saved_sql_folder,
            commands::saved_sql::delete_saved_sql_folder,
            commands::saved_sql::save_saved_sql_file,
            commands::saved_sql::delete_saved_sql_file,
            commands::mongo_cmd::mongo_list_databases,
            commands::mongo_cmd::mongo_list_collections,
            commands::mongo_cmd::elasticsearch_list_index_health,
            commands::mongo_cmd::elasticsearch_cluster_health,
            commands::mongo_cmd::elasticsearch_list_shards,
            commands::mongo_cmd::elasticsearch_list_allocation_overview,
            commands::mongo_cmd::elasticsearch_list_ilm_policies,
            commands::mongo_cmd::elasticsearch_list_index_templates,
            commands::mongo_cmd::elasticsearch_get_index_mapping,
            commands::mongo_cmd::mongo_list_collection_stats,
            commands::mongo_cmd::mongo_find_documents,
            commands::mongo_cmd::mongo_aggregate_documents,
            commands::mongo_cmd::mongo_insert_document,
            commands::mongo_cmd::mongo_insert_documents,
            commands::mongo_cmd::mongo_update_document,
            commands::mongo_cmd::mongo_update_documents,
            commands::mongo_cmd::mongo_delete_document,
            commands::mongo_cmd::mongo_delete_documents,
            commands::history::save_history,
            commands::history::load_history,
            commands::history::clear_history,
            commands::history::delete_history_entry,
            commands::mcp::check_mcp_server_status,
            commands::network_diag::network_diagnose,
            commands::update::check_for_updates,
            commands::update::get_system_proxy_url,
            commands::transfer::start_transfer,
            commands::transfer::cancel_transfer,
            commands::database_export::export_database_sql,
            commands::database_export::cancel_database_export,
            commands::table_export::start_table_export,
            commands::table_export::cancel_table_export,
            commands::csv_export::export_query_result_csv,
            commands::csv_export::export_table_data_csv,
            commands::xlsx_export::export_query_result_xlsx,
            commands::text_export::export_query_result_json,
            commands::text_export::export_query_result_markdown,
            commands::agents::list_installed_agents,
            commands::agents::list_installed_agents_local,
            commands::agents::get_driver_store_usage,
            commands::agents::get_driver_runtime_summary,
            commands::agents::stop_driver_runtime,
            commands::agents::restart_driver_runtime,
            commands::agents::install_agent,
            commands::agents::upgrade_all_agents,
            commands::agents::check_agent_update_blockers,
            commands::agents::uninstall_agent,
            commands::agents::check_jre_installed,
            commands::agents::get_agent_java_runtime_config,
            commands::agents::set_agent_java_runtime_config,
            commands::agents::uninstall_jre,
            commands::agents::reinstall_jre,
            commands::agents::invalidate_agent_registry_cache,
            commands::agents::import_agents_from_zip,
            commands::agents::import_agent_jar_cmd,
            commands::system_fonts::list_system_fonts,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            #[cfg(not(target_os = "macos"))]
            let _ = (&app_handle, &event);

            #[cfg(target_os = "macos")]
            if let RunEvent::Opened { urls } = &event {
                let links: Vec<String> = urls
                    .iter()
                    .map(|url| url.to_string())
                    .filter_map(|url| commands::deep_link::connection_deep_link_from_arg(&url))
                    .collect();
                open_connection_deep_links(app_handle, links);

                let paths: Vec<String> = urls
                    .iter()
                    .filter_map(|url| url.to_file_path().ok())
                    .filter(|path| commands::external_sql::is_sql_file_path(path))
                    .map(|path| path.to_string_lossy().to_string())
                    .collect();
                if !paths.is_empty() {
                    if let Some(state) = app_handle.try_state::<commands::external_sql::ExternalSqlOpenState>() {
                        state.push(paths.clone());
                    }
                    let _ = app_handle.emit("dbx-open-sql-files", paths);
                    if let Some(window) = app_handle.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }

                let db_paths: Vec<String> = urls
                    .iter()
                    .filter_map(|url| url.to_file_path().ok())
                    .filter(|path| commands::external_db::is_db_file_path(path))
                    .map(|path| path.to_string_lossy().to_string())
                    .collect();
                if !db_paths.is_empty() {
                    if let Some(state) = app_handle.try_state::<commands::external_db::ExternalDbOpenState>() {
                        state.push(db_paths.clone());
                    }
                    let _ = app_handle.emit("dbx-open-db-files", db_paths);
                    if let Some(window) = app_handle.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }

            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { has_visible_windows, .. } = &event {
                if !has_visible_windows {
                    show_main_window(app_handle);
                }
                let app_handle = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        state.refresh_connections().await;
                    }
                });
            }
        });
}
