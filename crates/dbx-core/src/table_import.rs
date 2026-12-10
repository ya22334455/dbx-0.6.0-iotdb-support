use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::time::Instant;

use calamine::{open_workbook_auto, Data, Reader};
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde::Serialize;

use crate::connection::AppState;
use crate::models::connection::DatabaseType;
use crate::transfer::{execute_on_pool, generate_insert_typed, get_columns_for_transfer, qualified_table};

pub const DEFAULT_PREVIEW_LIMIT: usize = 0;
pub const DEFAULT_BATCH_SIZE: usize = 500;

#[derive(Debug, Clone)]
pub struct ParsedImportFile {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub total_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSqlBatch {
    pub sql: String,
    pub row_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableImportColumnMapping {
    pub source_column: String,
    pub target_column: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TableImportMode {
    Append,
    Truncate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableImportRequest {
    pub import_id: String,
    pub connection_id: String,
    pub database: String,
    pub schema: String,
    pub table: String,
    pub file_path: String,
    pub mappings: Vec<TableImportColumnMapping>,
    pub mode: TableImportMode,
    pub batch_size: usize,
    #[serde(default)]
    pub total_rows: Option<usize>,
    #[serde(default)]
    pub encoding: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableImportPreview {
    pub file_name: String,
    pub file_path: String,
    pub file_type: String,
    pub size_bytes: u64,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub total_rows: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableImportSummary {
    pub import_id: String,
    pub rows_imported: usize,
    pub total_rows: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableImportProgress {
    pub import_id: String,
    pub status: TableImportStatus,
    pub rows_imported: usize,
    pub total_rows: usize,
    #[serde(default)]
    pub elapsed_ms: u128,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_read: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes_total: Option<u64>,
    pub error: Option<String>,
}

impl TableImportProgress {
    fn new(
        import_id: impl Into<String>,
        started_at: Instant,
        status: TableImportStatus,
        rows_imported: usize,
        total_rows: usize,
    ) -> Self {
        Self {
            import_id: import_id.into(),
            status,
            rows_imported,
            total_rows,
            elapsed_ms: started_at.elapsed().as_millis(),
            bytes_read: None,
            bytes_total: None,
            error: None,
        }
    }

    fn with_error(mut self, error: impl Into<String>) -> Self {
        self.error = Some(error.into());
        self
    }

    fn with_bytes(mut self, bytes_read: u64, bytes_total: u64) -> Self {
        self.bytes_read = Some(bytes_read);
        self.bytes_total = Some(bytes_total);
        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TableImportStatus {
    Running,
    Done,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFileKind {
    Csv,
    Tsv,
    Json,
    Xlsx,
}

impl ImportFileKind {
    pub fn label(self) -> &'static str {
        match self {
            ImportFileKind::Csv => "csv",
            ImportFileKind::Tsv => "tsv",
            ImportFileKind::Json => "json",
            ImportFileKind::Xlsx => "xlsx",
        }
    }
}

pub fn import_file_kind(path: &str) -> Result<ImportFileKind, String> {
    let lower = path.to_lowercase();
    if lower.ends_with(".csv") {
        Ok(ImportFileKind::Csv)
    } else if lower.ends_with(".tsv") {
        Ok(ImportFileKind::Tsv)
    } else if lower.ends_with(".json") {
        Ok(ImportFileKind::Json)
    } else if lower.ends_with(".xlsx") || lower.ends_with(".xlsm") || lower.ends_with(".xls") {
        Ok(ImportFileKind::Xlsx)
    } else {
        Err("Unsupported import file type".to_string())
    }
}

pub fn normalize_header(value: &str, index: usize) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        format!("column_{}", index + 1)
    } else {
        trimmed.to_string()
    }
}

pub fn csv_value(value: &str) -> serde_json::Value {
    if value.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::Value::String(value.to_string())
    }
}

pub fn import_text_encoding(name: Option<&str>) -> &'static encoding_rs::Encoding {
    match name.map(|value| value.trim().to_ascii_lowercase()).as_deref() {
        Some("gbk") | Some("gb2312") | Some("cp936") => encoding_rs::GBK,
        Some("gb18030") => encoding_rs::GB18030,
        _ => encoding_rs::UTF_8,
    }
}

pub fn decode_import_bytes(bytes: &[u8], encoding: Option<&str>) -> Vec<u8> {
    let enc = import_text_encoding(encoding);
    if enc == encoding_rs::UTF_8 {
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            return bytes[3..].to_vec();
        }
        return bytes.to_vec();
    }
    let (text, _, _) = enc.decode(bytes);
    text.as_bytes().to_vec()
}

struct TranscodingReader<R: Read> {
    inner: BufReader<R>,
    decoder: encoding_rs::Decoder,
    leftover: Vec<u8>,
    dest: Vec<u8>,
    dest_pos: usize,
    dest_len: usize,
    finished: bool,
}

impl<R: Read> TranscodingReader<R> {
    fn new(inner: R, encoding: &'static encoding_rs::Encoding) -> Self {
        Self {
            inner: BufReader::new(inner),
            decoder: encoding.new_decoder(),
            leftover: Vec::new(),
            dest: vec![0; 64 * 1024],
            dest_pos: 0,
            dest_len: 0,
            finished: false,
        }
    }

    fn refill_dest(&mut self) -> io::Result<()> {
        if self.dest_pos < self.dest_len || self.finished {
            return Ok(());
        }
        if self.leftover.is_empty() {
            let mut src = [0u8; 16 * 1024];
            let n = self.inner.read(&mut src)?;
            if n == 0 {
                let (_, _, written, _) = self.decoder.decode_to_utf8(&[], &mut self.dest, true);
                self.dest_pos = 0;
                self.dest_len = written;
                self.finished = true;
                return Ok(());
            }
            self.leftover.extend_from_slice(&src[..n]);
        }
        let (result, read, written, _) = self.decoder.decode_to_utf8(&self.leftover, &mut self.dest, false);
        self.leftover.drain(..read);
        self.dest_pos = 0;
        self.dest_len = written;
        if matches!(result, encoding_rs::CoderResult::OutputFull) && written == 0 {
            self.dest.resize(self.dest.len() * 2, 0);
        }
        Ok(())
    }
}

impl<R: Read> Read for TranscodingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.refill_dest()?;
        if self.dest_pos >= self.dest_len {
            if self.finished {
                return Ok(0);
            }
            self.refill_dest()?;
            if self.dest_pos >= self.dest_len {
                return Ok(0);
            }
        }
        let n = (self.dest_len - self.dest_pos).min(buf.len());
        buf[..n].copy_from_slice(&self.dest[self.dest_pos..self.dest_pos + n]);
        self.dest_pos += n;
        Ok(n)
    }
}

pub fn parse_delimited_bytes(bytes: &[u8], delimiter: u8, preview_limit: usize) -> Result<ParsedImportFile, String> {
    parse_delimited_bytes_with_encoding(bytes, delimiter, preview_limit, None)
}

pub fn parse_delimited_bytes_with_encoding(
    bytes: &[u8],
    delimiter: u8,
    preview_limit: usize,
    encoding: Option<&str>,
) -> Result<ParsedImportFile, String> {
    let decoded = decode_import_bytes(bytes, encoding);
    let mut reader = csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).from_reader(decoded.as_slice());
    parse_delimited_reader(&mut reader, preview_limit)
}

fn parse_delimited_file(
    path: &str,
    delimiter: u8,
    preview_limit: usize,
    encoding: Option<&str>,
) -> Result<ParsedImportFile, String> {
    let mut reader = open_delimited_reader(path, delimiter, encoding)?;
    parse_delimited_reader(&mut reader, preview_limit)
}

fn open_delimited_reader(
    path: &str,
    delimiter: u8,
    encoding: Option<&str>,
) -> Result<csv::Reader<Box<dyn Read + Send>>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let enc = import_text_encoding(encoding);
    let reader: Box<dyn Read + Send> =
        if enc == encoding_rs::UTF_8 { Box::new(file) } else { Box::new(TranscodingReader::new(file, enc)) };
    Ok(csv::ReaderBuilder::new().delimiter(delimiter).flexible(true).from_reader(reader))
}

fn parse_delimited_reader<R: std::io::Read>(
    reader: &mut csv::Reader<R>,
    preview_limit: usize,
) -> Result<ParsedImportFile, String> {
    let columns = reader
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .enumerate()
        .map(|(index, header)| normalize_header(header, index))
        .collect::<Vec<_>>();
    if columns.is_empty() {
        return Err("Import file has no columns".to_string());
    }

    if preview_limit == 0 {
        return Ok(ParsedImportFile { columns, rows: Vec::new(), total_rows: 0 });
    }

    let mut rows = Vec::new();
    let mut total_rows = 0;
    for record in reader.records() {
        let record = record.map_err(|e| e.to_string())?;
        total_rows += 1;
        if rows.len() >= preview_limit {
            continue;
        }
        let mut row = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            row.push(record.get(index).map(csv_value).unwrap_or(serde_json::Value::Null));
        }
        rows.push(row);
    }

    Ok(ParsedImportFile { columns, rows, total_rows })
}

pub fn parse_csv_bytes(bytes: &[u8], preview_limit: usize) -> Result<ParsedImportFile, String> {
    parse_delimited_bytes(bytes, b',', preview_limit)
}

pub fn parse_json_bytes(bytes: &[u8], preview_limit: usize) -> Result<ParsedImportFile, String> {
    parse_json_reader(std::io::Cursor::new(bytes.to_vec()), preview_limit)
}

fn json_object_row(obj: &serde_json::Map<String, serde_json::Value>, columns: &[String]) -> Vec<serde_json::Value> {
    columns.iter().map(|column| obj.get(column).cloned().unwrap_or(serde_json::Value::Null)).collect()
}

fn json_array_row(arr: &[serde_json::Value], width: usize) -> Vec<serde_json::Value> {
    (0..width).map(|index| arr.get(index).cloned().unwrap_or(serde_json::Value::Null)).collect()
}

struct JsonPreviewVisitor {
    preview_limit: usize,
}

impl<'de> Visitor<'de> for JsonPreviewVisitor {
    type Value = ParsedImportFile;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("JSON array or object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ParsedImportFile, A::Error> {
        let mut columns = Vec::new();
        let mut row = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, serde_json::Value>()? {
            columns.push(key);
            row.push(value);
        }
        if columns.is_empty() {
            return Err(de::Error::custom("Import file has no columns"));
        }
        let rows = if self.preview_limit == 0 { Vec::new() } else { vec![row] };
        Ok(ParsedImportFile { columns, rows, total_rows: if self.preview_limit == 0 { 0 } else { 1 } })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<ParsedImportFile, A::Error> {
        let mut columns = Vec::new();
        let mut rows = Vec::new();
        let mut total_rows = 0usize;
        let mut objects = true;
        let mut arrays = true;
        while let Some(value) = seq.next_element::<serde_json::Value>()? {
            total_rows += 1;
            if let Some(obj) = value.as_object() {
                arrays = false;
                for key in obj.keys() {
                    if !columns.contains(key) {
                        columns.push(key.clone());
                    }
                }
                if self.preview_limit == 0 {
                    break;
                }
                if rows.len() < self.preview_limit {
                    rows.push(json_object_row(obj, &columns));
                } else if self.preview_limit != usize::MAX {
                    break;
                }
            } else if let Some(arr) = value.as_array() {
                objects = false;
                if columns.is_empty() {
                    columns = (0..arr.len()).map(|index| format!("column_{}", index + 1)).collect();
                } else if arr.len() > columns.len() {
                    for index in columns.len()..arr.len() {
                        columns.push(format!("column_{}", index + 1));
                    }
                }
                if self.preview_limit == 0 {
                    break;
                }
                if rows.len() < self.preview_limit {
                    rows.push(json_array_row(arr, columns.len()));
                } else if self.preview_limit != usize::MAX {
                    break;
                }
            } else {
                return Err(de::Error::custom("JSON rows must all be objects or all be arrays"));
            }
        }
        if total_rows == 0 {
            return Err(de::Error::custom("Import file has no rows"));
        }
        if !objects && !arrays {
            return Err(de::Error::custom("JSON rows must all be objects or all be arrays"));
        }
        if columns.is_empty() {
            return Err(de::Error::custom("Import file has no columns"));
        }
        if objects && !rows.is_empty() {
            rows = rows
                .into_iter()
                .map(|mut row| {
                    row.resize(columns.len(), serde_json::Value::Null);
                    row
                })
                .collect();
        }
        Ok(ParsedImportFile { columns, rows, total_rows: if self.preview_limit == 0 { 0 } else { total_rows } })
    }
}

fn parse_json_reader<R: Read>(reader: R, preview_limit: usize) -> Result<ParsedImportFile, String> {
    let mut deserializer = serde_json::Deserializer::from_reader(reader);
    deserializer.deserialize_any(JsonPreviewVisitor { preview_limit }).map_err(|e| e.to_string())
}

pub fn xlsx_cell_value(cell: &Data) -> serde_json::Value {
    match cell {
        Data::Empty => serde_json::Value::Null,
        Data::String(s) => csv_value(s),
        Data::Float(n) => {
            serde_json::Number::from_f64(*n).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null)
        }
        Data::Int(n) => serde_json::Value::Number((*n).into()),
        Data::Bool(v) => serde_json::Value::Bool(*v),
        Data::DateTime(v) => serde_json::Value::String(v.to_string()),
        Data::DateTimeIso(v) => serde_json::Value::String(v.clone()),
        Data::DurationIso(v) => serde_json::Value::String(v.clone()),
        Data::Error(v) => serde_json::Value::String(v.to_string()),
    }
}

pub fn xlsx_cell_label(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Float(n) => n.to_string(),
        Data::Int(n) => n.to_string(),
        Data::Bool(v) => v.to_string(),
        Data::DateTime(v) => v.to_string(),
        Data::DateTimeIso(v) => v.clone(),
        Data::DurationIso(v) => v.clone(),
        Data::Error(v) => v.to_string(),
    }
}

pub fn parse_xlsx_file(path: &str, preview_limit: usize) -> Result<ParsedImportFile, String> {
    let mut workbook = open_workbook_auto(path).map_err(|e| e.to_string())?;
    let sheet_name = workbook.sheet_names().first().cloned().ok_or_else(|| "Workbook has no sheets".to_string())?;
    let range = workbook.worksheet_range(&sheet_name).map_err(|e| e.to_string())?;
    let mut rows_iter = range.rows();
    let header = rows_iter.next().ok_or_else(|| "Import file has no rows".to_string())?;
    let columns = header
        .iter()
        .enumerate()
        .map(|(index, cell)| normalize_header(&xlsx_cell_label(cell), index))
        .collect::<Vec<_>>();
    if columns.is_empty() {
        return Err("Import file has no columns".to_string());
    }

    if preview_limit == 0 {
        return Ok(ParsedImportFile { columns, rows: Vec::new(), total_rows: 0 });
    }

    let mut rows = Vec::new();
    let mut total_rows = 0;
    for source_row in rows_iter {
        total_rows += 1;
        if rows.len() >= preview_limit {
            continue;
        }
        let mut row = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            row.push(source_row.get(index).map(xlsx_cell_value).unwrap_or(serde_json::Value::Null));
        }
        rows.push(row);
    }

    Ok(ParsedImportFile { columns, rows, total_rows })
}

pub async fn parse_import_file(
    path: &str,
    preview_limit: usize,
    encoding: Option<&str>,
) -> Result<ParsedImportFile, String> {
    match import_file_kind(path)? {
        ImportFileKind::Csv => parse_delimited_file(path, b',', preview_limit, encoding),
        ImportFileKind::Tsv => parse_delimited_file(path, b'\t', preview_limit, encoding),
        ImportFileKind::Json => {
            let path = path.to_string();
            let encoding = encoding.map(str::to_string);
            tokio::task::spawn_blocking(move || {
                let file = File::open(&path).map_err(|e| e.to_string())?;
                let enc = import_text_encoding(encoding.as_deref());
                if enc == encoding_rs::UTF_8 {
                    parse_json_reader(file, preview_limit)
                } else {
                    parse_json_reader(TranscodingReader::new(file, enc), preview_limit)
                }
            })
            .await
            .map_err(|e| e.to_string())?
        }
        ImportFileKind::Xlsx => {
            let path = path.to_string();
            tokio::task::spawn_blocking(move || parse_xlsx_file(&path, preview_limit))
                .await
                .map_err(|e| e.to_string())?
        }
    }
}

fn build_import_insert_batch(
    rows: Vec<Vec<serde_json::Value>>,
    mapped: &[(usize, String)],
    target_column_types: &[(String, String)],
    table: &str,
    schema: &str,
    db_type: &DatabaseType,
) -> Result<ImportSqlBatch, String> {
    let columns = mapped.iter().map(|(_, target)| target.clone()).collect::<Vec<_>>();
    let column_types = columns
        .iter()
        .map(|column| {
            target_column_types
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(column))
                .map(|(_, data_type)| data_type.clone())
        })
        .collect::<Vec<_>>();
    let row_count = rows.len();
    let rows = rows
        .into_iter()
        .map(|row| {
            mapped
                .iter()
                .map(|(source_index, _)| row.get(*source_index).cloned().unwrap_or(serde_json::Value::Null))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let sql = generate_insert_typed(&columns, &column_types, &rows, table, schema, db_type);
    Ok(ImportSqlBatch { sql, row_count })
}

pub fn mapping_indexes(
    data: &ParsedImportFile,
    mappings: &[TableImportColumnMapping],
) -> Result<Vec<(usize, String)>, String> {
    if mappings.is_empty() {
        return Err("No columns mapped for import".to_string());
    }
    let mut mapped = Vec::new();
    let mut target_seen = HashSet::new();
    for mapping in mappings {
        let source_index = data
            .columns
            .iter()
            .position(|column| column == &mapping.source_column)
            .ok_or_else(|| format!("Source column not found: {}", mapping.source_column))?;
        if mapping.target_column.trim().is_empty() {
            return Err("Target column cannot be empty".to_string());
        }
        if !target_seen.insert(mapping.target_column.clone()) {
            return Err(format!("Target column mapped more than once: {}", mapping.target_column));
        }
        mapped.push((source_index, mapping.target_column.clone()));
    }
    Ok(mapped)
}

pub fn build_import_insert_batches(
    data: &ParsedImportFile,
    mappings: &[TableImportColumnMapping],
    target_column_types: &[(String, String)],
    table: &str,
    schema: &str,
    db_type: &DatabaseType,
    batch_size: usize,
) -> Result<Vec<ImportSqlBatch>, String> {
    let mapped = mapping_indexes(data, mappings)?;
    let columns = mapped.iter().map(|(_, target)| target.clone()).collect::<Vec<_>>();
    let column_types = columns
        .iter()
        .map(|column| {
            target_column_types
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(column))
                .map(|(_, data_type)| data_type.clone())
        })
        .collect::<Vec<_>>();
    let batch_size = batch_size.max(1);
    let mut batches = Vec::new();

    for chunk in data.rows.chunks(batch_size) {
        let rows = chunk
            .iter()
            .map(|row| {
                mapped
                    .iter()
                    .map(|(source_index, _)| row.get(*source_index).cloned().unwrap_or(serde_json::Value::Null))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let sql = generate_insert_typed(&columns, &column_types, &rows, table, schema, db_type);
        if !sql.trim().is_empty() {
            batches.push(ImportSqlBatch { sql, row_count: chunk.len() });
        }
    }

    Ok(batches)
}

pub fn truncate_sql(table: &str, schema: &str, db_type: &DatabaseType) -> String {
    let full_table = qualified_table(table, schema, db_type);
    match db_type {
        DatabaseType::Sqlite => format!("DELETE FROM {full_table}"),
        _ => format!("TRUNCATE TABLE {full_table}"),
    }
}

pub async fn preview_table_import_file_core(
    file_path: &str,
    encoding: Option<&str>,
) -> Result<TableImportPreview, String> {
    let kind = import_file_kind(file_path)?;
    let parsed = parse_import_file(file_path, DEFAULT_PREVIEW_LIMIT, encoding).await?;
    let metadata = tokio::fs::metadata(file_path).await.map_err(|e| e.to_string())?;
    let file_name = Path::new(file_path).file_name().and_then(|name| name.to_str()).unwrap_or(file_path).to_string();

    Ok(TableImportPreview {
        file_name,
        file_path: file_path.to_string(),
        file_type: kind.label().to_string(),
        size_bytes: metadata.len(),
        columns: parsed.columns,
        rows: parsed.rows,
        total_rows: parsed.total_rows,
    })
}

/// Core import logic. Returns (rows_imported, total_rows).
/// `progress_callback` is invoked for progress updates.
pub async fn import_table_file_core<F>(
    state: &AppState,
    request: &TableImportRequest,
    db_type: &DatabaseType,
    pool_key: &str,
    is_cancelled: impl Fn(&str) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + '_>>,
    mut progress_callback: F,
) -> Result<TableImportSummary, String>
where
    F: FnMut(TableImportProgress),
{
    let batch_size = if request.batch_size == 0 { DEFAULT_BATCH_SIZE } else { request.batch_size };

    if matches!(import_file_kind(&request.file_path)?, ImportFileKind::Csv | ImportFileKind::Tsv) {
        return import_delimited_table_file_core(
            state,
            request,
            db_type,
            pool_key,
            is_cancelled,
            progress_callback,
            batch_size,
        )
        .await;
    }

    if matches!(import_file_kind(&request.file_path)?, ImportFileKind::Json) {
        return import_json_table_file_core(
            state,
            request,
            db_type,
            pool_key,
            is_cancelled,
            progress_callback,
            batch_size,
        )
        .await;
    }

    let started_at = Instant::now();
    let mut emit = |status, rows_imported, total_rows, error: Option<String>| {
        let mut progress =
            TableImportProgress::new(request.import_id.clone(), started_at, status, rows_imported, total_rows);
        progress.error = error;
        progress_callback(progress);
    };

    let parsed = match parse_import_file(&request.file_path, usize::MAX, request.encoding.as_deref()).await {
        Ok(parsed) => parsed,
        Err(error) => {
            emit(TableImportStatus::Error, 0, 0, Some(error.clone()));
            return Err(error);
        }
    };

    let total_rows = parsed.total_rows;
    emit(TableImportStatus::Running, 0, total_rows, None);

    let target_column_types = get_columns_for_transfer(
        state,
        pool_key,
        &request.connection_id,
        &request.database,
        &request.schema,
        &request.table,
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|column| (column.name, column.data_type))
    .collect::<Vec<_>>();

    let batches = match build_import_insert_batches(
        &parsed,
        &request.mappings,
        &target_column_types,
        &request.table,
        &request.schema,
        db_type,
        batch_size,
    ) {
        Ok(batches) => batches,
        Err(error) => {
            emit(TableImportStatus::Error, 0, total_rows, Some(error.clone()));
            return Err(error);
        }
    };

    if matches!(request.mode, TableImportMode::Truncate) {
        let sql = truncate_sql(&request.table, &request.schema, db_type);
        if let Err(error) = execute_on_pool(state, pool_key, &sql).await {
            emit(TableImportStatus::Error, 0, total_rows, Some(error.clone()));
            return Err(error);
        }
    }

    let mut rows_imported = 0;
    for batch in batches {
        if is_cancelled(&request.import_id).await {
            emit(TableImportStatus::Cancelled, rows_imported, total_rows, None);
            return Err("Import cancelled".to_string());
        }

        if let Err(error) = execute_on_pool(state, pool_key, &batch.sql).await {
            emit(TableImportStatus::Error, rows_imported, total_rows, Some(error.clone()));
            return Err(error);
        }
        rows_imported = (rows_imported + batch.row_count).min(total_rows);
        emit(TableImportStatus::Running, rows_imported, total_rows, None);
    }

    emit(TableImportStatus::Done, rows_imported, total_rows, None);

    Ok(TableImportSummary { import_id: request.import_id.clone(), rows_imported, total_rows })
}

async fn import_delimited_table_file_core<F>(
    state: &AppState,
    request: &TableImportRequest,
    db_type: &DatabaseType,
    pool_key: &str,
    is_cancelled: impl Fn(&str) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + '_>>,
    mut progress_callback: F,
    batch_size: usize,
) -> Result<TableImportSummary, String>
where
    F: FnMut(TableImportProgress),
{
    let started_at = Instant::now();
    let bytes_total = tokio::fs::metadata(&request.file_path).await.map(|meta| meta.len()).unwrap_or(0);
    let mut emit = |status, rows_imported, total_rows, error: Option<String>, bytes_read: Option<u64>| {
        let mut progress =
            TableImportProgress::new(request.import_id.clone(), started_at, status, rows_imported, total_rows);
        progress.error = error;
        if let Some(bytes_read) = bytes_read {
            progress.bytes_read = Some(bytes_read);
            progress.bytes_total = Some(bytes_total);
        }
        progress_callback(progress);
    };

    let delimiter = match import_file_kind(&request.file_path)? {
        ImportFileKind::Csv => b',',
        ImportFileKind::Tsv => b'\t',
        ImportFileKind::Json | ImportFileKind::Xlsx => unreachable!("delimited import only handles csv/tsv"),
    };

    let mut reader = match open_delimited_reader(&request.file_path, delimiter, request.encoding.as_deref()) {
        Ok(reader) => reader,
        Err(error) => {
            emit(TableImportStatus::Error, 0, 0, Some(error.clone()), None);
            return Err(error);
        }
    };
    let columns = reader
        .headers()
        .map_err(|e| e.to_string())?
        .iter()
        .enumerate()
        .map(|(index, header)| normalize_header(header, index))
        .collect::<Vec<_>>();
    if columns.is_empty() {
        let error = "Import file has no columns".to_string();
        emit(TableImportStatus::Error, 0, 0, Some(error.clone()), None);
        return Err(error);
    }

    let total_rows = request.total_rows.unwrap_or(0);
    emit(TableImportStatus::Running, 0, total_rows, None, Some(reader.position().byte()));

    let target_column_types = get_columns_for_transfer(
        state,
        pool_key,
        &request.connection_id,
        &request.database,
        &request.schema,
        &request.table,
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|column| (column.name, column.data_type))
    .collect::<Vec<_>>();

    let header_only = ParsedImportFile { columns: columns.clone(), rows: Vec::new(), total_rows };
    let mapped = match mapping_indexes(&header_only, &request.mappings) {
        Ok(mapped) => mapped,
        Err(error) => {
            emit(TableImportStatus::Error, 0, total_rows, Some(error.clone()), Some(reader.position().byte()));
            return Err(error);
        }
    };

    if matches!(request.mode, TableImportMode::Truncate) {
        let sql = truncate_sql(&request.table, &request.schema, db_type);
        if let Err(error) = execute_on_pool(state, pool_key, &sql).await {
            emit(TableImportStatus::Error, 0, total_rows, Some(error.clone()), Some(reader.position().byte()));
            return Err(error);
        }
    }

    let mut rows_imported = 0;
    let column_count = columns.len();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<(Vec<Vec<serde_json::Value>>, u64), String>>(2);
    tokio::task::spawn_blocking(move || {
        let mut buffer = Vec::with_capacity(batch_size.max(1));
        let mut record = csv::StringRecord::new();
        loop {
            match reader.read_record(&mut record) {
                Ok(true) => {
                    let row = (0..column_count)
                        .map(|index| record.get(index).map(csv_value).unwrap_or(serde_json::Value::Null))
                        .collect::<Vec<_>>();
                    buffer.push(row);
                    if buffer.len() >= batch_size {
                        let rows = std::mem::take(&mut buffer);
                        let pos = reader.position().byte();
                        if tx.blocking_send(Ok((rows, pos))).is_err() {
                            return;
                        }
                    }
                }
                Ok(false) => {
                    if !buffer.is_empty() {
                        let pos = reader.position().byte();
                        let _ = tx.blocking_send(Ok((std::mem::take(&mut buffer), pos)));
                    }
                    return;
                }
                Err(error) => {
                    let _ = tx.blocking_send(Err(error.to_string()));
                    return;
                }
            }
        }
    });

    while let Some(message) = rx.recv().await {
        if is_cancelled(&request.import_id).await {
            emit(TableImportStatus::Cancelled, rows_imported, total_rows.max(rows_imported), None, Some(bytes_total));
            return Err("Import cancelled".to_string());
        }
        let (rows, bytes_read) = match message {
            Ok(value) => value,
            Err(error) => {
                emit(TableImportStatus::Error, rows_imported, total_rows.max(rows_imported), Some(error.clone()), None);
                return Err(error);
            }
        };
        let batch = match build_import_insert_batch(
            rows,
            &mapped,
            &target_column_types,
            &request.table,
            &request.schema,
            db_type,
        ) {
            Ok(batch) => batch,
            Err(error) => {
                emit(
                    TableImportStatus::Error,
                    rows_imported,
                    total_rows.max(rows_imported),
                    Some(error.clone()),
                    Some(bytes_read),
                );
                return Err(error);
            }
        };
        if !batch.sql.trim().is_empty() {
            if let Err(error) = execute_on_pool(state, pool_key, &batch.sql).await {
                emit(
                    TableImportStatus::Error,
                    rows_imported,
                    total_rows.max(rows_imported),
                    Some(error.clone()),
                    Some(bytes_read),
                );
                return Err(error);
            }
        }
        rows_imported += batch.row_count;
        emit(TableImportStatus::Running, rows_imported, total_rows.max(rows_imported), None, Some(bytes_read));
    }

    let final_total_rows = total_rows.max(rows_imported);
    emit(TableImportStatus::Done, rows_imported, final_total_rows, None, Some(bytes_total));

    Ok(TableImportSummary { import_id: request.import_id.clone(), rows_imported, total_rows: final_total_rows })
}

fn json_value_mapped_row(
    value: &serde_json::Value,
    mappings: &[TableImportColumnMapping],
) -> Result<Vec<serde_json::Value>, String> {
    if let Some(obj) = value.as_object() {
        return Ok(mappings
            .iter()
            .map(|mapping| obj.get(&mapping.source_column).cloned().unwrap_or(serde_json::Value::Null))
            .collect());
    }
    if let Some(arr) = value.as_array() {
        return Ok(mappings
            .iter()
            .enumerate()
            .map(|(index, mapping)| {
                let parsed = mapping
                    .source_column
                    .strip_prefix("column_")
                    .and_then(|value| value.parse::<usize>().ok())
                    .and_then(|value| value.checked_sub(1))
                    .unwrap_or(index);
                arr.get(parsed).cloned().unwrap_or(serde_json::Value::Null)
            })
            .collect());
    }
    Err("JSON rows must all be objects or all be arrays".to_string())
}

struct JsonImportVisitor {
    tx: tokio::sync::mpsc::Sender<Result<Vec<Vec<serde_json::Value>>, String>>,
    mappings: Vec<TableImportColumnMapping>,
    batch_size: usize,
    batch: Vec<Vec<serde_json::Value>>,
}

impl JsonImportVisitor {
    fn push_row(&mut self, row: Vec<serde_json::Value>) -> Result<(), String> {
        self.batch.push(row);
        if self.batch.len() >= self.batch_size {
            self.flush()
        } else {
            Ok(())
        }
    }

    fn flush(&mut self) -> Result<(), String> {
        if self.batch.is_empty() {
            return Ok(());
        }
        self.tx.blocking_send(Ok(std::mem::take(&mut self.batch))).map_err(|_| "Import cancelled".to_string())
    }
}

impl<'de> Visitor<'de> for JsonImportVisitor {
    type Value = ();

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("JSON array or object")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        let mut obj = serde_json::Map::new();
        while let Some((key, value)) = map.next_entry::<String, serde_json::Value>()? {
            obj.insert(key, value);
        }
        let row = json_value_mapped_row(&serde_json::Value::Object(obj), &self.mappings).map_err(de::Error::custom)?;
        self.push_row(row).map_err(de::Error::custom)?;
        self.flush().map_err(de::Error::custom)
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
        while let Some(value) = seq.next_element::<serde_json::Value>()? {
            let row = json_value_mapped_row(&value, &self.mappings).map_err(de::Error::custom)?;
            self.push_row(row).map_err(de::Error::custom)?;
        }
        self.flush().map_err(de::Error::custom)
    }
}

async fn import_json_table_file_core<F>(
    state: &AppState,
    request: &TableImportRequest,
    db_type: &DatabaseType,
    pool_key: &str,
    is_cancelled: impl Fn(&str) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + '_>>,
    mut progress_callback: F,
    batch_size: usize,
) -> Result<TableImportSummary, String>
where
    F: FnMut(TableImportProgress),
{
    let started_at = Instant::now();
    let bytes_total = tokio::fs::metadata(&request.file_path).await.map(|meta| meta.len()).unwrap_or(0);
    let mut emit = |status, rows_imported, total_rows, error: Option<String>| {
        let mut progress =
            TableImportProgress::new(request.import_id.clone(), started_at, status, rows_imported, total_rows)
                .with_bytes(0, bytes_total);
        progress.error = error;
        progress_callback(progress);
    };

    let target_column_types = get_columns_for_transfer(
        state,
        pool_key,
        &request.connection_id,
        &request.database,
        &request.schema,
        &request.table,
    )
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|column| (column.name, column.data_type))
    .collect::<Vec<_>>();

    if matches!(request.mode, TableImportMode::Truncate) {
        let sql = truncate_sql(&request.table, &request.schema, db_type);
        if let Err(error) = execute_on_pool(state, pool_key, &sql).await {
            emit(TableImportStatus::Error, 0, 0, Some(error.clone()));
            return Err(error);
        }
    }

    let mapped = request
        .mappings
        .iter()
        .enumerate()
        .map(|(index, mapping)| (index, mapping.target_column.clone()))
        .collect::<Vec<_>>();
    if mapped.is_empty() {
        let error = "No columns mapped for import".to_string();
        emit(TableImportStatus::Error, 0, 0, Some(error.clone()));
        return Err(error);
    }

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<Vec<Vec<serde_json::Value>>, String>>(2);
    let path = request.file_path.clone();
    let encoding = request.encoding.clone();
    let mappings = request.mappings.clone();
    tokio::task::spawn_blocking(move || {
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) => {
                let _ = tx.blocking_send(Err(error.to_string()));
                return;
            }
        };
        let enc = import_text_encoding(encoding.as_deref());
        let result = if enc == encoding_rs::UTF_8 {
            let mut deserializer = serde_json::Deserializer::from_reader(file);
            deserializer.deserialize_any(JsonImportVisitor {
                tx: tx.clone(),
                mappings,
                batch_size: batch_size.max(1),
                batch: Vec::new(),
            })
        } else {
            let mut deserializer = serde_json::Deserializer::from_reader(TranscodingReader::new(file, enc));
            deserializer.deserialize_any(JsonImportVisitor {
                tx: tx.clone(),
                mappings,
                batch_size: batch_size.max(1),
                batch: Vec::new(),
            })
        };
        if let Err(error) = result {
            let _ = tx.blocking_send(Err(error.to_string()));
        }
    });

    let mut rows_imported = 0;
    emit(TableImportStatus::Running, 0, request.total_rows.unwrap_or(0), None);
    while let Some(message) = rx.recv().await {
        if is_cancelled(&request.import_id).await {
            emit(TableImportStatus::Cancelled, rows_imported, rows_imported, None);
            return Err("Import cancelled".to_string());
        }
        let rows = match message {
            Ok(rows) => rows,
            Err(error) => {
                emit(TableImportStatus::Error, rows_imported, rows_imported, Some(error.clone()));
                return Err(error);
            }
        };
        let batch = match build_import_insert_batch(
            rows,
            &mapped,
            &target_column_types,
            &request.table,
            &request.schema,
            db_type,
        ) {
            Ok(batch) => batch,
            Err(error) => {
                emit(TableImportStatus::Error, rows_imported, rows_imported, Some(error.clone()));
                return Err(error);
            }
        };
        if !batch.sql.trim().is_empty() {
            if let Err(error) = execute_on_pool(state, pool_key, &batch.sql).await {
                emit(TableImportStatus::Error, rows_imported, rows_imported, Some(error.clone()));
                return Err(error);
            }
        }
        rows_imported += batch.row_count;
        emit(
            TableImportStatus::Running,
            rows_imported,
            request.total_rows.unwrap_or(rows_imported).max(rows_imported),
            None,
        );
    }

    emit(TableImportStatus::Done, rows_imported, rows_imported, None);
    Ok(TableImportSummary { import_id: request.import_id.clone(), rows_imported, total_rows: rows_imported })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    #[test]
    fn parses_csv_headers_and_preview_rows() {
        let parsed = parse_csv_bytes(b"id,name,active\n1,Ada,true\n2,,false\n", 10).unwrap();

        assert_eq!(parsed.columns, vec!["id", "name", "active"]);
        assert_eq!(parsed.total_rows, 2);
        assert_eq!(
            parsed.rows[0],
            vec![
                serde_json::Value::String("1".to_string()),
                serde_json::Value::String("Ada".to_string()),
                serde_json::Value::String("true".to_string()),
            ]
        );
        assert_eq!(
            parsed.rows[1],
            vec![
                serde_json::Value::String("2".to_string()),
                serde_json::Value::Null,
                serde_json::Value::String("false".to_string()),
            ]
        );
    }

    #[test]
    fn parses_tsv_with_tab_delimiter() {
        let parsed = parse_delimited_bytes(b"id\tname\n1\tAda\n", b'\t', 10).unwrap();

        assert_eq!(parsed.columns, vec!["id", "name"]);
        assert_eq!(parsed.total_rows, 1);
        assert_eq!(
            parsed.rows[0],
            vec![serde_json::Value::String("1".to_string()), serde_json::Value::String("Ada".to_string()),]
        );
    }

    #[test]
    fn parses_json_array_objects_with_union_columns() {
        let parsed = parse_json_bytes(br#"[{"id":1,"name":"Ada"},{"id":2,"active":true}]"#, 10).unwrap();

        assert_eq!(parsed.columns, vec!["id", "name", "active"]);
        assert_eq!(parsed.total_rows, 2);
        assert_eq!(parsed.rows[0], vec![serde_json::json!(1), serde_json::json!("Ada"), serde_json::Value::Null,]);
        assert_eq!(parsed.rows[1], vec![serde_json::json!(2), serde_json::Value::Null, serde_json::json!(true),]);
    }

    #[test]
    fn builds_import_insert_batches_from_mapped_columns() {
        let mappings = vec![
            TableImportColumnMapping { source_column: "id".to_string(), target_column: "user_id".to_string() },
            TableImportColumnMapping { source_column: "name".to_string(), target_column: "display_name".to_string() },
        ];
        let data = ParsedImportFile {
            columns: vec!["id".to_string(), "name".to_string(), "ignored".to_string()],
            rows: vec![
                vec![serde_json::json!(1), serde_json::json!("Ada"), serde_json::json!("x")],
                vec![serde_json::json!(2), serde_json::json!("O'Hara"), serde_json::json!("y")],
                vec![serde_json::json!(3), serde_json::Value::Null, serde_json::json!("z")],
            ],
            total_rows: 3,
        };

        let batches =
            build_import_insert_batches(&data, &mappings, &[], "users", "public", &DatabaseType::Postgres, 2).unwrap();

        assert_eq!(batches, vec![
            ImportSqlBatch {
                sql: "INSERT INTO \"public\".\"users\" (\"user_id\", \"display_name\") VALUES\n(1, 'Ada'),\n(2, 'O''Hara')".to_string(),
                row_count: 2,
            },
            ImportSqlBatch {
                sql: "INSERT INTO \"public\".\"users\" (\"user_id\", \"display_name\") VALUES\n(3, NULL)".to_string(),
                row_count: 1,
            },
        ]);
    }

    #[test]
    fn import_insert_batches_use_target_column_types_for_mysql_temporal_values() {
        let mappings = vec![
            TableImportColumnMapping {
                source_column: "start".to_string(),
                target_column: "insurance_start_time".to_string(),
            },
            TableImportColumnMapping { source_column: "raw".to_string(), target_column: "raw_text".to_string() },
        ];
        let data = ParsedImportFile {
            columns: vec!["start".to_string(), "raw".to_string()],
            rows: vec![vec![
                serde_json::json!("2026-05-12T00:00:00+00:00"),
                serde_json::json!("2026-05-12T00:00:00+00:00"),
            ]],
            total_rows: 1,
        };

        let batches = build_import_insert_batches(
            &data,
            &mappings,
            &[
                ("insurance_start_time".to_string(), "datetime".to_string()),
                ("raw_text".to_string(), "varchar(64)".to_string()),
            ],
            "policies",
            "",
            &DatabaseType::Mysql,
            500,
        )
        .unwrap();

        assert_eq!(batches, vec![ImportSqlBatch {
            sql: "INSERT INTO `policies` (`insurance_start_time`, `raw_text`) VALUES\n('2026-05-12 00:00:00', '2026-05-12T00:00:00+00:00')".to_string(),
            row_count: 1,
        }]);
    }

    #[test]
    fn preview_limit_zero_reads_headers_only() {
        let parsed = parse_csv_bytes(b"id,name\n1,Ada\n2,Bob\n", 0).unwrap();
        assert_eq!(parsed.columns, vec!["id", "name"]);
        assert!(parsed.rows.is_empty());
        assert_eq!(parsed.total_rows, 0);
    }

    #[test]
    fn parses_gbk_csv_headers() {
        let (encoded, _, _) = encoding_rs::GBK.encode("id,姓名\n1,张三\n");
        let parsed = parse_delimited_bytes_with_encoding(&encoded, b',', 10, Some("gbk")).unwrap();
        assert_eq!(parsed.columns, vec!["id", "姓名"]);
        assert_eq!(parsed.total_rows, 1);
        assert_eq!(parsed.rows[0][1], serde_json::Value::String("张三".to_string()));
    }
}
