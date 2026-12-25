//! Streaming SQL / CSV / JSON / NDJSON export engine with MVCC consistent snapshot,
//! atomic `.partial` writes, optional gzip compression, and `strip_definer` (`P8-T01`..`P8-T09`).

use base64::Engine as _;
use flate2::write::GzEncoder;
use flate2::Compression;
use mysql_async::consts::ColumnFlags;
use mysql_async::prelude::Queryable;
use mysql_async::{Column, Conn, Row, Value};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_db::meta::{
    query_columns, query_events, query_routines, query_show_create, query_tables, query_triggers,
    query_views, ObjectKind,
};
use qf_db::SessionManager;
use qf_sql::ddl::{quote_ident, quote_qualified, quote_string};
use qf_sql::{strip_definer, SqlMode};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Supported export output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExportFormat {
    Sql,
    Csv,
    Json,
    Ndjson,
}

/// What to include in SQL exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExportContentMode {
    StructureAndData,
    StructureOnly,
    DataOnly,
}

/// Export destination target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ExportTarget {
    SingleFile { path: String },
    Folder { dir: String, file_pattern: String },
}

/// CSV formatting options (`P8-T04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CsvOptions {
    pub delimiter: String,
    pub quote_char: String,
    pub include_header: bool,
    pub line_ending: String,
    pub null_token: String,
    pub utf8_bom: bool,
}

impl Default for CsvOptions {
    fn default() -> Self {
        Self {
            delimiter: ",".to_string(),
            quote_char: "\"".to_string(),
            include_header: true,
            line_ending: "\n".to_string(),
            null_token: String::new(),
            utf8_bom: false,
        }
    }
}

/// JSON formatting options (`P8-T05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct JsonOptions {
    pub pretty: bool,
    pub ndjson: bool,
    pub wrap_metadata: bool,
}

impl Default for JsonOptions {
    fn default() -> Self {
        Self {
            pretty: true,
            ndjson: false,
            wrap_metadata: false,
        }
    }
}

/// SQL dump options (`P8-T03`, `P8-T06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SqlExportOptions {
    pub include_drop: bool,
    pub create_schema: bool,
    pub insert_mode: String,
    pub max_packet_bytes: usize,
    pub include_views: bool,
    pub include_routines: bool,
    pub include_triggers: bool,
    pub include_events: bool,
    pub strip_definer_views: bool,
    pub strip_definer_routines: bool,
    pub strip_definer_triggers: bool,
    pub strip_definer_events: bool,
}

impl Default for SqlExportOptions {
    fn default() -> Self {
        Self {
            include_drop: true,
            create_schema: false,
            insert_mode: "INSERT".to_string(),
            max_packet_bytes: 1024 * 1024,
            include_views: true,
            include_routines: true,
            include_triggers: true,
            include_events: true,
            strip_definer_views: false,
            strip_definer_routines: false,
            strip_definer_triggers: false,
            strip_definer_events: false,
        }
    }
}

/// Full export job request (`P8-T01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExportJobRequest {
    pub session_id: String,
    pub schema: String,
    pub tables: Vec<String>,
    pub where_clause: Option<String>,
    pub format: ExportFormat,
    pub content_mode: ExportContentMode,
    pub target: ExportTarget,
    pub gzip: bool,
    pub sql_opts: SqlExportOptions,
    pub csv_opts: CsvOptions,
    pub json_opts: JsonOptions,
    pub continue_on_error: bool,
}

/// Real-time progress payload emitted for both export and import jobs (`P8-T09`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TransferProgressEvent {
    pub task_id: String,
    pub kind: String,
    pub current_object: String,
    pub object_index: usize,
    pub total_objects: usize,
    pub rows_processed: u64,
    pub total_rows_estimate: u64,
    pub bytes_processed: u64,
    pub percent: u8,
    pub rows_per_sec: u64,
}

/// Final summary returned when an export job finishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExportReport {
    pub output_paths: Vec<String>,
    pub total_rows: u64,
    pub total_bytes: u64,
    pub duration_ms: u64,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub cancelled: bool,
    pub cli_args_preview: String,
}

/// Builds the CLI-equivalent argument preview string for the Export Wizard (`P8-T06`).
#[must_use]
pub fn format_cli_args_preview(req: &ExportJobRequest) -> String {
    let mut args = vec![
        format!("--schema={}", req.schema),
        format!("--format={:?}", req.format).to_lowercase(),
    ];
    if !req.tables.is_empty() {
        args.push(format!("--tables={}", req.tables.join(",")));
    }
    if req.gzip {
        args.push("--gzip".to_string());
    }
    if req.format == ExportFormat::Sql {
        if !req.sql_opts.include_views {
            args.push("--no-views".to_string());
        }
        if req.sql_opts.include_routines {
            args.push("--routines".to_string());
        }
        if req.sql_opts.include_triggers {
            args.push("--triggers".to_string());
        }
        if req.sql_opts.include_events {
            args.push("--events".to_string());
        }
        let mut strips = Vec::new();
        if req.sql_opts.strip_definer_views {
            strips.push("views");
        }
        if req.sql_opts.strip_definer_routines {
            strips.push("procs");
        }
        if req.sql_opts.strip_definer_triggers {
            strips.push("triggers");
        }
        if req.sql_opts.strip_definer_events {
            strips.push("events");
        }
        if !strips.is_empty() {
            args.push(format!("--strip-definer={}", strips.join(",")));
        }
    }
    args.join(" ")
}

enum PartialSink {
    Plain(BufWriter<File>),
    Gzip(GzEncoder<BufWriter<File>>),
}

impl PartialSink {
    fn open(final_path: &Path, gzip: bool) -> Result<(Self, PathBuf), AppError> {
        let partial = PathBuf::from(format!("{}.partial", final_path.display()));
        if let Some(parent) = partial.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
            })?;
        }
        let file = File::create(&partial).map_err(|e| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
        })?;
        let buf = BufWriter::with_capacity(1024 * 1024, file);
        let sink = if gzip {
            Self::Gzip(GzEncoder::new(buf, Compression::default()))
        } else {
            Self::Plain(buf)
        };
        Ok((sink, partial))
    }

    fn write_bytes(&mut self, data: &[u8]) -> Result<(), AppError> {
        match self {
            Self::Plain(w) => w.write_all(data),
            Self::Gzip(g) => g.write_all(data),
        }
        .map_err(|e| AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string()))
    }

    fn write_str(&mut self, s: &str) -> Result<(), AppError> {
        self.write_bytes(s.as_bytes())
    }

    fn finish(self, partial: &Path, final_path: &Path) -> Result<u64, AppError> {
        match self {
            Self::Plain(mut w) => w.flush().map_err(|e| {
                AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
            })?,
            Self::Gzip(g) => {
                let mut w = g.finish().map_err(|e| {
                    AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
                })?;
                w.flush().map_err(|e| {
                    AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
                })?;
            }
        }
        let size = fs::metadata(partial).map_or(0, |m| m.len());
        fs::rename(partial, final_path).map_err(|e| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
        })?;
        Ok(size)
    }
}

/// Runs a streaming export job on a dedicated job connection (`P8-T01`..`P8-T09`).
///
/// # Errors
/// Returns [`AppError`] on connection, MySQL, or file I/O failure.
#[allow(clippy::too_many_lines)]
pub async fn run_export_job<F>(
    sessions: &SessionManager,
    req: ExportJobRequest,
    task_id: String,
    cancel: CancellationToken,
    mut on_progress: F,
) -> Result<ExportReport, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let started = Instant::now();
    let cli_args_preview = format_cli_args_preview(&req);
    let mut conn = sessions
        .open_job_connection(&req.session_id, Some(&req.schema))
        .await?;

    // Consistent MVCC snapshot without LOCK TABLES (P8-T02)
    conn.query_drop("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await
        .map_err(|e| {
            AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(e.to_string())
        })?;
    conn.query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
        .await
        .map_err(|e| {
            AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(e.to_string())
        })?;

    let mut warnings = Vec::new();
    let mut errors = Vec::new();
    let mut output_paths = Vec::new();
    let mut total_rows = 0u64;
    let mut total_bytes = 0u64;

    let all_tables = query_tables(&mut conn, &req.schema).await?;
    let selected_tables: Vec<_> = if req.tables.is_empty() {
        all_tables
    } else {
        all_tables
            .into_iter()
            .filter(|t| req.tables.iter().any(|s| s == &t.name))
            .collect()
    };

    for tbl in &selected_tables {
        if let Some(eng) = tbl.engine.as_deref() {
            if !eng.eq_ignore_ascii_case("InnoDB") {
                warnings.push(format!(
                    "Table `{}` uses engine {eng} (consistent snapshot only guaranteed for InnoDB)",
                    tbl.name
                ));
            }
        }
    }

    let total_rows_est: u64 = selected_tables
        .iter()
        .map(|t| t.estimated_rows.unwrap_or(0))
        .sum::<u64>()
        .max(1);
    let total_objects = selected_tables.len().max(1);

    let result = match req.format {
        ExportFormat::Sql => {
            let final_path = match &req.target {
                ExportTarget::SingleFile { path } => PathBuf::from(path),
                ExportTarget::Folder { dir, file_pattern } => {
                    let fname = file_pattern
                        .replace("{schema}", &req.schema)
                        .replace("{table}", "dump");
                    PathBuf::from(dir).join(fname)
                }
            };
            let (mut sink, partial) = PartialSink::open(&final_path, req.gzip)?;
            let run_res = write_sql_dump(
                &mut conn,
                &req,
                &selected_tables
                    .iter()
                    .map(|t| t.name.clone())
                    .collect::<Vec<_>>(),
                &mut sink,
                &task_id,
                total_rows_est,
                started,
                &cancel,
                &mut on_progress,
                &mut warnings,
                &mut errors,
                &mut total_rows,
            )
            .await;

            match run_res {
                Ok(cancelled) if !cancelled => {
                    let bytes = sink.finish(&partial, &final_path)?;
                    total_bytes += bytes;
                    output_paths.push(final_path.display().to_string());
                    Ok(false)
                }
                Ok(_) => {
                    drop(sink);
                    let _ = fs::remove_file(&partial);
                    Ok(true)
                }
                Err(e) => {
                    drop(sink);
                    let _ = fs::remove_file(&partial);
                    Err(e)
                }
            }
        }
        ExportFormat::Csv | ExportFormat::Json | ExportFormat::Ndjson => {
            let mut was_cancelled = false;
            for (idx, tbl) in selected_tables.iter().enumerate() {
                if cancel.is_cancelled() {
                    was_cancelled = true;
                    break;
                }
                let final_path = resolve_table_target(&req, &tbl.name, idx);
                let (mut sink, partial) = PartialSink::open(&final_path, req.gzip)?;
                let res = export_table_non_sql(
                    &mut conn,
                    &req,
                    &tbl.name,
                    &mut sink,
                    idx,
                    total_objects,
                    &task_id,
                    total_rows_est,
                    started,
                    &cancel,
                    &mut on_progress,
                    &mut total_rows,
                )
                .await;
                match res {
                    Ok(true) => {
                        drop(sink);
                        let _ = fs::remove_file(&partial);
                        was_cancelled = true;
                        break;
                    }
                    Ok(false) => {
                        let bytes = sink.finish(&partial, &final_path)?;
                        total_bytes += bytes;
                        output_paths.push(final_path.display().to_string());
                    }
                    Err(err) => {
                        drop(sink);
                        let _ = fs::remove_file(&partial);
                        if req.continue_on_error {
                            errors.push(format!("{}: {err}", tbl.name));
                        } else {
                            let _ = conn.query_drop("COMMIT").await;
                            return Err(err);
                        }
                    }
                }
            }
            Ok(was_cancelled)
        }
    };

    let _ = conn.query_drop("COMMIT").await;
    let _ = conn.disconnect().await;

    let cancelled = result?;
    Ok(ExportReport {
        output_paths,
        total_rows,
        total_bytes,
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        warnings,
        errors,
        cancelled,
        cli_args_preview,
    })
}

fn resolve_table_target(req: &ExportJobRequest, table: &str, idx: usize) -> PathBuf {
    let ext = match req.format {
        ExportFormat::Sql => "sql",
        ExportFormat::Csv => "csv",
        ExportFormat::Json => "json",
        ExportFormat::Ndjson => "ndjson",
    };
    match &req.target {
        ExportTarget::SingleFile { path } => {
            if idx == 0 {
                PathBuf::from(path)
            } else {
                let p = Path::new(path);
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("export");
                let parent = p.parent().unwrap_or_else(|| Path::new("."));
                let suffix = if req.gzip {
                    format!("{ext}.gz")
                } else {
                    ext.to_string()
                };
                parent.join(format!("{stem}_{table}.{suffix}"))
            }
        }
        ExportTarget::Folder { dir, file_pattern } => {
            let mut name = file_pattern
                .replace("{schema}", &req.schema)
                .replace("{table}", table);
            if !name.contains('.') {
                name.push('.');
                name.push_str(ext);
                if req.gzip {
                    name.push_str(".gz");
                }
            }
            PathBuf::from(dir).join(name)
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
async fn write_sql_dump<F>(
    conn: &mut Conn,
    req: &ExportJobRequest,
    table_names: &[String],
    sink: &mut PartialSink,
    task_id: &str,
    total_rows_est: u64,
    started: Instant,
    cancel: &CancellationToken,
    on_progress: &mut F,
    warnings: &mut Vec<String>,
    errors: &mut Vec<String>,
    total_rows: &mut u64,
) -> Result<bool, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let q_schema = quote_ident(&req.schema);
    sink.write_str("-- QueryForge SQL Dump\n")?;
    sink.write_str("SET NAMES utf8mb4;\n")?;
    sink.write_str("SET @OLD_UNIQUE_CHECKS=@@UNIQUE_CHECKS, UNIQUE_CHECKS=0;\n")?;
    sink.write_str("SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0;\n")?;
    sink.write_str("SET @OLD_SQL_MODE=@@SQL_MODE, SQL_MODE='NO_AUTO_VALUE_ON_ZERO';\n")?;
    sink.write_str("SET @OLD_TIME_ZONE=@@TIME_ZONE, TIME_ZONE='+00:00';\n\n")?;

    if req.sql_opts.create_schema {
        sink.write_str(&format!("CREATE DATABASE IF NOT EXISTS {q_schema};\n"))?;
        sink.write_str(&format!("USE {q_schema};\n\n"))?;
    }

    let total_objects = table_names.len().max(1);
    for (idx, tbl) in table_names.iter().enumerate() {
        if cancel.is_cancelled() {
            return Ok(true);
        }
        let q_tbl = quote_ident(tbl);

        if req.content_mode != ExportContentMode::DataOnly {
            if req.sql_opts.include_drop {
                sink.write_str(&format!("DROP TABLE IF EXISTS {q_tbl};\n"))?;
            }
            match query_show_create(conn, ObjectKind::Table, &req.schema, tbl).await {
                Ok(ddl) => {
                    sink.write_str(&ddl)?;
                    sink.write_str(";\n\n")?;
                }
                Err(err) => {
                    if req.continue_on_error {
                        errors.push(format!("DDL {tbl}: {err}"));
                        continue;
                    }
                    return Err(err);
                }
            }
        }

        if req.content_mode != ExportContentMode::StructureOnly {
            let cols_info = query_columns(conn, &req.schema, tbl).await?;
            let insert_cols: Vec<String> = cols_info
                .iter()
                .filter(|c| !c.extra.to_ascii_uppercase().contains("GENERATED"))
                .map(|c| c.name.clone())
                .collect();

            if !insert_cols.is_empty() {
                let col_list = insert_cols
                    .iter()
                    .map(|c| quote_ident(c))
                    .collect::<Vec<_>>()
                    .join(", ");
                let select_list = col_list.clone();
                let mut select_sql = format!(
                    "SELECT {select_list} FROM {}",
                    quote_qualified(&req.schema, tbl)
                );
                if let Some(w) = req
                    .where_clause
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    select_sql.push_str(&format!(" WHERE {w}"));
                }

                let insert_kw = if req.sql_opts.insert_mode.eq_ignore_ascii_case("REPLACE") {
                    "REPLACE INTO"
                } else if req
                    .sql_opts
                    .insert_mode
                    .eq_ignore_ascii_case("INSERT IGNORE")
                {
                    "INSERT IGNORE INTO"
                } else {
                    "INSERT INTO"
                };

                let prefix = format!("{insert_kw} {q_tbl} ({col_list}) VALUES ");
                let packet_limit = req.sql_opts.max_packet_bytes.max(16 * 1024);

                let mut query_res = conn.query_iter(select_sql.as_str()).await.map_err(|e| {
                    AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql)
                        .with_detail(e.to_string())
                })?;

                let col_meta: Vec<Column> = query_res.columns_ref().to_vec();
                let mut batch_buf = String::new();
                let mut last_report = Instant::now();

                while let Some(row) = query_res.next().await.map_err(|e| {
                    AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql)
                        .with_detail(e.to_string())
                })? {
                    if cancel.is_cancelled() {
                        return Ok(true);
                    }
                    let tuple = format_sql_row_tuple(&row, &col_meta);
                    if batch_buf.is_empty() {
                        batch_buf.push_str(&prefix);
                        batch_buf.push_str(&tuple);
                    } else if batch_buf.len() + tuple.len() + 3 > packet_limit {
                        batch_buf.push_str(";\n");
                        sink.write_str(&batch_buf)?;
                        batch_buf.clear();
                        batch_buf.push_str(&prefix);
                        batch_buf.push_str(&tuple);
                    } else {
                        batch_buf.push(',');
                        batch_buf.push_str(&tuple);
                    }
                    *total_rows += 1;

                    if last_report.elapsed().as_millis() >= 100 {
                        last_report = Instant::now();
                        emit_transfer_progress(
                            on_progress,
                            task_id,
                            "export",
                            tbl,
                            idx,
                            total_objects,
                            *total_rows,
                            total_rows_est,
                            0,
                            started,
                        );
                    }
                }
                if !batch_buf.is_empty() {
                    batch_buf.push_str(";\n");
                    sink.write_str(&batch_buf)?;
                }
                sink.write_str("\n")?;
            }
        }
    }

    if req.content_mode != ExportContentMode::DataOnly {
        if req.sql_opts.include_views {
            if let Ok(views) = query_views(conn, &req.schema).await {
                for v in views {
                    if cancel.is_cancelled() {
                        return Ok(true);
                    }
                    if req.sql_opts.include_drop {
                        sink.write_str(&format!(
                            "DROP VIEW IF EXISTS {};\n",
                            quote_ident(&v.name)
                        ))?;
                    }
                    if let Ok(mut ddl) =
                        query_show_create(conn, ObjectKind::View, &req.schema, &v.name).await
                    {
                        if req.sql_opts.strip_definer_views {
                            ddl = strip_definer(&ddl, SqlMode::default());
                            if ddl.to_ascii_uppercase().contains("SQL SECURITY DEFINER") {
                                warnings.push(format!(
                                    "View `{}` uses SQL SECURITY DEFINER without DEFINER; importer user will own it.",
                                    v.name
                                ));
                            }
                        }
                        sink.write_str(&ddl)?;
                        sink.write_str(";\n\n")?;
                    }
                }
            }
        }

        if req.sql_opts.include_routines {
            if let Ok(routines) = query_routines(conn, &req.schema).await {
                if !routines.is_empty() {
                    sink.write_str("DELIMITER ;;\n")?;
                    for r in routines {
                        if cancel.is_cancelled() {
                            return Ok(true);
                        }
                        let kind = if r.routine_type.eq_ignore_ascii_case("FUNCTION") {
                            ObjectKind::Function
                        } else {
                            ObjectKind::Procedure
                        };
                        if req.sql_opts.include_drop {
                            sink.write_str(&format!(
                                "DROP {} IF EXISTS {} ;;\n",
                                r.routine_type.to_ascii_uppercase(),
                                quote_ident(&r.name)
                            ))?;
                        }
                        if let Ok(mut ddl) =
                            query_show_create(conn, kind, &req.schema, &r.name).await
                        {
                            if req.sql_opts.strip_definer_routines {
                                ddl = strip_definer(&ddl, SqlMode::default());
                            }
                            sink.write_str(&ddl)?;
                            sink.write_str(" ;;\n\n")?;
                        }
                    }
                    sink.write_str("DELIMITER ;\n\n")?;
                }
            }
        }

        if req.sql_opts.include_triggers {
            if let Ok(triggers) = query_triggers(conn, &req.schema, None).await {
                if !triggers.is_empty() {
                    sink.write_str("DELIMITER ;;\n")?;
                    for tr in triggers {
                        if req.sql_opts.include_drop {
                            sink.write_str(&format!(
                                "DROP TRIGGER IF EXISTS {} ;;\n",
                                quote_ident(&tr.name)
                            ))?;
                        }
                        if let Ok(mut ddl) =
                            query_show_create(conn, ObjectKind::Trigger, &req.schema, &tr.name)
                                .await
                        {
                            if req.sql_opts.strip_definer_triggers {
                                ddl = strip_definer(&ddl, SqlMode::default());
                            }
                            sink.write_str(&ddl)?;
                            sink.write_str(" ;;\n\n")?;
                        }
                    }
                    sink.write_str("DELIMITER ;\n\n")?;
                }
            }
        }

        if req.sql_opts.include_events {
            if let Ok(events) = query_events(conn, &req.schema).await {
                if !events.is_empty() {
                    sink.write_str("DELIMITER ;;\n")?;
                    for ev in events {
                        if req.sql_opts.include_drop {
                            sink.write_str(&format!(
                                "DROP EVENT IF EXISTS {} ;;\n",
                                quote_ident(&ev.name)
                            ))?;
                        }
                        if let Ok(mut ddl) =
                            query_show_create(conn, ObjectKind::Event, &req.schema, &ev.name).await
                        {
                            if req.sql_opts.strip_definer_events {
                                ddl = strip_definer(&ddl, SqlMode::default());
                            }
                            sink.write_str(&ddl)?;
                            sink.write_str(" ;;\n\n")?;
                        }
                    }
                    sink.write_str("DELIMITER ;\n\n")?;
                }
            }
        }
    }

    sink.write_str("SET TIME_ZONE=@OLD_TIME_ZONE;\n")?;
    sink.write_str("SET SQL_MODE=@OLD_SQL_MODE;\n")?;
    sink.write_str("SET FOREIGN_KEY_CHECKS=@OLD_FOREIGN_KEY_CHECKS;\n")?;
    sink.write_str("SET UNIQUE_CHECKS=@OLD_UNIQUE_CHECKS;\n")?;

    emit_transfer_progress(
        on_progress,
        task_id,
        "export",
        "done",
        total_objects,
        total_objects,
        *total_rows,
        total_rows_est,
        0,
        started,
    );
    Ok(false)
}

#[allow(clippy::too_many_arguments)]
async fn export_table_non_sql<F>(
    conn: &mut Conn,
    req: &ExportJobRequest,
    table: &str,
    sink: &mut PartialSink,
    idx: usize,
    total_objects: usize,
    task_id: &str,
    total_rows_est: u64,
    started: Instant,
    cancel: &CancellationToken,
    on_progress: &mut F,
    total_rows: &mut u64,
) -> Result<bool, AppError>
where
    F: FnMut(TransferProgressEvent) + Send,
{
    let mut sql = format!("SELECT * FROM {}", quote_qualified(&req.schema, table));
    if let Some(w) = req
        .where_clause
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sql.push_str(&format!(" WHERE {w}"));
    }

    let mut query_res = conn.query_iter(sql.as_str()).await.map_err(|e| {
        AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(e.to_string())
    })?;
    let cols: Vec<Column> = query_res.columns_ref().to_vec();

    match req.format {
        ExportFormat::Csv => {
            if req.csv_opts.utf8_bom {
                sink.write_bytes(&[0xEF, 0xBB, 0xBF])?;
            }
            let delim = if req.csv_opts.delimiter == "\\t" {
                "\t"
            } else {
                req.csv_opts.delimiter.as_str()
            };
            let q = req.csv_opts.quote_char.as_str();
            let eol = if req.csv_opts.line_ending == "CRLF" {
                "\r\n"
            } else {
                "\n"
            };

            if req.csv_opts.include_header {
                let hdr: Vec<String> = cols
                    .iter()
                    .map(|c| format_csv_field(&c.name_str(), delim, q))
                    .collect();
                sink.write_str(&hdr.join(delim))?;
                sink.write_str(eol)?;
            }

            while let Some(row) = query_res.next().await.map_err(|e| {
                AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql)
                    .with_detail(e.to_string())
            })? {
                if cancel.is_cancelled() {
                    return Ok(true);
                }
                let mut fields = Vec::with_capacity(cols.len());
                for (ci, col) in cols.iter().enumerate() {
                    let val = row.as_ref(ci).unwrap_or(&Value::NULL);
                    let cell = match val {
                        Value::NULL => req.csv_opts.null_token.clone(),
                        Value::Bytes(b) if is_binary_col(col) => format!("0x{}", hex_encode(b)),
                        _ => format_csv_field(&mysql_val_to_string(val), delim, q),
                    };
                    fields.push(cell);
                }
                sink.write_str(&fields.join(delim))?;
                sink.write_str(eol)?;
                *total_rows += 1;
            }
        }
        ExportFormat::Json | ExportFormat::Ndjson => {
            let ndjson = req.format == ExportFormat::Ndjson || req.json_opts.ndjson;
            if !ndjson {
                if req.json_opts.wrap_metadata {
                    let col_names: Vec<String> =
                        cols.iter().map(|c| c.name_str().into_owned()).collect();
                    let meta_json = serde_json::to_string(&col_names)
                        .map_err(|e| AppError::internal(e.to_string()))?;
                    sink.write_str(&format!(
                        "{{\"table\":{},\"columns\":{meta_json},\"rows\":[\n",
                        serde_json::to_string(table).unwrap_or_default()
                    ))?;
                } else {
                    sink.write_str("[\n")?;
                }
            }

            let mut first = true;
            while let Some(row) = query_res.next().await.map_err(|e| {
                AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql)
                    .with_detail(e.to_string())
            })? {
                if cancel.is_cancelled() {
                    return Ok(true);
                }
                let mut obj = serde_json::Map::new();
                for (ci, col) in cols.iter().enumerate() {
                    let val = row.as_ref(ci).unwrap_or(&Value::NULL);
                    obj.insert(col.name_str().into_owned(), mysql_val_to_json(val, col));
                }
                let serialized = if !ndjson && req.json_opts.pretty {
                    serde_json::to_string_pretty(&obj)
                } else {
                    serde_json::to_string(&obj)
                }
                .map_err(|e| AppError::internal(e.to_string()))?;

                if ndjson {
                    sink.write_str(&serialized)?;
                    sink.write_str("\n")?;
                } else {
                    if !first {
                        sink.write_str(",\n")?;
                    }
                    first = false;
                    sink.write_str(&serialized)?;
                }
                *total_rows += 1;
            }

            if !ndjson {
                if req.json_opts.wrap_metadata {
                    sink.write_str("\n]}\n")?;
                } else {
                    sink.write_str("\n]\n")?;
                }
            }
        }
        ExportFormat::Sql => {}
    }

    emit_transfer_progress(
        on_progress,
        task_id,
        "export",
        table,
        idx + 1,
        total_objects,
        *total_rows,
        total_rows_est,
        0,
        started,
    );
    Ok(false)
}

#[allow(clippy::too_many_arguments)]
fn emit_transfer_progress<F>(
    on_progress: &mut F,
    task_id: &str,
    kind: &str,
    current_object: &str,
    object_index: usize,
    total_objects: usize,
    rows_processed: u64,
    total_rows_estimate: u64,
    bytes_processed: u64,
    started: Instant,
) where
    F: FnMut(TransferProgressEvent) + Send,
{
    let secs = started.elapsed().as_secs_f64().max(0.001);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rows_per_sec = (rows_processed as f64 / secs) as u64;
    let pct = if current_object == "done" {
        100
    } else {
        u8::try_from(((rows_processed.saturating_mul(99)) / total_rows_estimate.max(1)).min(99))
            .unwrap_or(99)
    };
    on_progress(TransferProgressEvent {
        task_id: task_id.to_string(),
        kind: kind.to_string(),
        current_object: current_object.to_string(),
        object_index,
        total_objects,
        rows_processed,
        total_rows_estimate,
        bytes_processed,
        percent: pct,
        rows_per_sec,
    });
}

fn is_binary_col(col: &Column) -> bool {
    let ct = format!("{:?}", col.column_type());
    col.flags().contains(ColumnFlags::BINARY_FLAG)
        && (ct.contains("BLOB")
            || ct.contains("BINARY")
            || ct.contains("BIT")
            || ct.contains("GEOMETRY"))
}

fn is_numeric_mysql_col(col: &Column) -> bool {
    let ct = format!("{:?}", col.column_type());
    ct.contains("TINY")
        || ct.contains("SHORT")
        || ct.contains("LONG")
        || ct.contains("INT24")
        || ct.contains("DECIMAL")
        || ct.contains("FLOAT")
        || ct.contains("DOUBLE")
        || ct.contains("YEAR")
}

fn format_sql_row_tuple(row: &Row, cols: &[Column]) -> String {
    let mut parts = Vec::with_capacity(cols.len());
    for (idx, col) in cols.iter().enumerate() {
        let val = row.as_ref(idx).unwrap_or(&Value::NULL);
        match val {
            Value::NULL => parts.push("NULL".to_string()),
            Value::Int(i) => parts.push(i.to_string()),
            Value::UInt(u) => parts.push(u.to_string()),
            Value::Float(f) => parts.push(if f.is_finite() {
                f.to_string()
            } else {
                "NULL".into()
            }),
            Value::Double(d) => parts.push(if d.is_finite() {
                d.to_string()
            } else {
                "NULL".into()
            }),
            Value::Bytes(bytes) => {
                if is_binary_col(col) {
                    parts.push(format!("0x{}", hex_encode(bytes)));
                } else if let Ok(s) = std::str::from_utf8(bytes) {
                    if is_numeric_mysql_col(col) && !s.is_empty() && s.parse::<f64>().is_ok() {
                        parts.push(s.to_string());
                    } else {
                        parts.push(quote_string(s));
                    }
                } else {
                    parts.push(format!("0x{}", hex_encode(bytes)));
                }
            }
            _ => parts.push(quote_string(&mysql_val_to_string(val))),
        }
    }
    format!("({})", parts.join(","))
}

fn mysql_val_to_string(val: &Value) -> String {
    match val {
        Value::NULL => String::new(),
        Value::Int(i) => i.to_string(),
        Value::UInt(u) => u.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Double(d) => d.to_string(),
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        Value::Date(y, m, d, hh, mm, ss, micro) => {
            if *hh == 0 && *mm == 0 && *ss == 0 && *micro == 0 {
                format!("{y:04}-{m:02}-{d:02}")
            } else if *micro == 0 {
                format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
            } else {
                format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}.{micro:06}")
            }
        }
        Value::Time(neg, days, hh, mm, ss, micro) => {
            let sign = if *neg { "-" } else { "" };
            let h = *days * 24 + u32::from(*hh);
            if *micro == 0 {
                format!("{sign}{h:02}:{mm:02}:{ss:02}")
            } else {
                format!("{sign}{h:02}:{mm:02}:{ss:02}.{micro:06}")
            }
        }
    }
}

fn mysql_val_to_json(val: &Value, col: &Column) -> serde_json::Value {
    match val {
        Value::NULL => serde_json::Value::Null,
        Value::Int(i) => {
            if (*i).abs() > 9_007_199_254_740_991 {
                serde_json::Value::String(i.to_string())
            } else {
                serde_json::Value::from(*i)
            }
        }
        Value::UInt(u) => {
            if *u > 9_007_199_254_740_991 {
                serde_json::Value::String(u.to_string())
            } else {
                serde_json::Value::from(*u)
            }
        }
        Value::Float(f) => serde_json::Number::from_f64(f64::from(*f))
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        Value::Double(d) => serde_json::Number::from_f64(*d)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        Value::Bytes(bytes) => {
            if is_binary_col(col) {
                serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(bytes))
            } else {
                let s = String::from_utf8_lossy(bytes).into_owned();
                let ct = format!("{:?}", col.column_type());
                if ct.contains("JSON") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&s) {
                        return parsed;
                    }
                }
                if (ct.contains("LONG")
                    || ct.contains("SHORT")
                    || ct.contains("TINY")
                    || ct.contains("INT24"))
                    && !ct.contains("DECIMAL")
                {
                    if let Ok(i) = s.parse::<i64>() {
                        if i.abs() <= 9_007_199_254_740_991 {
                            return serde_json::Value::from(i);
                        }
                    }
                }
                serde_json::Value::String(s)
            }
        }
        _ => serde_json::Value::String(mysql_val_to_string(val)),
    }
}

fn format_csv_field(s: &str, delim: &str, quote: &str) -> String {
    if quote.is_empty() {
        return s.to_string();
    }
    if s.contains(delim) || s.contains(quote) || s.contains('\n') || s.contains('\r') {
        let escaped = s.replace(quote, &format!("{quote}{quote}"));
        format!("{quote}{escaped}{quote}")
    } else {
        s.to_string()
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut s, "{b:02X}");
    }
    s
}
