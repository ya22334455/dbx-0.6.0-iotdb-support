use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

use crate::connection::AppState;
use crate::db;
use crate::models::connection::{default_query_timeout_secs, DatabaseType};
use crate::query::{execute_sql_statement_with_options, QueryExecutionOptions};

const DEFAULT_METADATA_LIMIT: usize = 200;
const DEFAULT_DATA_LIMIT: usize = 100;
const PREVIEW_SELECT_EXPANSION_LIMIT: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbDatabaseInfo {
    pub name: String,
    pub ttl: Option<String>,
    pub schema_region_group_num: Option<String>,
    pub data_region_group_num: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbDeviceInfo {
    pub path: String,
    pub is_aligned: Option<String>,
    pub template: Option<String>,
    pub ttl: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbTimeseriesInfo {
    pub path: String,
    pub alias: Option<String>,
    pub database: Option<String>,
    pub data_type: Option<String>,
    pub encoding: Option<String>,
    pub compression: Option<String>,
    pub tags: Option<String>,
    pub attributes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbPreviewRequest {
    pub path: String,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    #[serde(alias = "where_clause")]
    pub where_clause: Option<String>,
    #[serde(default)]
    pub timeseries_paths: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbPreviewResponse {
    pub sql: String,
    pub result: db::QueryResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCreateTimeseriesRequest {
    pub path: String,
    #[serde(alias = "data_type")]
    pub data_type: String,
    pub encoding: String,
    pub compression: String,
    pub alias: Option<String>,
    pub tags: Vec<(String, String)>,
    pub attributes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbInsertRecordRequest {
    pub device: String,
    pub timestamp: String,
    pub measurements: Vec<IotdbMeasurementValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbMeasurementValue {
    pub measurement: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbAlignedMeasurementRequest {
    pub measurement: String,
    #[serde(alias = "data_type")]
    pub data_type: String,
    pub encoding: String,
    pub compression: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCreateAlignedTimeseriesRequest {
    pub device: String,
    pub measurements: Vec<IotdbAlignedMeasurementRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbDeleteDataRequest {
    pub path: String,
    #[serde(alias = "where_clause")]
    pub where_clause: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbSetTtlRequest {
    pub path: String,
    pub ttl_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCsvImportRequest {
    pub device: String,
    pub file_path: String,
    pub timestamp_column: String,
    pub batch_size: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IotdbCsvImportSummary {
    pub rows_inserted: u64,
}

pub async fn iotdb_list_databases_core(
    state: &AppState,
    connection_id: &str,
) -> Result<Vec<IotdbDatabaseInfo>, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let result = execute_iotdb_sql(state, connection_id, "SHOW DATABASES", DEFAULT_METADATA_LIMIT).await?;
    Ok(result.rows.iter().map(|row| iotdb_database_info(&result.columns, row)).collect())
}

pub async fn iotdb_list_devices_core(
    state: &AppState,
    connection_id: &str,
    prefix: Option<&str>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<IotdbDeviceInfo>, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = iotdb_show_sql("SHOW DEVICES", prefix, limit.unwrap_or(DEFAULT_METADATA_LIMIT), offset)?;
    let result = execute_iotdb_sql(state, connection_id, &sql, limit.unwrap_or(DEFAULT_METADATA_LIMIT)).await?;
    Ok(result.rows.iter().map(|row| iotdb_device_info(&result.columns, row)).collect())
}

pub async fn iotdb_list_timeseries_core(
    state: &AppState,
    connection_id: &str,
    prefix: Option<&str>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<IotdbTimeseriesInfo>, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = iotdb_show_sql("SHOW TIMESERIES", prefix, limit.unwrap_or(DEFAULT_METADATA_LIMIT), offset)?;
    let result = execute_iotdb_sql(state, connection_id, &sql, limit.unwrap_or(DEFAULT_METADATA_LIMIT)).await?;
    Ok(result.rows.iter().map(|row| iotdb_timeseries_info(&result.columns, row)).collect())
}

pub async fn iotdb_preview_data_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbPreviewRequest,
) -> Result<IotdbPreviewResponse, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let path = validate_iotdb_path(&request.path)?;
    let limit = request.limit.unwrap_or(DEFAULT_DATA_LIMIT).clamp(1, 10_000);
    let offset = request.offset.unwrap_or(0);
    let where_clause = optional_where_clause(request.where_clause.as_deref())?;
    let fetch_limit = limit.saturating_add(1);
    let plan = preview_select_plan_for_path(state, connection_id, &path, request.timeseries_paths.as_deref()).await?;
    let sql = build_iotdb_preview_sql_from_plan(&plan, where_clause.as_deref(), fetch_limit, offset);
    let (sql, mut result) =
        execute_iotdb_preview_compat(state, connection_id, &plan, where_clause.as_deref(), fetch_limit, offset, &sql)
            .await?;
    if result.rows.len() > limit {
        result.rows.truncate(limit);
        result.has_more = true;
        result.truncated = false;
    } else {
        result.has_more = false;
    }
    Ok(IotdbPreviewResponse { sql, result })
}

pub async fn iotdb_create_timeseries_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbCreateTimeseriesRequest,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = build_create_timeseries_sql(&request)?;
    execute_iotdb_write_sql(state, connection_id, &sql).await
}

pub async fn iotdb_create_aligned_timeseries_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbCreateAlignedTimeseriesRequest,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = build_create_aligned_timeseries_sql(&request)?;
    execute_iotdb_write_sql(state, connection_id, &sql).await
}

pub async fn iotdb_delete_timeseries_core(
    state: &AppState,
    connection_id: &str,
    path: &str,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let path = validate_iotdb_path(path)?;
    execute_iotdb_write_sql(state, connection_id, &format!("DELETE TIMESERIES {path}")).await
}

pub async fn iotdb_insert_record_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbInsertRecordRequest,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = build_insert_record_sql(&request)?;
    execute_iotdb_write_sql(state, connection_id, &sql).await
}

pub async fn iotdb_delete_data_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbDeleteDataRequest,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let path = validate_iotdb_path(&request.path)?;
    let where_clause = required_where_clause(&request.where_clause)?;
    execute_iotdb_write_sql(state, connection_id, &format!("DELETE FROM {path} WHERE {where_clause}")).await
}

pub async fn iotdb_set_ttl_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbSetTtlRequest,
) -> Result<db::QueryResult, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let sql = build_set_ttl_sql(&request)?;
    execute_iotdb_write_sql(state, connection_id, &sql).await
}

pub async fn iotdb_import_csv_core(
    state: &AppState,
    connection_id: &str,
    request: IotdbCsvImportRequest,
) -> Result<IotdbCsvImportSummary, String> {
    ensure_iotdb_connection(state, connection_id).await?;
    let device = validate_iotdb_path(&request.device)?;
    let file_path = request.file_path.trim().to_string();
    if file_path.is_empty() {
        return Err("IoTDB CSV file path is required".to_string());
    }
    let timestamp_column = request.timestamp_column.trim();
    if timestamp_column.is_empty() {
        return Err("IoTDB CSV timestamp column is required".to_string());
    }
    let timestamp_column = timestamp_column.to_string();
    let batch_size = request.batch_size.unwrap_or(500).clamp(1, 5_000);

    let batches = tokio::task::spawn_blocking(move || {
        build_csv_insert_batches(&device, &file_path, &timestamp_column, batch_size)
    })
    .await
    .map_err(|e| format!("IoTDB CSV import task failed: {e}"))??;

    let mut rows_inserted = 0_u64;
    for (sql, rows) in batches {
        execute_iotdb_write_sql(state, connection_id, &sql).await?;
        rows_inserted += rows;
    }
    Ok(IotdbCsvImportSummary { rows_inserted })
}

async fn execute_iotdb_sql(
    state: &AppState,
    connection_id: &str,
    sql: &str,
    max_rows: usize,
) -> Result<db::QueryResult, String> {
    let timeout_secs = iotdb_query_timeout_secs(state, connection_id).await;
    execute_sql_statement_with_options(
        state,
        connection_id,
        "",
        sql,
        None,
        None,
        QueryExecutionOptions {
            max_rows: Some(max_rows),
            fetch_size: Some(max_rows.clamp(1, 500)),
            timeout_secs: Some(timeout_secs),
            ..Default::default()
        },
    )
    .await
}

async fn execute_iotdb_write_sql(state: &AppState, connection_id: &str, sql: &str) -> Result<db::QueryResult, String> {
    execute_iotdb_sql(state, connection_id, sql, 1).await
}

async fn iotdb_query_timeout_secs(state: &AppState, connection_id: &str) -> u64 {
    state
        .configs
        .read()
        .await
        .get(connection_id)
        .map(|config| config.effective_query_timeout_secs())
        .unwrap_or_else(default_query_timeout_secs)
}

async fn ensure_iotdb_connection(state: &AppState, connection_id: &str) -> Result<(), String> {
    let config = state.configs.read().await.get(connection_id).cloned().ok_or("Connection config not found")?;
    if config.db_type != DatabaseType::Iotdb {
        return Err("Not an Apache IoTDB connection".to_string());
    }
    state.get_or_create_pool(connection_id, None).await.map(|_| ())
}

fn iotdb_show_sql(command: &str, prefix: Option<&str>, limit: usize, offset: Option<usize>) -> Result<String, String> {
    let limit = limit.clamp(1, 10_000);
    let prefix = prefix.map(str::trim).filter(|value| !value.is_empty());
    let mut sql = if let Some(prefix) = prefix {
        let path = iotdb_metadata_pattern(prefix)?;
        format!("{command} {path} LIMIT {limit}")
    } else {
        format!("{command} LIMIT {limit}")
    };
    if let Some(offset) = offset.filter(|offset| *offset > 0) {
        sql.push_str(&format!(" OFFSET {offset}"));
    }
    Ok(sql)
}

fn iotdb_metadata_pattern(prefix: &str) -> Result<String, String> {
    let path = validate_iotdb_path(prefix)?;
    if path.contains('*') {
        return Ok(path);
    }
    if path == "root" {
        return Ok("root.**".to_string());
    }
    Ok(format!("{path}.**"))
}

fn build_create_timeseries_sql(request: &IotdbCreateTimeseriesRequest) -> Result<String, String> {
    let path = validate_iotdb_path(&request.path)?;
    let data_type = validate_iotdb_keyword("data type", &request.data_type)?;
    let encoding = validate_iotdb_keyword("encoding", &request.encoding)?;
    let compression = validate_iotdb_keyword("compression", &request.compression)?;
    let mut sql =
        format!("CREATE TIMESERIES {path} WITH DATATYPE={data_type}, ENCODING={encoding}, COMPRESSOR={compression}");

    if let Some(alias) = request.alias.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        sql.push_str(" ALIAS ");
        sql.push_str(&quote_iotdb_string(alias));
    }
    if !request.tags.is_empty() {
        sql.push_str(" TAGS(");
        sql.push_str(&format_key_values(&request.tags)?);
        sql.push(')');
    }
    if !request.attributes.is_empty() {
        sql.push_str(" ATTRIBUTES(");
        sql.push_str(&format_key_values(&request.attributes)?);
        sql.push(')');
    }
    Ok(sql)
}

fn build_insert_record_sql(request: &IotdbInsertRecordRequest) -> Result<String, String> {
    let device = validate_iotdb_path(&request.device)?;
    let timestamp = validate_iotdb_timestamp(&request.timestamp)?;
    if request.measurements.is_empty() {
        return Err("At least one measurement value is required".to_string());
    }

    let mut measurements = Vec::with_capacity(request.measurements.len());
    let mut values = Vec::with_capacity(request.measurements.len());
    for measurement in &request.measurements {
        measurements.push(validate_iotdb_identifier("measurement", &measurement.measurement)?);
        values.push(validate_iotdb_value(&measurement.value)?);
    }

    Ok(format!("INSERT INTO {device}(timestamp,{}) VALUES({timestamp},{})", measurements.join(","), values.join(",")))
}

fn build_create_aligned_timeseries_sql(request: &IotdbCreateAlignedTimeseriesRequest) -> Result<String, String> {
    let device = validate_iotdb_path(&request.device)?;
    if request.measurements.is_empty() {
        return Err("At least one aligned measurement is required".to_string());
    }

    let mut definitions = Vec::with_capacity(request.measurements.len());
    for measurement in &request.measurements {
        let name = validate_iotdb_identifier("measurement", &measurement.measurement)?;
        let data_type = validate_iotdb_keyword("data type", &measurement.data_type)?;
        let encoding = validate_iotdb_keyword("encoding", &measurement.encoding)?;
        let compression = validate_iotdb_keyword("compression", &measurement.compression)?;
        definitions.push(format!("{name} {data_type} ENCODING={encoding} COMPRESSOR={compression}"));
    }
    Ok(format!("CREATE ALIGNED TIMESERIES {device}({})", definitions.join(", ")))
}

fn build_set_ttl_sql(request: &IotdbSetTtlRequest) -> Result<String, String> {
    let path = validate_iotdb_path(&request.path)?;
    Ok(format!("SET TTL TO {path} {}", request.ttl_ms))
}

fn build_csv_insert_batches(
    device: &str,
    file_path: &str,
    timestamp_column: &str,
    batch_size: usize,
) -> Result<Vec<(String, u64)>, String> {
    let mut reader = csv::Reader::from_path(Path::new(file_path)).map_err(|e| format!("IoTDB CSV open failed: {e}"))?;
    let headers = reader.headers().map_err(|e| format!("IoTDB CSV header read failed: {e}"))?.clone();
    let timestamp_index = headers
        .iter()
        .position(|header| header.trim().eq_ignore_ascii_case(timestamp_column))
        .ok_or_else(|| format!("IoTDB CSV timestamp column not found: {timestamp_column}"))?;
    let mut measurement_indexes = Vec::new();
    let mut measurement_names = Vec::new();
    for (index, header) in headers.iter().enumerate() {
        if index == timestamp_index {
            continue;
        }
        let name = header.trim();
        if name.is_empty() {
            return Err(format!("IoTDB CSV column {} has an empty header", index + 1));
        }
        measurement_indexes.push(index);
        measurement_names.push(validate_iotdb_identifier("measurement", name)?);
    }
    if measurement_names.is_empty() {
        return Err("IoTDB CSV requires at least one measurement column".to_string());
    }

    let mut batches = Vec::new();
    let mut values = Vec::with_capacity(batch_size);
    let mut rows_in_batch = 0_u64;
    for (row_index, row) in reader.records().enumerate() {
        let record = row.map_err(|e| format!("IoTDB CSV row {} read failed: {e}", row_index + 2))?;
        let raw_time = record.get(timestamp_index).unwrap_or("").trim();
        if raw_time.is_empty() {
            return Err(format!("IoTDB CSV row {} has an empty timestamp", row_index + 2));
        }
        let timestamp = validate_iotdb_timestamp(raw_time)?;
        let mut row_values = Vec::with_capacity(measurement_indexes.len());
        for (measurement_index, measurement_name) in measurement_indexes.iter().zip(measurement_names.iter()) {
            let raw_value = record.get(*measurement_index).unwrap_or("").trim();
            if raw_value.is_empty() {
                return Err(format!("IoTDB CSV row {} column {measurement_name} is empty", row_index + 2));
            }
            row_values.push(validate_iotdb_value(raw_value)?);
        }
        values.push(format!("({timestamp},{})", row_values.join(",")));
        rows_in_batch += 1;
        if values.len() >= batch_size {
            batches.push((csv_insert_sql(device, &measurement_names, &values), rows_in_batch));
            values.clear();
            rows_in_batch = 0;
        }
    }
    if !values.is_empty() {
        batches.push((csv_insert_sql(device, &measurement_names, &values), rows_in_batch));
    }
    Ok(batches)
}

fn csv_insert_sql(device: &str, measurement_names: &[String], values: &[String]) -> String {
    format!("INSERT INTO {device}(timestamp,{}) VALUES {}", measurement_names.join(","), values.join(","))
}

async fn execute_iotdb_preview_compat(
    state: &AppState,
    connection_id: &str,
    plan: &PreviewSelectPlan,
    where_clause: Option<&str>,
    limit: usize,
    offset: usize,
    sql: &str,
) -> Result<(String, db::QueryResult), String> {
    match execute_iotdb_sql(state, connection_id, sql, limit).await {
        Ok(result) => Ok((sql.to_string(), result)),
        Err(error) if is_iotdb_binary_column_error(&error) => {
            for cast_type in ["TEXT", "STRING"] {
                if let Some(cast_sql) = rewrite_select_list_as_cast(sql, cast_type) {
                    if let Ok(result) = execute_iotdb_sql(state, connection_id, &cast_sql, limit).await {
                        return Ok((cast_sql, result));
                    }
                }
            }
            if plan.select_list.trim() != "*" {
                let merged =
                    execute_preview_by_measurement(state, connection_id, plan, where_clause, limit, offset).await?;
                return Ok((sql.to_string(), merged));
            }
            Err(error)
        }
        Err(error) => Err(error),
    }
}

fn is_iotdb_binary_column_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("binarycolumn") || (lower.contains("org.apache.tsfile") && lower.contains("column"))
}

fn rewrite_select_list_as_cast(sql: &str, data_type: &str) -> Option<String> {
    let upper = sql.to_ascii_uppercase();
    let select_at = upper.find("SELECT ")?;
    let from_at = upper.find(" FROM ")?;
    if from_at <= select_at + 7 {
        return None;
    }
    let list = sql[select_at + 7..from_at].trim();
    if list.is_empty() || list == "*" || list.to_ascii_uppercase().contains("CAST(") {
        return None;
    }
    let casted = list
        .split(',')
        .map(|part| {
            let expr = part.trim();
            let alias = expr.rsplit('.').next().unwrap_or(expr);
            format!("CAST({expr} AS {data_type}) AS {alias}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{}{casted}{}", &sql[..=select_at + 6], &sql[from_at..]))
}

async fn execute_preview_by_measurement(
    state: &AppState,
    connection_id: &str,
    plan: &PreviewSelectPlan,
    where_clause: Option<&str>,
    limit: usize,
    offset: usize,
) -> Result<db::QueryResult, String> {
    let measurements = plan
        .select_list
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "*")
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    if measurements.is_empty() {
        return Err("IoTDB preview has no measurements to query".to_string());
    }

    let mut columns = vec!["Time".to_string()];
    columns.extend(
        measurements
            .iter()
            .map(|measurement| measurement.rsplit('.').next().unwrap_or(measurement).trim_matches('`').to_string()),
    );
    let mut by_time: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    let mut execution_time_ms = 0;

    for (index, measurement) in measurements.iter().enumerate() {
        let sql = build_iotdb_preview_sql_from_plan(
            &PreviewSelectPlan { from_path: plan.from_path.clone(), select_list: measurement.clone() },
            where_clause,
            limit,
            offset,
        );
        let part = execute_iotdb_sql(state, connection_id, &sql, limit).await?;
        execution_time_ms += part.execution_time_ms;
        let time_idx = part
            .columns
            .iter()
            .position(|column| column.eq_ignore_ascii_case("Time") || column.eq_ignore_ascii_case("time"))
            .unwrap_or(0);
        let value_idx = (0..part.columns.len()).find(|idx| *idx != time_idx).unwrap_or(time_idx);
        for row in part.rows {
            let time = row.get(time_idx).cloned().unwrap_or(serde_json::Value::Null);
            let key = match &time {
                serde_json::Value::String(value) => value.clone(),
                serde_json::Value::Number(value) => value.to_string(),
                other => other.to_string(),
            };
            let entry = by_time.entry(key).or_insert_with(|| {
                let mut values = vec![serde_json::Value::Null; columns.len()];
                values[0] = time;
                values
            });
            if let Some(value) = row.get(value_idx) {
                entry[index + 1] = value.clone();
            }
        }
    }

    Ok(db::QueryResult {
        columns,
        rows: by_time.into_values().collect(),
        affected_rows: 0,
        execution_time_ms,
        truncated: false,
        session_id: None,
        has_more: false,
    })
}

fn build_iotdb_preview_sql_from_plan(
    plan: &PreviewSelectPlan,
    where_clause: Option<&str>,
    limit: usize,
    offset: usize,
) -> String {
    let mut sql = format!("SELECT {} FROM {}", plan.select_list, plan.from_path);
    if let Some(where_clause) = where_clause {
        sql.push_str(" WHERE ");
        sql.push_str(where_clause);
    }
    sql.push_str(&format!(" LIMIT {limit}"));
    if offset > 0 {
        sql.push_str(&format!(" OFFSET {offset}"));
    }
    sql
}

async fn preview_select_plan_for_path(
    state: &AppState,
    connection_id: &str,
    path: &str,
    timeseries_paths: Option<&[String]>,
) -> Result<PreviewSelectPlan, String> {
    if let Some(paths) = timeseries_paths.filter(|paths| !paths.is_empty()) {
        return Ok(build_preview_select_plan(path, paths.iter().map(String::as_str), PREVIEW_SELECT_EXPANSION_LIMIT));
    }
    let timeseries =
        iotdb_list_timeseries_core(state, connection_id, Some(path), Some(PREVIEW_SELECT_EXPANSION_LIMIT + 1), None)
            .await?;
    Ok(build_preview_select_plan(
        path,
        timeseries.iter().map(|item| item.path.as_str()),
        PREVIEW_SELECT_EXPANSION_LIMIT,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PreviewSelectPlan {
    from_path: String,
    select_list: String,
}

fn build_preview_select_plan<'a, I>(path: &str, timeseries_paths: I, max_columns: usize) -> PreviewSelectPlan
where
    I: IntoIterator<Item = &'a str>,
{
    let device_key = iotdb_path_key(path);
    let prefix = format!("{device_key}.");
    let mut seen = HashSet::new();
    let mut measurements = Vec::new();
    for series_path in timeseries_paths {
        if let Some((device_path, measurement)) = split_exact_timeseries_path(series_path, path) {
            return PreviewSelectPlan { from_path: device_path, select_list: measurement };
        }

        let series_key = iotdb_path_key(series_path);
        let Some(relative) = series_key.strip_prefix(&prefix) else { continue };
        if relative.is_empty() || !seen.insert(relative.to_string()) {
            continue;
        }
        measurements.push(quote_iotdb_select_expr(relative));
        if measurements.len() >= max_columns {
            break;
        }
    }
    PreviewSelectPlan {
        from_path: path.to_string(),
        select_list: if measurements.is_empty() { "*".to_string() } else { measurements.join(", ") },
    }
}

fn split_exact_timeseries_path(series_path: &str, searched_path: &str) -> Option<(String, String)> {
    if iotdb_path_key(series_path) != iotdb_path_key(searched_path) {
        return None;
    }
    let (device_path, measurement) = searched_path.rsplit_once('.')?;
    if device_path.is_empty() || measurement.is_empty() {
        return None;
    }
    Some((device_path.to_string(), quote_iotdb_select_expr(measurement.trim_matches('`'))))
}

fn iotdb_path_key(path: &str) -> String {
    path.replace('`', "")
}

fn quote_iotdb_select_expr(expr: &str) -> String {
    expr.split('.')
        .map(|segment| {
            let segment = segment.trim().trim_matches('`');
            if needs_iotdb_quotes(segment) {
                format!("`{segment}`")
            } else {
                segment.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn needs_iotdb_quotes(segment: &str) -> bool {
    let Some(first) = segment.chars().next() else {
        return true;
    };
    first.is_ascii_digit() || !segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn format_key_values(values: &[(String, String)]) -> Result<String, String> {
    let mut formatted = Vec::with_capacity(values.len());
    for (key, value) in values {
        let key = validate_iotdb_identifier("key", key)?;
        formatted.push(format!("{key}={}", quote_iotdb_string(value)));
    }
    Ok(formatted.join(", "))
}

fn iotdb_database_info(columns: &[String], row: &[serde_json::Value]) -> IotdbDatabaseInfo {
    IotdbDatabaseInfo {
        name: cell_by_candidates(columns, row, &["Database", "database", "storage group", "storage_group"])
            .unwrap_or_default(),
        ttl: cell_by_candidates(columns, row, &["TTL", "ttl"]),
        schema_region_group_num: cell_by_candidates(columns, row, &["SchemaRegionGroupNum", "schema_region_group_num"]),
        data_region_group_num: cell_by_candidates(columns, row, &["DataRegionGroupNum", "data_region_group_num"]),
    }
}

fn iotdb_device_info(columns: &[String], row: &[serde_json::Value]) -> IotdbDeviceInfo {
    IotdbDeviceInfo {
        path: cell_by_candidates(columns, row, &["Device", "device", "devices"]).unwrap_or_default(),
        is_aligned: cell_by_candidates(columns, row, &["IsAligned", "is_aligned"]),
        template: cell_by_candidates(columns, row, &["Template", "template"]),
        ttl: cell_by_candidates(columns, row, &["TTL", "ttl"]),
    }
}

fn iotdb_timeseries_info(columns: &[String], row: &[serde_json::Value]) -> IotdbTimeseriesInfo {
    IotdbTimeseriesInfo {
        path: cell_by_candidates(columns, row, &["Timeseries", "timeseries", "Path", "path"]).unwrap_or_default(),
        alias: cell_by_candidates(columns, row, &["Alias", "alias"]),
        database: cell_by_candidates(columns, row, &["Database", "database"]),
        data_type: cell_by_candidates(columns, row, &["DataType", "dataType", "data_type"]),
        encoding: cell_by_candidates(columns, row, &["Encoding", "encoding"]),
        compression: cell_by_candidates(columns, row, &["Compression", "Compressor", "compression", "compressor"]),
        tags: cell_by_candidates(columns, row, &["Tags", "tags"]),
        attributes: cell_by_candidates(columns, row, &["Attributes", "attributes"]),
    }
}

fn cell_by_candidates(columns: &[String], row: &[serde_json::Value], candidates: &[&str]) -> Option<String> {
    candidates
        .iter()
        .find_map(|candidate| {
            columns.iter().position(|column| column.eq_ignore_ascii_case(candidate)).and_then(|index| row.get(index))
        })
        .and_then(cell_to_string)
}

fn cell_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Null => None,
        serde_json::Value::String(value) => Some(value.clone()),
        serde_json::Value::Number(value) => Some(value.to_string()),
        serde_json::Value::Bool(value) => Some(value.to_string()),
        value => Some(value.to_string()),
    }
}

fn optional_where_clause(value: Option<&str>) -> Result<Option<String>, String> {
    value.map(str::trim).filter(|value| !value.is_empty()).map(validate_iotdb_where_clause).transpose()
}

fn required_where_clause(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("IoTDB delete data requires an explicit WHERE condition".to_string());
    }
    validate_iotdb_where_clause(trimmed)
}

fn validate_iotdb_where_clause(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("IoTDB WHERE condition is required".to_string());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains(';') || lower.contains("--") || lower.contains("/*") || lower.contains("*/") {
        return Err("IoTDB WHERE condition must be a single condition without SQL comments".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_iotdb_path(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("IoTDB path is required".to_string());
    }
    if trimmed.contains(';') || trimmed.contains(char::is_whitespace) || trimmed.contains("--") {
        return Err("IoTDB path must be a single path such as root.sg.device or root.sg.device.sensor".to_string());
    }
    if !trimmed.starts_with("root.") && trimmed != "root" {
        return Err("IoTDB path must start with root".to_string());
    }
    Ok(trimmed.to_string())
}

fn validate_iotdb_identifier(label: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("IoTDB {label} is required"));
    }
    if !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("IoTDB {label} must contain only letters, numbers, and underscore"));
    }
    Ok(trimmed.to_string())
}

fn validate_iotdb_keyword(label: &str, value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("IoTDB {label} is required"));
    }
    if !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("IoTDB {label} contains unsupported characters"));
    }
    Ok(trimmed.to_ascii_uppercase())
}

fn validate_iotdb_timestamp(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("IoTDB timestamp is required".to_string());
    }
    if trimmed.eq_ignore_ascii_case("now()") {
        return Ok("now()".to_string());
    }
    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Ok(trimmed.to_string());
    }
    Ok(quote_iotdb_string(trimmed))
}

fn validate_iotdb_value(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("IoTDB measurement value is required".to_string());
    }
    if trimmed.eq_ignore_ascii_case("true")
        || trimmed.eq_ignore_ascii_case("false")
        || trimmed.eq_ignore_ascii_case("null")
        || trimmed.parse::<f64>().is_ok()
    {
        return Ok(trimmed.to_string());
    }
    Ok(quote_iotdb_string(trimmed))
}

fn quote_iotdb_string(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

// Tree-dialect max_time/min_time and max_by/min_by(Time, ...) aggregates return
// epoch values as plain INT64. For an unaliased column the aggregate is visible
// in the column name, while `AS alias` replaces that name. The SELECT list is
// scanned here to recover aliased time-aggregate columns (aligned with upstream
// t8y2/dbx commits 67e5ae919 and 9f69e0b49).

pub fn normalize_iotdb_time_aggregate_result(result: &mut db::QueryResult, sql: &str, url_params: Option<&str>) {
    if is_iotdb_table_dialect(url_params) || result.columns.is_empty() || result.rows.is_empty() {
        return;
    }
    let aliases = time_aggregation_aliases(sql);
    let target_indices: Vec<usize> = result
        .columns
        .iter()
        .enumerate()
        .filter_map(|(index, column)| {
            if aliases.contains(column) || is_time_aggregation_expression(column) {
                Some(index)
            } else {
                None
            }
        })
        .collect();
    if target_indices.is_empty() {
        return;
    }
    let explicit_precision = explicit_iotdb_timestamp_precision(url_params);
    for row in &mut result.rows {
        for &col_idx in &target_indices {
            if let Some(cell) = row.get_mut(col_idx) {
                if let Some(epoch) = parse_epoch_integer_cell(cell) {
                    if let Some(formatted) = format_iotdb_epoch(epoch, explicit_precision) {
                        *cell = serde_json::Value::String(formatted);
                    }
                }
            }
        }
    }
}

pub fn time_aggregation_aliases(sql: &str) -> std::collections::HashSet<String> {
    let mut aliases = std::collections::HashSet::new();
    for item in select_list_items(sql) {
        if let Some((expression, alias)) = split_result_column_alias(item) {
            if is_time_aggregation_expression(expression) {
                aliases.insert(alias);
            }
        }
    }
    aliases
}

pub fn is_time_aggregation_expression(expression: &str) -> bool {
    let call = expression.trim();
    let bytes = call.as_bytes();
    let mut name_end = 0;
    while name_end < bytes.len() && is_function_name_byte(bytes[name_end]) {
        name_end += 1;
    }
    let name = &call[..name_end];
    let is_direct_time_fn = name.eq_ignore_ascii_case("max_time") || name.eq_ignore_ascii_case("min_time");
    let is_by_time_fn = name.eq_ignore_ascii_case("max_by") || name.eq_ignore_ascii_case("min_by");
    if !is_direct_time_fn && !is_by_time_fn {
        return false;
    }
    let rest = call[name_end..].trim_start_matches([' ', '\t', '\r', '\n']);
    let Some(arguments) = call_arguments(rest) else {
        return false;
    };
    if is_direct_time_fn {
        return !arguments.trim().is_empty();
    }
    match arguments.find(',') {
        Some(comma) if comma > 0 => arguments[..comma].trim().eq_ignore_ascii_case("time"),
        _ => false,
    }
}

fn call_arguments(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' | b'`' => {
                i = skip_quoted_bytes(bytes, i);
                continue;
            }
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return if i == bytes.len() - 1 { Some(&text[1..i]) } else { None };
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn select_list_items(sql: &str) -> Vec<&str> {
    let bytes = sql.as_bytes();
    let mut i = skip_space_bytes(bytes, 0);
    if !has_keyword_at(sql, i, "select") {
        return Vec::new();
    }
    i = skip_space_bytes(bytes, i + "select".len());
    if has_keyword_at(sql, i, "last") {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut start = i;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' | b'`' => {
                i = skip_quoted_bytes(bytes, i);
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                items.push(&sql[start..i]);
                start = i + 1;
            }
            _ if depth == 0 && (has_keyword_at(sql, i, "from") || has_keyword_at(sql, i, "into")) => {
                items.push(&sql[start..i]);
                return items;
            }
            _ => {}
        }
        i += 1;
    }
    Vec::new()
}

fn split_result_column_alias(item: &str) -> Option<(&str, String)> {
    let bytes = item.as_bytes();
    let mut depth = 0usize;
    let mut as_index: Option<usize> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' | b'`' => {
                i = skip_quoted_bytes(bytes, i);
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            _ if depth == 0 && has_keyword_at(item, i, "as") => {
                as_index = Some(i);
            }
            _ => {}
        }
        i += 1;
    }
    let as_idx = as_index?;
    let raw = item[as_idx + "as".len()..].trim();
    if raw.is_empty() {
        return None;
    }
    Some((&item[..as_idx], unquote_alias(raw)))
}

fn unquote_alias(alias: &str) -> String {
    let bytes = alias.as_bytes();
    if bytes.len() >= 2 {
        let quote = bytes[0];
        if matches!(quote, b'\'' | b'"' | b'`') && bytes[bytes.len() - 1] == quote {
            let quote_char = quote as char;
            let doubled = format!("{quote_char}{quote_char}");
            let single = quote_char.to_string();
            return alias[1..alias.len() - 1].replace(&doubled, &single);
        }
    }
    alias.to_string()
}

fn skip_quoted_bytes(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == quote {
            if i + 1 < bytes.len() && bytes[i + 1] == quote {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn skip_space_bytes(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n') {
        index += 1;
    }
    index
}

// '.' and every character IoTDB allows in an unquoted name count as part of a
// word, so a path node such as `root.from.s1` or an identifier such as `x$as`
// is never read as a clause keyword.
fn has_keyword_at(text: &str, index: usize, keyword: &str) -> bool {
    let bytes = text.as_bytes();
    let end = index + keyword.len();
    if end > bytes.len() || !text.is_char_boundary(index) || !text.is_char_boundary(end) {
        return false;
    }
    if !text[index..end].eq_ignore_ascii_case(keyword) {
        return false;
    }
    if index > 0 && is_iotdb_word_byte(bytes[index - 1]) {
        return false;
    }
    end == bytes.len() || !is_iotdb_word_byte(bytes[end])
}

fn is_function_name_byte(b: u8) -> bool {
    b == b'_' || b.is_ascii_alphanumeric()
}

// Covers IoTDB's unquoted name characters (NAME_CHAR in 1.3.7 SqlLexer.g4:
// letters, digits, _ : @ # $ { } plus CJK), a path's '.', and every non-ASCII
// byte so multi-byte names stay in one word.
fn is_iotdb_word_byte(b: u8) -> bool {
    is_function_name_byte(b) || b >= 0x80 || matches!(b, b'.' | b':' | b'@' | b'#' | b'$' | b'{' | b'}')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IotdbTimestampPrecision {
    Ms,
    Us,
    Ns,
}

fn is_iotdb_table_dialect(url_params: Option<&str>) -> bool {
    url_param_value(url_params, &["sql_dialect", "sqlDialect"])
        .map(|value| value.trim().eq_ignore_ascii_case("table"))
        .unwrap_or(false)
}

fn explicit_iotdb_timestamp_precision(url_params: Option<&str>) -> Option<IotdbTimestampPrecision> {
    let raw = url_param_value(url_params, &["timestamp_precision", "timestampPrecision", "time_precision"])?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "ms" => Some(IotdbTimestampPrecision::Ms),
        "us" => Some(IotdbTimestampPrecision::Us),
        "ns" => Some(IotdbTimestampPrecision::Ns),
        _ => None,
    }
}

fn url_param_value<'a>(url_params: Option<&'a str>, keys: &[&str]) -> Option<&'a str> {
    let params = url_params?.trim().trim_start_matches('?');
    if params.is_empty() {
        return None;
    }
    for pair in params.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        if keys.iter().any(|candidate| key.trim().eq_ignore_ascii_case(candidate)) {
            return Some(value);
        }
    }
    None
}

fn parse_epoch_integer_cell(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(num) => num.as_i64(),
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return None;
            }
            let digits = trimmed.strip_prefix('-').unwrap_or(trimmed);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                trimmed.parse::<i64>().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn format_iotdb_epoch(epoch: i64, explicit_precision: Option<IotdbTimestampPrecision>) -> Option<String> {
    let precision = explicit_precision.unwrap_or_else(|| {
        let abs = epoch.unsigned_abs();
        if abs >= 100_000_000_000_000_000 {
            IotdbTimestampPrecision::Ns
        } else if abs >= 100_000_000_000_000 {
            IotdbTimestampPrecision::Us
        } else {
            IotdbTimestampPrecision::Ms
        }
    });
    let dt = match precision {
        IotdbTimestampPrecision::Ms => chrono::DateTime::from_timestamp_millis(epoch)?,
        IotdbTimestampPrecision::Us => chrono::DateTime::from_timestamp_micros(epoch)?,
        IotdbTimestampPrecision::Ns => chrono::DateTime::from_timestamp_nanos(epoch),
    };
    Some(dt.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
}

#[cfg(test)]
mod tests {
    use super::{
        build_create_aligned_timeseries_sql, build_create_timeseries_sql, build_insert_record_sql,
        build_iotdb_preview_sql_from_plan, build_preview_select_plan, build_set_ttl_sql, csv_insert_sql,
        iotdb_show_sql, is_iotdb_binary_column_error, required_where_clause, rewrite_select_list_as_cast,
        IotdbAlignedMeasurementRequest, IotdbCreateAlignedTimeseriesRequest, IotdbCreateTimeseriesRequest,
        IotdbInsertRecordRequest, IotdbMeasurementValue, IotdbPreviewRequest, IotdbSetTtlRequest, PreviewSelectPlan,
    };

    #[test]
    fn builds_show_timeseries_with_prefix_and_limit() {
        assert_eq!(
            iotdb_show_sql("SHOW TIMESERIES", Some("root.test"), 50, None).unwrap(),
            "SHOW TIMESERIES root.test.** LIMIT 50"
        );
    }

    #[test]
    fn builds_show_devices_with_descendant_wildcard() {
        assert_eq!(
            iotdb_show_sql("SHOW DEVICES", Some("root.vehicle_urc_test"), 20, None).unwrap(),
            "SHOW DEVICES root.vehicle_urc_test.** LIMIT 20"
        );
    }

    #[test]
    fn keeps_explicit_iotdb_wildcard_pattern() {
        assert_eq!(
            iotdb_show_sql("SHOW TIMESERIES", Some("root.test.*"), 50, None).unwrap(),
            "SHOW TIMESERIES root.test.* LIMIT 50"
        );
    }

    #[test]
    fn builds_show_sql_with_offset_for_incremental_loading() {
        assert_eq!(
            iotdb_show_sql("SHOW DEVICES", Some("root.test"), 100, Some(200)).unwrap(),
            "SHOW DEVICES root.test.** LIMIT 100 OFFSET 200"
        );
    }

    #[test]
    fn builds_create_timeseries_sql_without_fallback_fields() {
        let sql = build_create_timeseries_sql(&IotdbCreateTimeseriesRequest {
            path: "root.test.d1.temperature".to_string(),
            data_type: "double".to_string(),
            encoding: "gorilla".to_string(),
            compression: "snappy".to_string(),
            alias: Some("temp".to_string()),
            tags: vec![("site".to_string(), "A1".to_string())],
            attributes: vec![("unit".to_string(), "C".to_string())],
        })
        .unwrap();
        assert_eq!(
            sql,
            "CREATE TIMESERIES root.test.d1.temperature WITH DATATYPE=DOUBLE, ENCODING=GORILLA, COMPRESSOR=SNAPPY ALIAS 'temp' TAGS(site='A1') ATTRIBUTES(unit='C')"
        );
    }

    #[test]
    fn builds_insert_record_sql() {
        let sql = build_insert_record_sql(&IotdbInsertRecordRequest {
            device: "root.test.d1".to_string(),
            timestamp: "1700000000000".to_string(),
            measurements: vec![
                IotdbMeasurementValue { measurement: "temperature".to_string(), value: "21.5".to_string() },
                IotdbMeasurementValue { measurement: "status".to_string(), value: "ok".to_string() },
            ],
        })
        .unwrap();
        assert_eq!(sql, "INSERT INTO root.test.d1(timestamp,temperature,status) VALUES(1700000000000,21.5,'ok')");
    }

    #[test]
    fn builds_aligned_timeseries_sql() {
        let sql = build_create_aligned_timeseries_sql(&IotdbCreateAlignedTimeseriesRequest {
            device: "root.test.d1".to_string(),
            measurements: vec![
                IotdbAlignedMeasurementRequest {
                    measurement: "temperature".to_string(),
                    data_type: "double".to_string(),
                    encoding: "gorilla".to_string(),
                    compression: "snappy".to_string(),
                },
                IotdbAlignedMeasurementRequest {
                    measurement: "status".to_string(),
                    data_type: "text".to_string(),
                    encoding: "plain".to_string(),
                    compression: "snappy".to_string(),
                },
            ],
        })
        .unwrap();
        assert_eq!(
            sql,
            "CREATE ALIGNED TIMESERIES root.test.d1(temperature DOUBLE ENCODING=GORILLA COMPRESSOR=SNAPPY, status TEXT ENCODING=PLAIN COMPRESSOR=SNAPPY)"
        );
    }

    #[test]
    fn builds_set_ttl_sql() {
        assert_eq!(
            build_set_ttl_sql(&IotdbSetTtlRequest { path: "root.test".to_string(), ttl_ms: 86_400_000 }).unwrap(),
            "SET TTL TO root.test 86400000"
        );
    }

    #[test]
    fn builds_csv_batch_insert_sql() {
        assert_eq!(
            csv_insert_sql(
                "root.test.d1",
                &["temperature".to_string(), "status".to_string()],
                &["(1700000000000,21.5,'ok')".to_string(), "(1700000001000,22.5,'ok')".to_string()]
            ),
            "INSERT INTO root.test.d1(timestamp,temperature,status) VALUES (1700000000000,21.5,'ok'),(1700000001000,22.5,'ok')"
        );
    }

    #[test]
    fn delete_data_accepts_non_time_condition() {
        assert_eq!(required_where_clause("status = 'bad'").unwrap(), "status = 'bad'");
        assert_eq!(required_where_clause("time >= 1700000000000").unwrap(), "time >= 1700000000000");
        assert!(required_where_clause("status = 'bad'; DELETE TIMESERIES root.test.d1").is_err());
    }

    #[test]
    fn preview_select_list_uses_explicit_measurements_for_device_path() {
        let plan = build_preview_select_plan(
            "root.vehicle_urc_test.`8986062250008499753`",
            [
                "root.vehicle_urc_test.`8986062250008499753`.mode",
                "root.vehicle_urc_test.`8986062250008499753`.vehicleno",
                "root.vehicle_urc_test.`8986062250008499753`.datatime",
            ],
            256,
        );
        assert_eq!(plan.from_path, "root.vehicle_urc_test.`8986062250008499753`");
        assert_eq!(plan.select_list, "mode, vehicleno, datatime");
    }

    #[test]
    fn preview_select_list_keeps_relative_device_prefix_for_database_path() {
        let plan = build_preview_select_plan(
            "root.vehicle_urc_test",
            ["root.vehicle_urc_test.`8986062250008499753`.mode", "root.vehicle_urc_test.`BJBN-12345670132`.mode"],
            256,
        );
        assert_eq!(plan.from_path, "root.vehicle_urc_test");
        assert_eq!(plan.select_list, "`8986062250008499753`.mode, `BJBN-12345670132`.mode");
    }

    #[test]
    fn preview_select_list_caps_columns_without_falling_back_to_wildcard() {
        let paths = (0..258).map(|index| format!("root.test.d1.s{index}")).collect::<Vec<_>>();
        let plan = build_preview_select_plan("root.test.d1", paths.iter().map(String::as_str), 64);
        assert_eq!(plan.from_path, "root.test.d1");
        assert!(plan.select_list.starts_with("s0, s1, s2"));
        assert!(!plan.select_list.contains("s64"));
        assert_ne!(plan.select_list, "*");
    }

    #[test]
    fn preview_select_plan_turns_exact_timeseries_path_into_device_query() {
        let plan = build_preview_select_plan("root.test.d1.temperature", ["root.test.d1.temperature"], 64);
        assert_eq!(plan.from_path, "root.test.d1");
        assert_eq!(plan.select_list, "temperature");
    }

    #[test]
    fn preview_sql_includes_offset_only_when_requested() {
        let plan = PreviewSelectPlan { from_path: "root.test.d1".to_string(), select_list: "temperature".to_string() };

        assert_eq!(
            build_iotdb_preview_sql_from_plan(&plan, Some("time >= 1"), 100, 0),
            "SELECT temperature FROM root.test.d1 WHERE time >= 1 LIMIT 100"
        );
        assert_eq!(
            build_iotdb_preview_sql_from_plan(&plan, None, 100, 200),
            "SELECT temperature FROM root.test.d1 LIMIT 100 OFFSET 200"
        );
    }

    #[test]
    fn preview_select_list_matches_timeseries_without_matching_backticks() {
        let plan = build_preview_select_plan(
            "root.vehicle_location.default.`bjbn-xwp-001`",
            ["root.vehicle_location.default.bjbn-xwp-001.lat", "root.vehicle_location.default.bjbn-xwp-001.vehicleno"],
            256,
        );
        assert_eq!(plan.from_path, "root.vehicle_location.default.`bjbn-xwp-001`");
        assert_eq!(plan.select_list, "lat, vehicleno");
    }

    #[test]
    fn rewrites_preview_select_list_to_text_casts() {
        let sql = "SELECT lat, vehicleno FROM root.vehicle_location.default.`bjbn-xwp-001` LIMIT 101";
        assert_eq!(
            rewrite_select_list_as_cast(sql, "TEXT").unwrap(),
            "SELECT CAST(lat AS TEXT) AS lat, CAST(vehicleno AS TEXT) AS vehicleno FROM root.vehicle_location.default.`bjbn-xwp-001` LIMIT 101"
        );
        assert!(rewrite_select_list_as_cast("SELECT * FROM root.d1 LIMIT 10", "TEXT").is_none());
    }

    #[test]
    fn detects_iotdb_binary_column_agent_error() {
        assert!(is_iotdb_binary_column_error(
            "Agent RPC error (-1): org.apache.tsfile.read.common.block.column.BinaryColumn"
        ));
        assert!(!is_iotdb_binary_column_error("connection refused"));
    }

    #[test]
    fn preview_request_accepts_loaded_timeseries_paths() {
        let request: IotdbPreviewRequest = serde_json::from_value(serde_json::json!({
            "path": "root.test.d1",
            "timeseriesPaths": ["root.test.d1.temperature"]
        }))
        .unwrap();

        assert_eq!(request.timeseries_paths.unwrap(), vec!["root.test.d1.temperature"]);
    }

    #[test]
    fn recognizes_aliased_iotdb_time_aggregates_and_word_boundaries() {
        use super::time_aggregation_aliases;

        let cases = [
            ("SELECT max_time(s1) AS latest FROM root.db.d1", vec!["latest"]),
            ("SELECT max_time(*) AS w FROM root.db.d1", vec!["w"]),
            ("SELECT max_time(root.from.s1) AS m FROM root.from", vec!["m"]),
            ("SELECT max_time(s1) AS `from` FROM root.db.d1", vec!["from"]),
            ("SELECT max_time(root.db.d$from.s1) AS x$as FROM root.db.d$from", vec!["x$as"]),
            (
                "SELECT min_by(time, s1) AS a:from, max_time(s1) AS b@as, max_time(s1) AS c#into FROM root.db.d1",
                vec!["a:from", "b@as", "c#into"],
            ),
            ("SELECT max_time(s1) AS {from} FROM root.db.d1", vec!["{from}"]),
            ("SELECT max_by(time, s1) AS 最大值时刻 FROM root.db.d1 ALIGN BY DEVICE", vec!["最大值时刻"]),
            ("SELECT max_time(s1) AS m INTO root.copy.d1(t) FROM root.db.d1", vec!["m"]),
        ];
        for (sql, expected) in cases {
            let got = time_aggregation_aliases(sql);
            let want: std::collections::HashSet<String> = expected.into_iter().map(String::from).collect();
            assert_eq!(got, want, "for SQL: {sql}");
        }

        for non_time_sql in [
            "SELECT max_by(s1, time) AS x FROM root.db.d1",
            "SELECT max_by(event_time, s1) AS x FROM root.db.d1",
            "SELECT max_timer(s1) AS x FROM root.db.d1",
            "SELECT max_time(s1) + 1 AS x FROM root.db.d1",
            "SELECT abs(max_time(s1)) AS x FROM root.db.d1",
            "SELECT LAST max_time(s1) AS x FROM root.db.d1",
            "SHOW TIMESERIES root.db.**",
        ] {
            assert!(time_aggregation_aliases(non_time_sql).is_empty(), "expected no aliases for {non_time_sql}");
        }
    }

    #[test]
    fn normalizes_aliased_and_unaliased_iotdb_time_aggregate_results() {
        use super::normalize_iotdb_time_aggregate_result;
        use crate::db::QueryResult;

        let mut result = QueryResult {
            columns: vec![
                "latest".to_string(),
                "at_max".to_string(),
                "value_at".to_string(),
                "max_time(root.db.d1.s1)".to_string(),
            ],
            rows: vec![vec![
                serde_json::json!(1_700_000_000_000_i64),
                serde_json::json!("1700000000000"),
                serde_json::json!(42_i64),
                serde_json::json!(1_700_000_000_000_i64),
            ]],
            affected_rows: 0,
            execution_time_ms: 1,
            truncated: false,
            session_id: None,
            has_more: false,
        };
        let sql = "SELECT max_time(s1) AS latest, max_by(time, s1) AS at_max, max_by(s1, time) AS value_at, max_time(s1) FROM root.db.d1";
        normalize_iotdb_time_aggregate_result(&mut result, sql, None);
        assert_eq!(result.rows[0][0], serde_json::json!("2023-11-14T22:13:20Z"));
        assert_eq!(result.rows[0][1], serde_json::json!("2023-11-14T22:13:20Z"));
        assert_eq!(result.rows[0][2], serde_json::json!(42));
        assert_eq!(result.rows[0][3], serde_json::json!("2023-11-14T22:13:20Z"));

        // Table dialect leaves INT64 values untouched.
        let mut table_result = QueryResult {
            columns: vec!["latest".to_string()],
            rows: vec![vec![serde_json::json!(1_700_000_000_000_i64)]],
            affected_rows: 0,
            execution_time_ms: 1,
            truncated: false,
            session_id: None,
            has_more: false,
        };
        normalize_iotdb_time_aggregate_result(&mut table_result, sql, Some("sql_dialect=table"));
        assert_eq!(table_result.rows[0][0], serde_json::json!(1_700_000_000_000_i64));
    }
}
