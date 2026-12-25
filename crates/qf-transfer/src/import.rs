//! Streaming SQL (`.sql`/`.sql.gz`) and CSV/JSON/NDJSON import engine with
//! preview, column mapping, session-scoped safety, and `*.errors.csv` logging (`P8-T02`, `P8-T10`, `P8-T11`).

use crate::export::TransferProgressEvent;
use flate2::read::GzDecoder;
use mysql_async::prelude::Queryable;
use mysql_async::Conn;
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_db::SessionManager;
use qf_sql::ddl::{quote_ident, quote_qualified, quote_string};
use qf_sql::{SqlMode, StreamingSplitter};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Supported import file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportFormat {
    Sql,
    Csv,
    Json,
    Ndjson,
}

/// Row conflict strategy for CSV/JSON imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ImportInsertMode {
    Insert,
    InsertIgnore,
    Replace,
    Upsert,
}

/// Mapping from a source CSV/JSON field (or constant) to a target table column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnMapping {
    pub source_column: Option<String>,
    pub target_column: String,
    pub constant_value: Option<String>,
}

/// Preview of the first 100 rows returned to the Import Wizard (`P8-T11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportPreview {
    pub format: ImportFormat,
    pub detected_delimiter: String,
    pub headers: Vec<String>,
    pub sample_rows: Vec<Vec<String>>,
    pub total_file_bytes: u64,
}

/// Full import job request (`P8-T10`, `P8-T11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportJobRequest {
    pub session_id: String,
    pub file_path: String,
    pub format: ImportFormat,
    pub target_schema: String,
    pub target_table: Option<String>,
    pub stop_on_error: bool,
    pub disable_fk_checks: bool,
    pub disable_unique_checks: bool,
    pub single_transaction: bool,
    pub batch_rows: usize,
    pub csv_delimiter: String,
    pub csv_has_header: bool,
    pub empty_as_null: bool,
    pub trim_values: bool,
    pub insert_mode: ImportInsertMode,
    pub mappings: Vec<ColumnMapping>,
}

/// Summary report returned after an import job completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportReport {
    pub statements_executed: u64,
    pub rows_imported: u64,
    pub rows_failed: u64,
    pub duration_ms: u64,
    pub errors: Vec<String>,
    pub error_csv_path: Option<String>,
    pub cancelled: bool,
}

fn open_maybe_gz_reader(path: &Path) -> Result<Box<dyn Read + Send>, AppError> {
    let file = File::open(path).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;
    let is_gz = path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    if is_gz {
        Ok(Box::new(GzDecoder::new(file)))
    } else {
        Ok(Box::new(file))
    }
}

/// Detects format/delimiter and previews up to 100 rows from an import file (`P8-T11`).
///
/// # Errors
/// Returns [`AppError`] on file I/O or parse failure.
pub fn preview_import_file(
    path: &str,
    delimiter_hint: Option<&str>,
) -> Result<ImportPreview, AppError> {
    let p = Path::new(path);
    let total_file_bytes = fs::metadata(p).map_or(0, |m| m.len());
    let lower = path.to_ascii_lowercase();

    let format = if lower.ends_with(".sql") || lower.ends_with(".sql.gz") {
        ImportFormat::Sql
    } else if lower.ends_with(".ndjson") || lower.ends_with(".jsonl") {
        ImportFormat::Ndjson
    } else if lower.ends_with(".json") || lower.ends_with(".json.gz") {
        ImportFormat::Json
    } else {
        ImportFormat::Csv
    };

    let mut reader = BufReader::new(open_maybe_gz_reader(p)?);

    match format {
        ImportFormat::Sql => {
            let mut lines = Vec::new();
            let mut line = String::new();
            while lines.len() < 40 && reader.read_line(&mut line).unwrap_or(0) > 0 {
                lines.push(vec![line.trim_end_matches(['\r', '\n']).to_string()]);
                line.clear();
            }
            Ok(ImportPreview {
                format,
                detected_delimiter: ";".to_string(),
                headers: vec!["SQL Preview".to_string()],
                sample_rows: lines,
                total_file_bytes,
            })
        }
        ImportFormat::Csv => {
            let mut first_line = String::new();
            let _ = reader.read_line(&mut first_line);
            let detected =
                delimiter_hint.map_or_else(|| detect_csv_delimiter(&first_line), str::to_string);
            let delim_byte = if detected == "\\t" {
                b'\t'
            } else {
                detected.as_bytes().first().copied().unwrap_or(b',')
            };

            // Re-open to parse cleanly with csv crate
            let mut csv_rdr = csv::ReaderBuilder::new()
                .delimiter(delim_byte)
                .has_headers(true)
                .from_reader(open_maybe_gz_reader(p)?);

            let headers = csv_rdr
                .headers()
                .map(|h| h.iter().map(str::to_string).collect::<Vec<_>>())
                .unwrap_or_default();
            let mut sample_rows = Vec::new();
            for rec in csv_rdr.records().take(100).flatten() {
                sample_rows.push(rec.iter().map(str::to_string).collect());
            }

            Ok(ImportPreview {
                format,
                detected_delimiter: detected,
                headers,
                sample_rows,
                total_file_bytes,
            })
        }
        ImportFormat::Json | ImportFormat::Ndjson => {
            let mut text = String::new();
            let _ = reader.take(512 * 1024).read_to_string(&mut text);
            let mut headers = Vec::new();
            let mut sample_rows = Vec::new();
            let items = parse_json_or_ndjson_objects(&text, format == ImportFormat::Ndjson)?;
            for obj in items.iter().take(100) {
                if headers.is_empty() {
                    headers = obj.keys().cloned().collect();
                }
                let row = headers
                    .iter()
                    .map(|k| json_val_to_cell(obj.get(k).unwrap_or(&serde_json::Value::Null)))
                    .collect();
                sample_rows.push(row);
            }
            Ok(ImportPreview {
                format,
                detected_delimiter: String::new(),
                headers,
                sample_rows,
                total_file_bytes,
            })
        }
    }
}

/// Runs a streaming import job on a dedicated job connection using strictly `SET SESSION`
/// safety toggles (`P8-T02`, `P8-T10`, `P8-T11`).
///
/// # Errors
/// Returns [`AppError`] on connection, SQL, or file I/O failure.
#[allow(clippy::too_many_lines)]
pub async fn run_import_job<F>(
    sessions: &SessionManager,
    req: ImportJobRequest,
    task_id: String,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<ImportReport, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let started = Instant::now();
    let mut conn = sessions
        .open_job_connection(&req.session_id, Some(&req.target_schema))
        .await?;

    // Save & set strictly SESSION-level guards (never SET GLOBAL or LOCK TABLES)
    let orig_fk: u8 = conn
        .query_first("SELECT @@SESSION.foreign_key_checks")
        .await
        .ok()
        .flatten()
        .unwrap_or(1);
    let orig_uq: u8 = conn
        .query_first("SELECT @@SESSION.unique_checks")
        .await
        .ok()
        .flatten()
        .unwrap_or(1);

    if req.disable_fk_checks {
        let _ = conn.query_drop("SET SESSION foreign_key_checks = 0").await;
    }
    if req.disable_unique_checks {
        let _ = conn.query_drop("SET SESSION unique_checks = 0").await;
    }

    let res = match req.format {
        ImportFormat::Sql => {
            import_sql_stream(
                &mut conn,
                &req,
                &task_id,
                started,
                &cancel,
                &mut on_progress,
            )
            .await
        }
        ImportFormat::Csv => {
            import_csv_stream(
                &mut conn,
                &req,
                &task_id,
                started,
                &cancel,
                &mut on_progress,
            )
            .await
        }
        ImportFormat::Json | ImportFormat::Ndjson => {
            import_json_stream(
                &mut conn,
                &req,
                &task_id,
                started,
                &cancel,
                &mut on_progress,
            )
            .await
        }
    };

    // Always restore original session variables
    let _ = conn
        .query_drop(format!("SET SESSION foreign_key_checks = {orig_fk}"))
        .await;
    let _ = conn
        .query_drop(format!("SET SESSION unique_checks = {orig_uq}"))
        .await;
    let _ = conn.disconnect().await;

    res
}

async fn import_sql_stream<F>(
    conn: &mut Conn,
    req: &ImportJobRequest,
    task_id: &str,
    started: Instant,
    cancel: &CancellationToken,
    on_progress: &mut F,
) -> Result<ImportReport, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let path = Path::new(&req.file_path);
    let total_bytes = fs::metadata(path).map_or(1, |m| m.len().max(1));
    let reader = BufReader::new(open_maybe_gz_reader(path)?);
    let mut splitter = StreamingSplitter::new(reader, SqlMode::default());

    if req.single_transaction {
        conn.query_drop("START TRANSACTION").await.map_err(|e| {
            AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(e.to_string())
        })?;
    }

    let mut statements_executed = 0u64;
    let mut rows_failed = 0u64;
    let mut errors = Vec::new();
    let mut cancelled = false;
    let mut last_report = Instant::now();

    for item in &mut splitter {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let stmt = item.map_err(|e| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
        })?;
        let trimmed = stmt.text.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Err(err) = conn.query_drop(trimmed).await {
            rows_failed += 1;
            let msg = format!("Stmt {}: {err}", statements_executed + 1);
            errors.push(msg);
            if req.stop_on_error {
                if req.single_transaction {
                    let _ = conn.query_drop("ROLLBACK").await;
                }
                return Ok(ImportReport {
                    statements_executed,
                    rows_imported: 0,
                    rows_failed,
                    duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                    errors,
                    error_csv_path: None,
                    cancelled: false,
                });
            }
        } else {
            statements_executed += 1;
        }

        if last_report.elapsed().as_millis() >= 100 {
            last_report = Instant::now();
            let bytes_done = u64::try_from(stmt.range.end).unwrap_or(0);
            let pct = u8::try_from(((bytes_done * 99) / total_bytes).min(99)).unwrap_or(99);
            on_progress(TransferProgressEvent {
                task_id: task_id.to_string(),
                kind: "import".to_string(),
                current_object: req.file_path.clone(),
                object_index: 1,
                total_objects: 1,
                rows_processed: statements_executed,
                total_rows_estimate: total_bytes,
                bytes_processed: bytes_done,
                percent: pct,
                rows_per_sec: 0,
            });
        }
    }

    if req.single_transaction {
        if cancelled {
            let _ = conn.query_drop("ROLLBACK").await;
        } else {
            let _ = conn.query_drop("COMMIT").await;
        }
    }

    Ok(ImportReport {
        statements_executed,
        rows_imported: statements_executed,
        rows_failed,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        errors,
        error_csv_path: None,
        cancelled,
    })
}

async fn import_csv_stream<F>(
    conn: &mut Conn,
    req: &ImportJobRequest,
    task_id: &str,
    started: Instant,
    cancel: &CancellationToken,
    on_progress: &mut F,
) -> Result<ImportReport, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let target_table = req.target_table.as_deref().ok_or_else(|| {
        AppError::validation(
            ErrorCode::ValidationRequired,
            "target_table",
            "Target table required",
        )
    })?;
    let p = Path::new(&req.file_path);
    let delim_byte = if req.csv_delimiter == "\\t" {
        b'\t'
    } else {
        req.csv_delimiter
            .as_bytes()
            .first()
            .copied()
            .unwrap_or(b',')
    };

    let mut csv_rdr = csv::ReaderBuilder::new()
        .delimiter(delim_byte)
        .has_headers(req.csv_has_header)
        .from_reader(open_maybe_gz_reader(p)?);

    let headers: Vec<String> = if req.csv_has_header {
        csv_rdr
            .headers()
            .map(|h| h.iter().map(str::to_string).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut rows_batch: Vec<Vec<String>> = Vec::with_capacity(req.batch_rows.max(1));
    let mut rows_imported = 0u64;
    let mut rows_failed = 0u64;
    let mut statements_executed = 0u64;
    let mut errors = Vec::new();
    let mut cancelled = false;
    let batch_cap = req.batch_rows.max(1);

    for rec in csv_rdr.records() {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let record = match rec {
            Ok(r) => r,
            Err(e) => {
                rows_failed += 1;
                errors.push(e.to_string());
                continue;
            }
        };
        let vals: Vec<String> = record.iter().map(str::to_string).collect();
        rows_batch.push(vals);

        if rows_batch.len() >= batch_cap {
            let ok_cnt = flush_tabular_batch(
                conn,
                req,
                target_table,
                &headers,
                &rows_batch,
                &mut errors,
                &mut rows_failed,
            )
            .await?;
            rows_imported += ok_cnt;
            statements_executed += 1;
            rows_batch.clear();
            on_progress(TransferProgressEvent {
                task_id: task_id.to_string(),
                kind: "import".to_string(),
                current_object: target_table.to_string(),
                object_index: 1,
                total_objects: 1,
                rows_processed: rows_imported,
                total_rows_estimate: rows_imported + batch_cap as u64,
                bytes_processed: 0,
                percent: 50,
                rows_per_sec: 0,
            });
        }
    }

    if !cancelled && !rows_batch.is_empty() {
        let ok_cnt = flush_tabular_batch(
            conn,
            req,
            target_table,
            &headers,
            &rows_batch,
            &mut errors,
            &mut rows_failed,
        )
        .await?;
        rows_imported += ok_cnt;
        statements_executed += 1;
    }

    let error_csv_path = if errors.is_empty() {
        None
    } else {
        let err_path = format!("{}.errors.csv", req.file_path);
        if let Ok(mut f) = File::create(&err_path) {
            for e in &errors {
                let _ = writeln!(f, "\"{}\"", e.replace('"', "\"\""));
            }
        }
        Some(err_path)
    };

    Ok(ImportReport {
        statements_executed,
        rows_imported,
        rows_failed,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        errors,
        error_csv_path,
        cancelled,
    })
}

async fn import_json_stream<F>(
    conn: &mut Conn,
    req: &ImportJobRequest,
    task_id: &str,
    started: Instant,
    cancel: &CancellationToken,
    on_progress: &mut F,
) -> Result<ImportReport, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let target_table = req.target_table.as_deref().ok_or_else(|| {
        AppError::validation(
            ErrorCode::ValidationRequired,
            "target_table",
            "Target table required",
        )
    })?;
    let mut reader = open_maybe_gz_reader(Path::new(&req.file_path))?;
    let mut text = String::new();
    reader.read_to_string(&mut text).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;

    let objects = parse_json_or_ndjson_objects(&text, req.format == ImportFormat::Ndjson)?;
    if objects.is_empty() {
        return Ok(ImportReport {
            statements_executed: 0,
            rows_imported: 0,
            rows_failed: 0,
            duration_ms: 0,
            errors: Vec::new(),
            error_csv_path: None,
            cancelled: false,
        });
    }

    let headers: Vec<String> = objects[0].keys().cloned().collect();
    let batch_cap = req.batch_rows.max(1);
    let mut rows_imported = 0u64;
    let mut rows_failed = 0u64;
    let mut statements_executed = 0u64;
    let mut errors = Vec::new();
    let mut cancelled = false;

    for chunk in objects.chunks(batch_cap) {
        if cancel.is_cancelled() {
            cancelled = true;
            break;
        }
        let batch_rows: Vec<Vec<String>> = chunk
            .iter()
            .map(|obj| {
                headers
                    .iter()
                    .map(|k| json_val_to_cell(obj.get(k).unwrap_or(&serde_json::Value::Null)))
                    .collect()
            })
            .collect();
        let ok_cnt = flush_tabular_batch(
            conn,
            req,
            target_table,
            &headers,
            &batch_rows,
            &mut errors,
            &mut rows_failed,
        )
        .await?;
        rows_imported += ok_cnt;
        statements_executed += 1;
        on_progress(TransferProgressEvent {
            task_id: task_id.to_string(),
            kind: "import".to_string(),
            current_object: target_table.to_string(),
            object_index: 1,
            total_objects: 1,
            rows_processed: rows_imported,
            total_rows_estimate: objects.len() as u64,
            bytes_processed: 0,
            percent: u8::try_from(((rows_imported * 99) / (objects.len() as u64).max(1)).min(99))
                .unwrap_or(99),
            rows_per_sec: 0,
        });
    }

    Ok(ImportReport {
        statements_executed,
        rows_imported,
        rows_failed,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        errors,
        error_csv_path: None,
        cancelled,
    })
}

async fn flush_tabular_batch(
    conn: &mut Conn,
    req: &ImportJobRequest,
    target_table: &str,
    headers: &[String],
    batch: &[Vec<String>],
    errors: &mut Vec<String>,
    rows_failed: &mut u64,
) -> Result<u64, AppError> {
    if batch.is_empty() {
        return Ok(0);
    }

    let mappings: Vec<ColumnMapping> = if req.mappings.is_empty() {
        headers
            .iter()
            .map(|h| ColumnMapping {
                source_column: Some(h.clone()),
                target_column: h.clone(),
                constant_value: None,
            })
            .collect()
    } else {
        req.mappings.clone()
    };

    if mappings.is_empty() {
        return Ok(0);
    }

    let col_list = mappings
        .iter()
        .map(|m| quote_ident(&m.target_column))
        .collect::<Vec<_>>()
        .join(", ");

    let mut tuples = Vec::with_capacity(batch.len());
    for row in batch {
        let mut vals = Vec::with_capacity(mappings.len());
        for m in &mappings {
            let raw = if let Some(c) = &m.constant_value {
                Some(c.clone())
            } else if let Some(src) = &m.source_column {
                let idx = headers.iter().position(|h| h == src);
                idx.and_then(|i| row.get(i).cloned())
            } else {
                None
            };
            match raw {
                None => vals.push("NULL".to_string()),
                Some(s) => {
                    let v = if req.trim_values {
                        s.trim().to_string()
                    } else {
                        s
                    };
                    if req.empty_as_null && v.is_empty() {
                        vals.push("NULL".to_string());
                    } else {
                        vals.push(quote_string(&v));
                    }
                }
            }
        }
        tuples.push(format!("({})", vals.join(",")));
    }

    let target = quote_qualified(&req.target_schema, target_table);
    let mut sql = match req.insert_mode {
        ImportInsertMode::Insert => format!("INSERT INTO {target} ({col_list}) VALUES "),
        ImportInsertMode::InsertIgnore => {
            format!("INSERT IGNORE INTO {target} ({col_list}) VALUES ")
        }
        ImportInsertMode::Replace => format!("REPLACE INTO {target} ({col_list}) VALUES "),
        ImportInsertMode::Upsert => format!("INSERT INTO {target} ({col_list}) VALUES "),
    };
    sql.push_str(&tuples.join(","));
    if req.insert_mode == ImportInsertMode::Upsert {
        let updates = mappings
            .iter()
            .map(|m| {
                let q = quote_ident(&m.target_column);
                format!("{q}=VALUES({q})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        sql.push_str(&format!(" ON DUPLICATE KEY UPDATE {updates}"));
    }

    if !req.single_transaction {
        let _ = conn.query_drop("START TRANSACTION").await;
    }
    match conn.query_drop(sql.as_str()).await {
        Ok(()) => {
            if !req.single_transaction {
                let _ = conn.query_drop("COMMIT").await;
            }
            Ok(batch.len() as u64)
        }
        Err(err) => {
            if !req.single_transaction {
                let _ = conn.query_drop("ROLLBACK").await;
            }
            *rows_failed += batch.len() as u64;
            errors.push(err.to_string());
            if req.stop_on_error {
                return Err(
                    AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql)
                        .with_detail(err.to_string()),
                );
            }
            Ok(0)
        }
    }
}

fn detect_csv_delimiter(first_line: &str) -> String {
    let candidates = [",", ";", "\t", "|"];
    let mut best = ",";
    let mut best_count = 0usize;
    for c in candidates {
        let cnt = first_line.matches(c).count();
        if cnt > best_count {
            best_count = cnt;
            best = c;
        }
    }
    if best == "\t" {
        "\\t".to_string()
    } else {
        best.to_string()
    }
}

fn parse_json_or_ndjson_objects(
    text: &str,
    ndjson: bool,
) -> Result<Vec<serde_json::Map<String, serde_json::Value>>, AppError> {
    if ndjson || !text.trim_start().starts_with('[') && !text.trim_start().starts_with('{') {
        let mut out = Vec::new();
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(t)
            {
                out.push(map);
            }
        }
        return Ok(out);
    }

    let val: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        AppError::new(ErrorCode::ValidationInvalidFormat, SourceKind::Validation)
            .with_detail(format!("Invalid JSON: {e}"))
    })?;
    match val {
        serde_json::Value::Array(arr) => Ok(arr
            .into_iter()
            .filter_map(|v| match v {
                serde_json::Value::Object(m) => Some(m),
                _ => None,
            })
            .collect()),
        serde_json::Value::Object(mut m) => {
            if let Some(serde_json::Value::Array(arr)) = m.remove("rows") {
                Ok(arr
                    .into_iter()
                    .filter_map(|v| match v {
                        serde_json::Value::Object(obj) => Some(obj),
                        _ => None,
                    })
                    .collect())
            } else {
                Ok(vec![m])
            }
        }
        _ => Ok(Vec::new()),
    }
}

fn json_val_to_cell(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
