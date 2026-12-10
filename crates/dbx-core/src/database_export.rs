use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::Write;
use std::time::Instant;
use tokio::sync::RwLock;

use crate::models::connection::DatabaseType;
use crate::sql_dialect::{qualified_table_name, quote_table_identifier};
use crate::transfer::format_pg_array_sql_literal;

static EXPORT_CANCELLED: std::sync::LazyLock<RwLock<HashSet<String>>> =
    std::sync::LazyLock::new(|| RwLock::new(HashSet::new()));

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseExportRequest {
    pub export_id: String,
    pub connection_id: String,
    pub database: String,
    pub schema: String,
    pub file_path: String,
    #[serde(default)]
    pub selected_tables: Vec<String>,
    pub include_structure: bool,
    pub include_data: bool,
    pub include_objects: bool,
    #[serde(default)]
    pub drop_table_if_exists: bool,
    pub batch_size: usize,
    #[serde(default)]
    pub skip_count: bool,
    #[serde(default)]
    pub row_limit_per_table: Option<u64>,
    #[serde(default)]
    pub max_part_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportProgress {
    pub export_id: String,
    pub current_object: String,
    pub object_index: usize,
    pub total_objects: usize,
    pub rows_exported: u64,
    pub total_rows: Option<u64>,
    pub elapsed_ms: u128,
    pub status: ExportStatus,
    pub error: Option<String>,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExportStatus {
    Running,
    Writing,
    Done,
    Error,
    Cancelled,
}

pub const DATABASE_EXPORT_ROW_LIMIT: usize = 10_000;
pub const DATABASE_EXPORT_PAGE_SIZE: usize = 500;
pub const DATABASE_EXPORT_INSERT_BATCH_SIZE: usize = 100;
pub const DATABASE_EXPORT_DEFAULT_BATCH_SIZE: usize = 10_000;
const DATABASE_EXPORT_PROGRESS_MIN_INTERVAL_MS: u128 = 250;

struct DatabaseExportProgressEmitter<F>
where
    F: Fn(ExportProgress),
{
    export_id: String,
    started_at: Instant,
    last_emit_ms: u128,
    truncated: bool,
    on_progress: F,
}

impl<F> DatabaseExportProgressEmitter<F>
where
    F: Fn(ExportProgress),
{
    fn new(export_id: String, started_at: Instant, on_progress: F) -> Self {
        Self { export_id, started_at, last_emit_ms: 0, truncated: false, on_progress }
    }

    fn emit(
        &mut self,
        current_object: impl Into<String>,
        object_index: usize,
        total_objects: usize,
        rows_exported: u64,
        total_rows: Option<u64>,
        status: ExportStatus,
        error: Option<String>,
    ) {
        let elapsed_ms = self.started_at.elapsed().as_millis();
        self.last_emit_ms = elapsed_ms;
        (self.on_progress)(ExportProgress {
            export_id: self.export_id.clone(),
            current_object: current_object.into(),
            object_index,
            total_objects,
            rows_exported,
            total_rows,
            elapsed_ms,
            status,
            error,
            truncated: self.truncated,
        });
    }

    fn emit_running_throttled(
        &mut self,
        current_object: impl Into<String>,
        object_index: usize,
        total_objects: usize,
        rows_exported: u64,
        total_rows: Option<u64>,
    ) {
        let elapsed_ms = self.started_at.elapsed().as_millis();
        if elapsed_ms.saturating_sub(self.last_emit_ms) < DATABASE_EXPORT_PROGRESS_MIN_INTERVAL_MS {
            return;
        }
        self.last_emit_ms = elapsed_ms;
        (self.on_progress)(ExportProgress {
            export_id: self.export_id.clone(),
            current_object: current_object.into(),
            object_index,
            total_objects,
            rows_exported,
            total_rows,
            elapsed_ms,
            status: ExportStatus::Running,
            error: None,
            truncated: self.truncated,
        });
    }
}

struct DatabaseExportPageState {
    use_keyset: bool,
    primary_keys: Vec<String>,
    pk_indices: Vec<usize>,
    last_pk_values: Vec<Value>,
    offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedTableSql {
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database_type: Option<DatabaseType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualified_table_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ddl: Option<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub column_types: Vec<Option<String>>,
    #[serde(default)]
    pub rows: Vec<Vec<Value>>,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildExportInsertStatementsOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database_type: Option<DatabaseType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qualified_table_name: Option<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub column_types: Vec<Option<String>>,
    #[serde(default)]
    pub rows: Vec<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_size: Option<usize>,
}

struct BuildExportInsertStatementsRefOptions<'a> {
    database_type: Option<DatabaseType>,
    schema: Option<&'a str>,
    table_name: Option<&'a str>,
    qualified_table_name: Option<&'a str>,
    columns: &'a [String],
    column_types: &'a [Option<String>],
    rows: &'a [Vec<Value>],
    batch_size: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildExportSqlInsertOptions {
    #[serde(flatten)]
    pub insert: BuildExportInsertStatementsOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildDatabaseSqlExportOptions {
    pub database_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_at: Option<String>,
    #[serde(default)]
    pub tables: Vec<ExportedTableSql>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_limit_per_table: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insert_batch_size: Option<usize>,
}

pub fn format_export_sql_literal(value: &Value) -> String {
    if value.is_null() {
        return "NULL".to_string();
    }
    if let Some(number) = value.as_number() {
        return number.to_string();
    }
    if let Some(value) = value.as_bool() {
        return if value { "TRUE" } else { "FALSE" }.to_string();
    }
    if let Some(arr) = value.as_array() {
        return format_pg_array_sql_literal(arr);
    }
    let text = value.as_str().map_or_else(|| value.to_string(), ToString::to_string);
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "''"))
}

fn format_export_sql_literal_typed(
    value: &Value,
    database_type: Option<DatabaseType>,
    column_type: Option<&str>,
) -> String {
    if matches!(database_type, Some(DatabaseType::Mysql)) && column_type.is_some_and(is_mysql_bit_type) {
        return format_mysql_bit_literal(value);
    }
    format_export_sql_literal(value)
}

fn is_mysql_bit_type(column_type: &str) -> bool {
    let trimmed = column_type.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower == "bit" || lower.starts_with("bit(") || lower.starts_with("bit ")
}

fn format_mysql_bit_literal(value: &Value) -> String {
    match value {
        Value::Null => "NULL".to_string(),
        Value::Bool(value) => {
            if *value {
                "1".to_string()
            } else {
                "0".to_string()
            }
        }
        Value::Number(value) => value.to_string(),
        Value::String(value) => {
            let trimmed = value.trim();
            if trimmed.eq_ignore_ascii_case("true") {
                return "1".to_string();
            }
            if trimmed.eq_ignore_ascii_case("false") {
                return "0".to_string();
            }
            if trimmed == "0" || trimmed == "1" {
                return trimmed.to_string();
            }
            if !trimmed.is_empty() && trimmed.bytes().all(|byte| byte == b'0' || byte == b'1') {
                return format!("b'{trimmed}'");
            }
            format!("'{}'", value.replace('\\', "\\\\").replace('\'', "''"))
        }
        other => format_export_sql_literal(other),
    }
}

pub fn build_export_insert_statements(options: BuildExportInsertStatementsOptions) -> Result<Vec<String>, String> {
    build_export_insert_statements_ref(BuildExportInsertStatementsRefOptions {
        database_type: options.database_type,
        schema: options.schema.as_deref(),
        table_name: options.table_name.as_deref(),
        qualified_table_name: options.qualified_table_name.as_deref(),
        columns: &options.columns,
        column_types: &options.column_types,
        rows: &options.rows,
        batch_size: options.batch_size,
    })
}

fn build_export_insert_statements_ref(
    options: BuildExportInsertStatementsRefOptions<'_>,
) -> Result<Vec<String>, String> {
    if options.columns.is_empty() || options.rows.is_empty() {
        return Ok(Vec::new());
    }

    let table = export_qualified_table_name(
        options.database_type,
        options.schema,
        options.table_name,
        options.qualified_table_name,
    )?;
    let batch_size = options.batch_size.unwrap_or(DATABASE_EXPORT_INSERT_BATCH_SIZE).max(1);
    let columns = options
        .columns
        .iter()
        .map(|column| quote_table_identifier(options.database_type, column))
        .collect::<Vec<_>>()
        .join(", ");
    let mut statements = Vec::new();

    for rows in options.rows.chunks(batch_size) {
        let values = rows
            .iter()
            .map(|row| {
                let values = row
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        format_export_sql_literal_typed(
                            value,
                            options.database_type,
                            options.column_types.get(index).and_then(|value| value.as_deref()),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({values})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        statements.push(format!("INSERT INTO {table} ({columns}) VALUES {values};"));
    }

    Ok(statements)
}

pub fn build_export_sql_insert(options: BuildExportSqlInsertOptions) -> Result<String, String> {
    build_export_insert_statements(options.insert).map(|statements| statements.join("\n"))
}

pub fn build_database_sql_export(options: BuildDatabaseSqlExportOptions) -> Result<String, String> {
    let exported_at = options.exported_at.unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
    let row_limit = options.row_limit_per_table.unwrap_or(DATABASE_EXPORT_ROW_LIMIT);
    let insert_batch_size = options.insert_batch_size.unwrap_or(DATABASE_EXPORT_INSERT_BATCH_SIZE);
    let mut lines = vec![
        "-- DBX database export".to_string(),
        format!("-- Database: {}", options.database_name),
        format!("-- Exported at: {exported_at}"),
        format!("-- Row limit per table: {row_limit}"),
        String::new(),
    ];

    for table in options.tables {
        if let Some(ddl) = table.ddl.as_ref().map(|ddl| ddl.trim()).filter(|ddl| !ddl.is_empty()) {
            let ddl = normalize_export_table_ddl(ddl, table.database_type);
            lines.push(format!("-- Structure for {}", table.display_name));
            lines.push(format!("{};", ddl.trim_end_matches(';')));
            lines.push(String::new());
        }

        lines.push(format!("-- Data for {}", table.display_name));
        if table.truncated {
            lines.push(format!("-- Exported rows: {} (truncated at {row_limit})", table.rows.len()));
        } else {
            lines.push(format!("-- Exported rows: {}", table.rows.len()));
        }

        let inserts = build_export_insert_statements(BuildExportInsertStatementsOptions {
            database_type: table.database_type,
            schema: table.schema,
            table_name: table.table_name,
            qualified_table_name: table.qualified_table_name,
            columns: table.columns,
            column_types: table.column_types,
            rows: table.rows,
            batch_size: Some(insert_batch_size),
        })?;
        if inserts.is_empty() {
            lines.push("-- No rows".to_string());
        } else {
            lines.extend(inserts);
        }
        lines.push(String::new());
    }

    Ok(lines.join("\n"))
}

fn export_qualified_table_name(
    database_type: Option<DatabaseType>,
    schema: Option<&str>,
    table_name: Option<&str>,
    qualified_name: Option<&str>,
) -> Result<String, String> {
    if let Some(name) = qualified_name.filter(|name| !name.trim().is_empty()) {
        return Ok(name.to_string());
    }
    let table_name = table_name
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| "tableName is required when qualifiedTableName is not provided".to_string())?;
    Ok(qualified_table_name(database_type, schema, table_name))
}

fn normalize_export_table_ddl(ddl: &str, database_type: Option<DatabaseType>) -> String {
    if database_type != Some(DatabaseType::Mysql) {
        return ddl.to_string();
    }

    static LEGACY_MYSQL_ROW_FORMAT_RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)\bROW_FORMAT\s*=\s*(COMPACT|REDUNDANT)\b").unwrap());

    LEGACY_MYSQL_ROW_FORMAT_RE.replace_all(ddl, "ROW_FORMAT=DYNAMIC").into_owned()
}

pub async fn is_export_cancelled(export_id: &str) -> bool {
    EXPORT_CANCELLED.read().await.contains(export_id)
}

pub async fn set_export_cancelled(export_id: &str) {
    EXPORT_CANCELLED.write().await.insert(export_id.to_string());
}

pub async fn clear_export_cancelled(export_id: &str) {
    EXPORT_CANCELLED.write().await.remove(export_id);
}

pub async fn export_database_sql_core(
    state: &crate::connection::AppState,
    request: &DatabaseExportRequest,
    on_progress: impl Fn(ExportProgress),
) -> Result<(), String> {
    let started_at = Instant::now();
    let mut progress = DatabaseExportProgressEmitter::new(request.export_id.clone(), started_at, on_progress);

    // 1. Get database type
    let db_type = state
        .configs
        .read()
        .await
        .get(&request.connection_id)
        .map(|c| c.db_type)
        .ok_or_else(|| format!("Connection config not found: {}", request.connection_id))?;

    // 2. Get pool
    let pool_key = state.get_or_create_pool(&request.connection_id, Some(&request.database)).await?;

    // 3. List tables
    let all_tables =
        crate::schema::list_tables_core(state, &request.connection_id, &request.database, &request.schema, None, None)
            .await?;
    let all_tables = filter_selected_table_infos(all_tables, &request.selected_tables);

    // 4. Create file, or a statement-aligned ZIP when a part size is set.
    let mut file = crate::sql_dump::open_export_output(&request.file_path, request.max_part_bytes.unwrap_or(0))?;

    // 5. Write header
    let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    writeln!(file, "-- Database export: {}", request.database).map_err(|e| format!("Failed to write file: {e}"))?;
    writeln!(file, "-- Date: {timestamp}").map_err(|e| format!("Failed to write file: {e}"))?;
    writeln!(file, "-- Generated by DBX").map_err(|e| format!("Failed to write file: {e}"))?;
    match request.row_limit_per_table.filter(|limit| *limit > 0) {
        Some(limit) => {
            writeln!(file, "-- Row limit per table: {limit}").map_err(|e| format!("Failed to write file: {e}"))?;
        }
        None => {
            writeln!(file, "-- Row limit per table: unlimited").map_err(|e| format!("Failed to write file: {e}"))?;
        }
    }
    writeln!(file).map_err(|e| format!("Failed to write file: {e}"))?;

    // 6. For MySQL: disable foreign key checks
    if matches!(db_type, DatabaseType::Mysql) {
        writeln!(file, "SET FOREIGN_KEY_CHECKS = 0;\n").map_err(|e| format!("Failed to write file: {e}"))?;
    }

    // 7. Separate tables and views
    let tables: Vec<_> = all_tables.iter().filter(|t| t.table_type != "VIEW").collect();
    let views: Vec<_> = all_tables.iter().filter(|t| t.table_type == "VIEW").collect();

    // 8. Calculate total objects
    let mut total_objects = tables.len() + views.len();

    // We'll add procedures/functions count later if include_objects
    let mut procedures: Vec<String> = Vec::new();
    let mut functions: Vec<String> = Vec::new();
    let mut triggers: Vec<String> = Vec::new();
    let mut events: Vec<String> = Vec::new();

    if request.include_objects && request.selected_tables.is_empty() {
        if let Ok(objects) =
            crate::schema::list_objects_core(state, &request.connection_id, &request.database, &request.schema).await
        {
            for obj in &objects {
                let ot = obj.object_type.to_uppercase();
                if ot.contains("PROCEDURE") {
                    procedures.push(obj.name.clone());
                } else if ot.contains("FUNCTION") {
                    functions.push(obj.name.clone());
                }
            }
        }
        if let Ok(extra) = crate::schema::list_trigger_and_event_names(
            state,
            &request.connection_id,
            &request.database,
            &request.schema,
        )
        .await
        {
            for (name, kind) in extra {
                match kind {
                    crate::db::ObjectSourceKind::Trigger => triggers.push(name),
                    crate::db::ObjectSourceKind::Event => events.push(name),
                    _ => {}
                }
            }
        }
        total_objects += procedures.len() + functions.len() + triggers.len() + events.len();
    }

    let mut object_index: usize = 0;

    // Export tables
    let batch_size = if request.batch_size == 0 { DATABASE_EXPORT_DEFAULT_BATCH_SIZE } else { request.batch_size };
    let insert_batch_size = batch_size.min(1000).max(1);

    for table_info in &tables {
        // Check cancellation
        if is_export_cancelled(&request.export_id).await {
            progress.emit(table_info.name.clone(), object_index, total_objects, 0, None, ExportStatus::Cancelled, None);
            return Ok(());
        }

        let table_name = &table_info.name;

        // Emit Running progress
        progress.emit(table_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

        // Export structure
        if request.include_structure {
            if request.drop_table_if_exists {
                writeln!(file, "{}\n", drop_table_if_exists_sql(table_name, &request.schema, &db_type))
                    .map_err(|e| format!("Failed to write file: {e}"))?;
            }
            match crate::schema::get_table_ddl_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                table_name,
            )
            .await
            {
                Ok(ddl) => {
                    let ddl = normalize_export_table_ddl(&ddl, Some(db_type));
                    writeln!(file, "{};\n", ddl).map_err(|e| format!("Failed to write file: {e}"))?;
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting table {table_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }
        }

        // Export data
        if request.include_data {
            // Get columns
            let columns = match crate::schema::get_columns_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                table_name,
            )
            .await
            {
                Ok(cols) => cols,
                Err(e) => {
                    writeln!(file, "-- ERROR exporting table {table_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                    object_index += 1;
                    continue;
                }
            };
            let col_names = columns.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
            let col_types = columns.iter().map(|c| Some(c.data_type.clone())).collect::<Vec<_>>();
            let primary_keys = columns.iter().filter(|c| c.is_primary_key).map(|c| c.name.clone()).collect::<Vec<_>>();

            if !col_names.is_empty() {
                let total_rows = database_export_total_rows(state, &pool_key, request, table_name, &db_type).await;
                let mut rows_exported: u64 = 0;
                let mut page_state = database_export_page_state(&col_names, primary_keys);
                let row_limit = request.row_limit_per_table.filter(|limit| *limit > 0);
                let mut truncated = false;

                loop {
                    if row_limit.is_some_and(|limit| rows_exported >= limit) {
                        truncated = true;
                        break;
                    }
                    // Check cancellation between batches
                    if is_export_cancelled(&request.export_id).await {
                        progress.emit(
                            table_name.clone(),
                            object_index,
                            total_objects,
                            rows_exported,
                            total_rows,
                            ExportStatus::Cancelled,
                            None,
                        );
                        return Ok(());
                    }

                    let sql = database_export_page_sql(
                        &col_names,
                        table_name,
                        &request.schema,
                        &db_type,
                        batch_size,
                        &page_state,
                    );

                    let result =
                        match crate::transfer::execute_on_pool_with_max_rows(state, &pool_key, &sql, Some(batch_size))
                            .await
                        {
                            Ok(r) => r,
                            Err(e) => {
                                writeln!(file, "-- ERROR exporting data for table {table_name}: {e}")
                                    .map_err(|e| format!("Failed to write file: {e}"))?;
                                break;
                            }
                        };

                    let row_count = result.rows.len();
                    if row_count == 0 {
                        break;
                    }

                    let mut rows = result.rows;
                    if let Some(limit) = row_limit {
                        let remaining = limit.saturating_sub(rows_exported) as usize;
                        if rows.len() > remaining {
                            rows.truncate(remaining);
                            truncated = true;
                        }
                    }
                    let row_count = rows.len();
                    if row_count == 0 {
                        truncated = true;
                        break;
                    }

                    let insert_statements =
                        build_export_insert_statements_ref(BuildExportInsertStatementsRefOptions {
                            database_type: Some(db_type),
                            schema: Some(request.schema.as_str()),
                            table_name: Some(table_name.as_str()),
                            qualified_table_name: None,
                            columns: &col_names,
                            column_types: &col_types,
                            rows: &rows,
                            batch_size: Some(insert_batch_size),
                        })?;

                    for insert_sql in insert_statements {
                        writeln!(file, "{}\n", insert_sql).map_err(|e| format!("Failed to write file: {e}"))?;
                    }

                    rows_exported += row_count as u64;
                    update_database_export_page_state(&mut page_state, &rows, row_count as u64);

                    progress.emit_running_throttled(
                        if truncated { format!("{table_name} (truncated)") } else { table_name.clone() },
                        object_index,
                        total_objects,
                        rows_exported,
                        total_rows,
                    );

                    if truncated || row_count < batch_size {
                        break;
                    }
                }
                if truncated {
                    progress.truncated = true;
                    writeln!(file, "-- Truncated at {rows_exported} rows\n")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }
        }

        object_index += 1;
    }

    // Export views (if include_objects)
    if request.include_objects {
        for view_info in &views {
            if is_export_cancelled(&request.export_id).await {
                return Err("Export cancelled".to_string());
            }

            let view_name = &view_info.name;

            progress.emit(view_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

            match crate::schema::get_object_source_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                view_name,
                crate::db::ObjectSourceKind::View,
            )
            .await
            {
                Ok(obj_source) => {
                    if !obj_source.source.is_empty() {
                        writeln!(file, "{};\n", obj_source.source).map_err(|e| format!("Failed to write file: {e}"))?;
                    }
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting view {view_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }

            object_index += 1;
        }

        // Export procedures
        for proc_name in &procedures {
            if is_export_cancelled(&request.export_id).await {
                return Err("Export cancelled".to_string());
            }

            progress.emit(proc_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

            match crate::schema::get_object_source_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                proc_name,
                crate::db::ObjectSourceKind::Procedure,
            )
            .await
            {
                Ok(obj_source) => {
                    if !obj_source.source.is_empty() {
                        writeln!(file, "{};\n", obj_source.source).map_err(|e| format!("Failed to write file: {e}"))?;
                    }
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting procedure {proc_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }

            object_index += 1;
        }

        // Export functions
        for func_name in &functions {
            if is_export_cancelled(&request.export_id).await {
                return Err("Export cancelled".to_string());
            }

            progress.emit(func_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

            match crate::schema::get_object_source_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                func_name,
                crate::db::ObjectSourceKind::Function,
            )
            .await
            {
                Ok(obj_source) => {
                    if !obj_source.source.is_empty() {
                        writeln!(file, "{};\n", obj_source.source).map_err(|e| format!("Failed to write file: {e}"))?;
                    }
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting function {func_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }

            object_index += 1;
        }

        for trigger_name in &triggers {
            if is_export_cancelled(&request.export_id).await {
                return Err("Export cancelled".to_string());
            }

            progress.emit(trigger_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

            match crate::schema::get_object_source_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                trigger_name,
                crate::db::ObjectSourceKind::Trigger,
            )
            .await
            {
                Ok(obj_source) => {
                    if !obj_source.source.is_empty() {
                        writeln!(file, "{};\n", obj_source.source).map_err(|e| format!("Failed to write file: {e}"))?;
                    }
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting trigger {trigger_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }

            object_index += 1;
        }

        for event_name in &events {
            if is_export_cancelled(&request.export_id).await {
                return Err("Export cancelled".to_string());
            }

            progress.emit(event_name.clone(), object_index, total_objects, 0, None, ExportStatus::Running, None);

            match crate::schema::get_object_source_core(
                state,
                &request.connection_id,
                &request.database,
                &request.schema,
                event_name,
                crate::db::ObjectSourceKind::Event,
            )
            .await
            {
                Ok(obj_source) => {
                    if !obj_source.source.is_empty() {
                        writeln!(file, "{};\n", obj_source.source).map_err(|e| format!("Failed to write file: {e}"))?;
                    }
                }
                Err(e) => {
                    writeln!(file, "-- ERROR exporting event {event_name}: {e}")
                        .map_err(|e| format!("Failed to write file: {e}"))?;
                }
            }

            object_index += 1;
        }
    }

    // For MySQL: re-enable foreign key checks
    if matches!(db_type, DatabaseType::Mysql) {
        writeln!(file, "SET FOREIGN_KEY_CHECKS = 1;").map_err(|e| format!("Failed to write file: {e}"))?;
    }

    file.finish()?;

    // Emit Done progress
    progress.emit(String::new(), object_index, total_objects, 0, None, ExportStatus::Done, None);

    Ok(())
}

async fn database_export_total_rows(
    state: &crate::connection::AppState,
    pool_key: &str,
    request: &DatabaseExportRequest,
    table_name: &str,
    db_type: &DatabaseType,
) -> Option<u64> {
    if request.skip_count {
        return None;
    }

    let count_query = crate::transfer::count_sql(table_name, &request.schema, db_type);
    match crate::transfer::execute_on_pool(state, pool_key, &count_query).await {
        Ok(result) => result.rows.first().and_then(|row| row.first()).and_then(|value| match value {
            Value::Number(number) => number.as_u64(),
            Value::String(text) => text.parse::<u64>().ok(),
            _ => None,
        }),
        Err(_) => None,
    }
}

fn database_export_page_state(col_names: &[String], primary_keys: Vec<String>) -> DatabaseExportPageState {
    let use_keyset = !primary_keys.is_empty() && primary_keys.iter().all(|primary_key| col_names.contains(primary_key));
    let pk_indices = if use_keyset {
        primary_keys
            .iter()
            .filter_map(|primary_key| col_names.iter().position(|column| column == primary_key))
            .collect()
    } else {
        Vec::new()
    };

    DatabaseExportPageState { use_keyset, primary_keys, pk_indices, last_pk_values: Vec::new(), offset: 0 }
}

fn database_export_page_sql(
    col_names: &[String],
    table_name: &str,
    schema: &str,
    db_type: &DatabaseType,
    batch_size: usize,
    page_state: &DatabaseExportPageState,
) -> String {
    if page_state.use_keyset {
        return crate::transfer::keyset_pagination_sql(
            col_names,
            table_name,
            schema,
            db_type,
            &page_state.primary_keys,
            &page_state.last_pk_values,
            batch_size,
        );
    }

    crate::transfer::pagination_sql(col_names, table_name, schema, db_type, page_state.offset, batch_size)
}

fn update_database_export_page_state(page_state: &mut DatabaseExportPageState, rows: &[Vec<Value>], row_count: u64) {
    if page_state.use_keyset {
        if let Some(last_row) = rows.last() {
            page_state.last_pk_values = page_state.pk_indices.iter().map(|&index| last_row[index].clone()).collect();
        }
    } else {
        page_state.offset += row_count;
    }
}

fn filter_selected_table_infos(
    tables: Vec<crate::types::TableInfo>,
    selected_tables: &[String],
) -> Vec<crate::types::TableInfo> {
    if selected_tables.is_empty() {
        return tables;
    }
    let selected: HashSet<&str> = selected_tables.iter().map(String::as_str).collect();
    tables.into_iter().filter(|table| selected.contains(table.name.as_str())).collect()
}

fn drop_table_if_exists_sql(table_name: &str, schema: &str, db_type: &DatabaseType) -> String {
    format!("DROP TABLE IF EXISTS {};", crate::transfer::qualified_table(table_name, schema, db_type))
}

#[cfg(test)]
mod tests {
    use super::{
        build_database_sql_export, build_export_insert_statements, database_export_page_sql,
        database_export_page_state, drop_table_if_exists_sql, filter_selected_table_infos, format_export_sql_literal,
        normalize_export_table_ddl, update_database_export_page_state, BuildDatabaseSqlExportOptions,
        BuildExportInsertStatementsOptions, ExportedTableSql, DATABASE_EXPORT_INSERT_BATCH_SIZE,
        DATABASE_EXPORT_ROW_LIMIT,
    };
    use crate::models::connection::DatabaseType;
    use crate::types::TableInfo;
    use serde_json::{json, Value};

    fn table(name: &str, table_type: &str) -> TableInfo {
        TableInfo {
            name: name.to_string(),
            table_type: table_type.to_string(),
            comment: None,
            parent_schema: None,
            parent_name: None,
        }
    }

    #[test]
    fn filters_export_tables_by_selected_names() {
        let tables = vec![table("users", "TABLE"), table("orders", "TABLE"), table("active_users", "VIEW")];

        let filtered = filter_selected_table_infos(tables, &["active_users".to_string(), "users".to_string()]);

        assert_eq!(filtered.iter().map(|table| table.name.as_str()).collect::<Vec<_>>(), vec!["users", "active_users"]);
    }

    #[test]
    fn keeps_all_export_tables_when_selection_is_empty() {
        let tables = vec![table("users", "TABLE"), table("orders", "TABLE")];

        let filtered = filter_selected_table_infos(tables.clone(), &[]);

        assert_eq!(filtered.iter().map(|table| table.name.as_str()).collect::<Vec<_>>(), vec!["users", "orders"]);
    }

    #[test]
    fn builds_drop_table_if_exists_with_qualified_mysql_name() {
        let sql = drop_table_if_exists_sql("users", "app", &DatabaseType::Mysql);

        assert_eq!(sql, "DROP TABLE IF EXISTS `users`;");
    }

    #[test]
    fn builds_drop_table_if_exists_without_empty_schema() {
        let sql = drop_table_if_exists_sql("users", "", &DatabaseType::Postgres);

        assert_eq!(sql, "DROP TABLE IF EXISTS \"users\";");
    }

    #[test]
    fn formats_sql_literals_for_export_inserts() {
        assert_eq!(format_export_sql_literal(&Value::Null), "NULL");
        assert_eq!(format_export_sql_literal(&json!(42)), "42");
        assert_eq!(format_export_sql_literal(&json!(true)), "TRUE");
        assert_eq!(format_export_sql_literal(&json!("O'Hara")), "'O''Hara'");
    }

    #[test]
    fn builds_batched_insert_statements_for_export() {
        let statements = build_export_insert_statements(BuildExportInsertStatementsOptions {
            database_type: Some(DatabaseType::Mysql),
            schema: None,
            table_name: Some("users".to_string()),
            qualified_table_name: None,
            columns: vec!["id".to_string(), "name".to_string()],
            column_types: Vec::new(),
            rows: vec![vec![json!(1), json!("Ada")], vec![json!(2), json!("O'Hara")], vec![json!(3), json!("Linus")]],
            batch_size: Some(2),
        })
        .unwrap();

        assert_eq!(
            statements,
            vec![
                "INSERT INTO `users` (`id`, `name`) VALUES (1, 'Ada'), (2, 'O''Hara');",
                "INSERT INTO `users` (`id`, `name`) VALUES (3, 'Linus');",
            ]
        );
    }

    #[test]
    fn mysql_bit_columns_export_without_quoted_string_values() {
        let statements = build_export_insert_statements(BuildExportInsertStatementsOptions {
            database_type: Some(DatabaseType::Mysql),
            schema: None,
            table_name: Some("flags".to_string()),
            qualified_table_name: None,
            columns: vec!["enabled".to_string(), "mask".to_string(), "label".to_string()],
            column_types: vec![Some("bit(1)".to_string()), Some("BIT(4)".to_string()), Some("varchar(20)".to_string())],
            rows: vec![vec![json!("1"), json!("1010"), json!("1010")], vec![json!(false), json!(3), json!("off")]],
            batch_size: Some(10),
        })
        .unwrap();

        assert_eq!(
            statements,
            vec!["INSERT INTO `flags` (`enabled`, `mask`, `label`) VALUES (1, b'1010', '1010'), (0, 3, 'off');"]
        );
    }

    #[test]
    fn database_export_uses_keyset_pagination_when_primary_keys_are_selected() {
        let columns = vec!["id".to_string(), "name".to_string()];
        let mut page_state = database_export_page_state(&columns, vec!["id".to_string()]);

        let first_sql = database_export_page_sql(&columns, "users", "", &DatabaseType::Mysql, 10_000, &page_state);
        update_database_export_page_state(&mut page_state, &[vec![json!(42), json!("Ada")]], 1);
        let next_sql = database_export_page_sql(&columns, "users", "", &DatabaseType::Mysql, 10_000, &page_state);

        assert_eq!(first_sql, "SELECT `id`, `name` FROM `users` ORDER BY `id` ASC LIMIT 10000");
        assert_eq!(next_sql, "SELECT `id`, `name` FROM `users` WHERE `id` > 42 ORDER BY `id` ASC LIMIT 10000");
    }

    #[test]
    fn database_export_falls_back_to_offset_when_no_primary_key_is_available() {
        let columns = vec!["id".to_string(), "name".to_string()];
        let mut page_state = database_export_page_state(&columns, Vec::new());

        update_database_export_page_state(&mut page_state, &[vec![json!(1), json!("Ada")]], 1);
        let sql = database_export_page_sql(&columns, "users", "", &DatabaseType::Mysql, 10_000, &page_state);

        assert_eq!(sql, "SELECT `id`, `name` FROM `users` LIMIT 10000 OFFSET 1");
    }

    #[test]
    fn builds_database_sql_export_with_ddl_before_data() {
        let sql = build_database_sql_export(BuildDatabaseSqlExportOptions {
            database_name: "app".to_string(),
            exported_at: Some("2026-05-02T00:00:00.000Z".to_string()),
            tables: vec![ExportedTableSql {
                display_name: "users".to_string(),
                database_type: Some(DatabaseType::Mysql),
                schema: None,
                table_name: Some("users".to_string()),
                qualified_table_name: None,
                ddl: Some("CREATE TABLE `users` (`id` int);".to_string()),
                columns: vec!["id".to_string()],
                column_types: Vec::new(),
                rows: vec![vec![json!(1)]],
                truncated: true,
            }],
            row_limit_per_table: Some(DATABASE_EXPORT_ROW_LIMIT),
            insert_batch_size: Some(DATABASE_EXPORT_INSERT_BATCH_SIZE),
        })
        .unwrap();

        assert_eq!(
            sql,
            [
                "-- DBX database export".to_string(),
                "-- Database: app".to_string(),
                "-- Exported at: 2026-05-02T00:00:00.000Z".to_string(),
                format!("-- Row limit per table: {DATABASE_EXPORT_ROW_LIMIT}"),
                String::new(),
                "-- Structure for users".to_string(),
                "CREATE TABLE `users` (`id` int);".to_string(),
                String::new(),
                "-- Data for users".to_string(),
                format!("-- Exported rows: 1 (truncated at {DATABASE_EXPORT_ROW_LIMIT})"),
                "INSERT INTO `users` (`id`) VALUES (1);".to_string(),
                String::new(),
            ]
            .join("\n")
        );
    }

    #[test]
    fn normalizes_legacy_mysql_row_format_for_export_compatibility() {
        let ddl = "CREATE TABLE `wide_table` (\n  `payload` varchar(4096) DEFAULT NULL\n) ENGINE=InnoDB DEFAULT CHARSET=utf8 ROW_FORMAT=COMPACT";

        let normalized = normalize_export_table_ddl(ddl, Some(DatabaseType::Mysql));

        assert_eq!(
            normalized,
            "CREATE TABLE `wide_table` (\n  `payload` varchar(4096) DEFAULT NULL\n) ENGINE=InnoDB DEFAULT CHARSET=utf8 ROW_FORMAT=DYNAMIC"
        );
    }

    #[test]
    fn normalizes_lowercase_redundant_mysql_row_format_for_export_compatibility() {
        let ddl = "CREATE TABLE `wide_table` (`payload` varchar(4096)) engine=InnoDB row_format = redundant";

        let normalized = normalize_export_table_ddl(ddl, Some(DatabaseType::Mysql));

        assert_eq!(normalized, "CREATE TABLE `wide_table` (`payload` varchar(4096)) engine=InnoDB ROW_FORMAT=DYNAMIC");
    }

    #[test]
    fn preserves_non_legacy_or_non_mysql_row_formats() {
        let mysql_ddl = "CREATE TABLE `ok` (`payload` text) ENGINE=InnoDB ROW_FORMAT=COMPRESSED";
        let postgres_ddl = "CREATE TABLE users (payload text) ROW_FORMAT=COMPACT";

        assert_eq!(normalize_export_table_ddl(mysql_ddl, Some(DatabaseType::Mysql)), mysql_ddl);
        assert_eq!(normalize_export_table_ddl(postgres_ddl, Some(DatabaseType::Postgres)), postgres_ddl);
    }
}
