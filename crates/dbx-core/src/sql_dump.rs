use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use regex::Regex;
use serde::Serialize;

const MAX_BUNDLE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlImportInspection {
    pub tables: Vec<String>,
    pub part_names: Vec<String>,
}

pub fn inspect_sql_import(path: &Path) -> Result<SqlImportInspection, String> {
    let bundle = read_sql_bundle(path)?;
    Ok(SqlImportInspection {
        tables: list_dump_tables(&bundle.sql),
        part_names: bundle.part_names,
    })
}

pub fn materialize_sql_import(path: &Path, selected_tables: &[String]) -> Result<String, String> {
    let bundle = read_sql_bundle(path)?;
    let selected: Vec<String> = selected_tables.iter().map(|name| name.trim().to_string()).filter(|name| !name.is_empty()).collect();
    if bundle.part_names.len() <= 1 && selected.is_empty() && path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("sql")) {
        return Ok(path.display().to_string());
    }
    let filtered = if selected.is_empty() { bundle.sql } else { filter_dump_sql(&bundle.sql, &selected) };
    let mut temp = std::env::temp_dir();
    temp.push(format!("dbx-sql-import-{}.sql", std::process::id()));
    fs::write(&temp, filtered).map_err(|err| format!("Failed to write filtered SQL: {err}"))?;
    Ok(temp.display().to_string())
}

pub fn list_dump_tables(sql: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for statement in split_sql_statements(sql) {
        for name in statement_table_names(&statement) {
            let key = name.to_lowercase();
            if seen.insert(key) {
                names.push(name);
            }
        }
    }
    names
}

pub fn filter_dump_sql(sql: &str, selected_tables: &[String]) -> String {
    let selected: HashSet<String> = selected_tables.iter().map(|name| name.trim().to_lowercase()).filter(|name| !name.is_empty()).collect();
    if selected.is_empty() {
        return sql.to_string();
    }
    split_sql_statements(sql)
        .into_iter()
        .filter(|statement| {
            let tables = statement_table_names(statement);
            tables.is_empty() || tables.iter().any(|name| table_selected(name, &selected))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

struct SqlBundle {
    sql: String,
    part_names: Vec<String>,
}

fn read_sql_bundle(path: &Path) -> Result<SqlBundle, String> {
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if extension.eq_ignore_ascii_case("zip") {
        return read_zip_bundle(path);
    }
    let bytes = read_limited(path)?;
    Ok(SqlBundle {
        sql: String::from_utf8_lossy(&bytes).into_owned(),
        part_names: vec![path.file_name().and_then(|name| name.to_str()).unwrap_or("import.sql").to_string()],
    })
}

fn read_zip_bundle(path: &Path) -> Result<SqlBundle, String> {
    let file = File::open(path).map_err(|err| format!("Failed to open ZIP: {err}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| format!("Invalid ZIP: {err}"))?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|err| format!("Failed to read ZIP entry: {err}"))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        if name.to_ascii_lowercase().ends_with(".sql") {
            names.push(name);
        }
    }
    names.sort();
    if names.is_empty() {
        return Err("ZIP does not contain SQL files".to_string());
    }
    let mut sql = String::new();
    let mut total = 0u64;
    for name in &names {
        let mut entry = archive.by_name(name).map_err(|err| format!("Failed to read {name}: {err}"))?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|err| format!("Failed to read {name}: {err}"))?;
        total += bytes.len() as u64;
        if total > MAX_BUNDLE_BYTES {
            return Err("SQL bundle is larger than 256MB".to_string());
        }
        if !sql.is_empty() && !sql.ends_with('\n') {
            sql.push('\n');
        }
        sql.push_str(&String::from_utf8_lossy(&bytes));
        sql.push('\n');
    }
    Ok(SqlBundle { sql, part_names: names })
}

fn read_limited(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|err| format!("Failed to read SQL file: {err}"))?;
    if metadata.len() > MAX_BUNDLE_BYTES {
        return Err("SQL file is larger than 256MB".to_string());
    }
    fs::read(path).map_err(|err| format!("Failed to read SQL file: {err}"))
}

fn table_selected(name: &str, selected: &HashSet<String>) -> bool {
    let normalized = name.trim_matches(|ch| matches!(ch, '`' | '"' | '[' | ']')).to_lowercase();
    if selected.contains(&normalized) {
        return true;
    }
    normalized.split('.').any(|part| {
        let part = part.trim_matches(|ch| matches!(ch, '`' | '"' | '[' | ']')).to_lowercase();
        selected.contains(&part)
    })
}

fn split_sql_statements(sql: &str) -> Vec<String> {
    let chars: Vec<char> = sql.chars().collect();
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut index = 0;
    let mut quote: Option<char> = None;
    let mut line_comment = false;
    let mut block_comment = false;
    while index < chars.len() {
        let current_char = chars[index];
        let next = chars.get(index + 1).copied();
        if line_comment {
            current.push(current_char);
            if current_char == '\n' {
                line_comment = false;
            }
            index += 1;
            continue;
        }
        if block_comment {
            current.push(current_char);
            if current_char == '*' && next == Some('/') {
                current.push('/');
                block_comment = false;
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        if let Some(active_quote) = quote {
            current.push(current_char);
            if current_char == active_quote {
                if next == Some(active_quote) {
                    current.push(active_quote);
                    index += 2;
                    continue;
                }
                quote = None;
            }
            index += 1;
            continue;
        }
        if current_char == '-' && next == Some('-') {
            line_comment = true;
            current.push(current_char);
            index += 1;
            continue;
        }
        if current_char == '/' && next == Some('*') {
            block_comment = true;
            current.push(current_char);
            index += 1;
            continue;
        }
        if matches!(current_char, '\'' | '"' | '`') {
            quote = Some(current_char);
            current.push(current_char);
            index += 1;
            continue;
        }
        if current_char == ';' {
            current.push(';');
            if !current.trim().is_empty() {
                statements.push(std::mem::take(&mut current));
            }
            index += 1;
            continue;
        }
        current.push(current_char);
        index += 1;
    }
    if !current.trim().is_empty() {
        statements.push(current);
    }
    statements
}

fn statement_table_names(statement: &str) -> Vec<String> {
    static TABLE_RE: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
        Regex::new(
            r#"(?is)(?:insert\s+into|create\s+table(?:\s+if\s+not\s+exists)?|drop\s+table(?:\s+if\s+exists)?|alter\s+table|delete\s+from|truncate\s+table|update)\s+((?:`[^`]+`|"[^"]+"|\[[^\]]+\]|[A-Za-z_][\w$]*)(?:\s*\.\s*(?:`[^`]+`|"[^"]+"|\[[^\]]+\]|[A-Za-z_][\w$]*))?)"#,
        )
        .expect("sql table regex")
    });
    let masked = mask_sql_literals(statement);
    TABLE_RE
        .captures_iter(&masked)
        .filter_map(|captures| captures.get(1).map(|item| item.as_str().trim().to_string()))
        .collect()
}

fn mask_sql_literals(sql: &str) -> String {
    let chars: Vec<char> = sql.chars().collect();
    let mut masked = String::with_capacity(sql.len());
    let mut index = 0;
    let mut quote: Option<char> = None;
    let mut line_comment = false;
    let mut block_comment = false;
    while index < chars.len() {
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        if line_comment {
            masked.push(if current == '\n' { '\n' } else { ' ' });
            if current == '\n' {
                line_comment = false;
            }
            index += 1;
            continue;
        }
        if block_comment {
            if current == '*' && next == Some('/') {
                masked.push_str("  ");
                block_comment = false;
                index += 2;
                continue;
            }
            masked.push(if current == '\n' { '\n' } else { ' ' });
            index += 1;
            continue;
        }
        if let Some(active) = quote {
            if current == active && next == Some(active) {
                masked.push_str("  ");
                index += 2;
                continue;
            }
            if current == active {
                quote = None;
                masked.push(current);
            } else {
                masked.push(if current == '\n' { '\n' } else { ' ' });
            }
            index += 1;
            continue;
        }
        if current == '-' && next == Some('-') {
            line_comment = true;
            masked.push(current);
            index += 1;
            continue;
        }
        if current == '/' && next == Some('*') {
            block_comment = true;
            masked.push(current);
            index += 1;
            continue;
        }
        if current == '\'' {
            quote = Some(current);
            masked.push(current);
            index += 1;
            continue;
        }
        masked.push(current);
        index += 1;
    }
    masked
}

pub struct ExportOutput {
    inner: ExportOutputInner,
}

enum ExportOutputInner {
    Plain(BufWriter<File>),
    Parts(SqlPartWriter),
}

impl ExportOutput {
    pub fn finish(&mut self) -> Result<(), String> {
        match &mut self.inner {
            ExportOutputInner::Plain(file) => file.flush().map_err(|err| format!("Failed to flush export file: {err}")),
            ExportOutputInner::Parts(writer) => writer.finish(),
        }
    }
}

impl Write for ExportOutput {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match &mut self.inner {
            ExportOutputInner::Plain(file) => file.write(buf),
            ExportOutputInner::Parts(writer) => writer.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match &mut self.inner {
            ExportOutputInner::Plain(file) => file.flush(),
            ExportOutputInner::Parts(writer) => writer.flush(),
        }
    }
}

pub fn open_export_output(file_path: &str, max_part_bytes: u64) -> Result<ExportOutput, String> {
    if max_part_bytes == 0 {
        let file = File::create(file_path).map_err(|err| format!("Failed to write file: {err}"))?;
        return Ok(ExportOutput {
            inner: ExportOutputInner::Plain(BufWriter::new(file)),
        });
    }
    Ok(ExportOutput {
        inner: ExportOutputInner::Parts(SqlPartWriter::create(PathBuf::from(file_path), max_part_bytes)?),
    })
}

struct SqlPartWriter {
    dest: PathBuf,
    max_bytes: u64,
    dir: PathBuf,
    part_index: u32,
    current: Option<BufWriter<File>>,
    current_len: u64,
    tail: Vec<u8>,
    rotate_next: bool,
    paths: Vec<PathBuf>,
    finished: bool,
}

impl SqlPartWriter {
    fn create(dest: PathBuf, max_bytes: u64) -> Result<Self, String> {
        let dir = dest.with_extension(format!("parts-{}", std::process::id()));
        fs::create_dir_all(&dir).map_err(|err| format!("Failed to create export parts: {err}"))?;
        let mut writer = Self {
            dest,
            max_bytes,
            dir,
            part_index: 0,
            current: None,
            current_len: 0,
            tail: Vec::new(),
            rotate_next: false,
            paths: Vec::new(),
            finished: false,
        };
        writer.open_part().map_err(|err| err.to_string())?;
        Ok(writer)
    }

    fn open_part(&mut self) -> io::Result<()> {
        if let Some(current) = self.current.as_mut() {
            current.flush()?;
        }
        self.part_index += 1;
        let path = self.dir.join(format!("{:03}.sql", self.part_index));
        let file = File::create(&path)?;
        self.paths.push(path);
        self.current = Some(BufWriter::new(file));
        self.current_len = 0;
        self.tail.clear();
        self.rotate_next = false;
        Ok(())
    }

    fn at_statement_end(&self) -> bool {
        let trimmed = trim_ascii_end(&self.tail);
        trimmed.last() == Some(&b';')
    }

    fn finish(&mut self) -> Result<(), String> {
        if let Some(current) = self.current.as_mut() {
            current.flush().map_err(|err| format!("Failed to flush export file: {err}"))?;
        }
        if let Some(parent) = self.dest.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("Failed to create export folder: {err}"))?;
        }
        let file = File::create(&self.dest).map_err(|err| format!("Failed to write ZIP: {err}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for path in &self.paths {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("part.sql");
            zip.start_file(name, options).map_err(|err| format!("Failed to write ZIP: {err}"))?;
            let bytes = fs::read(path).map_err(|err| format!("Failed to read export part: {err}"))?;
            zip.write_all(&bytes).map_err(|err| format!("Failed to write ZIP: {err}"))?;
        }
        zip.finish().map_err(|err| format!("Failed to write ZIP: {err}"))?;
        self.finished = true;
        let _ = fs::remove_dir_all(&self.dir);
        Ok(())
    }
}

impl Write for SqlPartWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.rotate_next && !buf.is_empty() {
            self.open_part()?;
        }
        let current = self.current.as_mut().ok_or_else(|| io::Error::other("export part is closed"))?;
        current.write_all(buf)?;
        self.current_len += buf.len() as u64;
        self.tail.extend_from_slice(buf);
        if self.tail.len() > 16 {
            self.tail.drain(0..self.tail.len() - 16);
        }
        if self.current_len >= self.max_bytes && self.at_statement_end() {
            self.rotate_next = true;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(current) = self.current.as_mut() {
            current.flush()?;
        }
        Ok(())
    }
}

impl Drop for SqlPartWriter {
    fn drop(&mut self) {
        if !self.finished {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

fn trim_ascii_end(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().rposition(|byte| !byte.is_ascii_whitespace()).map(|index| index + 1).unwrap_or(0);
    &bytes[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_tables_without_cutting_string_literals() {
        let sql = "INSERT INTO `users` (note) VALUES ('INSERT INTO secrets');\nCREATE TABLE orders (id int);";
        assert_eq!(list_dump_tables(sql), vec!["`users`", "orders"]);
    }

    #[test]
    fn filters_dump_to_selected_tables_and_keeps_session_statements() {
        let sql = "SET FOREIGN_KEY_CHECKS = 0;\nINSERT INTO users (id) VALUES (1);\nINSERT INTO orders (id) VALUES (2);";
        let filtered = filter_dump_sql(sql, &["orders".to_string()]);
        assert!(filtered.contains("SET FOREIGN_KEY_CHECKS"));
        assert!(filtered.contains("INSERT INTO orders"));
        assert!(!filtered.contains("INSERT INTO users"));
    }

    #[test]
    fn splits_export_on_statement_boundaries() {
        let dir = std::env::temp_dir().join(format!("dbx-split-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("out.zip");
        let mut output = open_export_output(dest.to_str().unwrap(), 20).unwrap();
        write!(output, "INSERT INTO users (id) VALUES (1);\n").unwrap();
        write!(output, "INSERT INTO orders (id) VALUES (2);\n").unwrap();
        output.finish().unwrap();
        let file = File::open(&dest).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert!(archive.len() >= 2);
        let mut first = String::new();
        archive.by_index(0).unwrap().read_to_string(&mut first).unwrap();
        assert!(first.contains("INSERT INTO users"));
        assert!(!first.contains("INSERT INTO orders"));
        let _ = fs::remove_dir_all(&dir);
    }
}
