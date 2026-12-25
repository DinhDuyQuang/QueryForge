//! Query execution types, lossless MySQL value conversion, and progress events (`P5-T04`, `P5-T11`).

use mysql_async::consts::ColumnFlags;
use mysql_async::{Column, Row, Value};
use qf_sql::StatementKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Execution scope requested by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExecMode {
    All,
    Selection,
    Current,
}

/// Options controlling a batch execution run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExecOptions {
    pub row_limit: u32,
    pub stop_on_error: bool,
    pub auto_commit: Option<bool>,
}

impl Default for ExecOptions {
    fn default() -> Self {
        Self {
            row_limit: 1000,
            stop_on_error: true,
            auto_commit: None,
        }
    }
}

/// Lossless cell value representation safe for JSON / TypeScript without 53-bit precision loss.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "t", content = "v")]
#[ts(export)]
pub enum CellValue {
    Null,
    Int(String),
    Uint(String),
    Float(f64),
    Text(String),
    Bytes(String),
}

/// Column metadata extracted from a MySQL result set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnMeta {
    pub name: String,
    pub org_name: String,
    pub table: String,
    pub org_table: String,
    pub schema: String,
    pub column_type: String,
    pub is_nullable: bool,
    pub is_primary_key: bool,
    pub is_auto_increment: bool,
    pub is_unsigned: bool,
    pub is_binary: bool,
    pub max_length: u32,
}

/// Materialized result set returned by a statement (`SELECT`, `SHOW`, `CALL`, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResultSetData {
    pub result_id: String,
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<CellValue>>,
    pub total_rows_fetched: usize,
    pub truncated: bool,
    pub applied_limit: Option<u32>,
}

/// Single MySQL warning/note returned by `SHOW WARNINGS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WarningItem {
    pub level: String,
    pub code: u16,
    pub message: String,
}

/// Final status of an individual statement in a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StatementStatus {
    Success,
    Failed,
    Cancelled,
    Skipped,
}

/// Per-statement execution summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StatementResult {
    pub index: usize,
    pub sql_preview: String,
    pub kind: String,
    pub status: StatementStatus,
    pub duration_ms: u64,
    pub fetch_ms: u64,
    pub rows_affected: u64,
    pub last_insert_id: u64,
    pub warnings_count: u16,
    pub warnings: Vec<WarningItem>,
    pub result_sets: Vec<ResultSetData>,
    pub error_message: Option<String>,
    pub error_code: Option<u16>,
    pub error_line: Option<u32>,
    pub in_transaction: bool,
    pub cancel_notice: Option<String>,
}

/// Overall execution report for a script/batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExecutionReport {
    pub task_id: String,
    pub tab_id: String,
    pub statements: Vec<StatementResult>,
    pub total_duration_ms: u64,
    pub completed_count: usize,
    pub failed_count: usize,
    pub cancelled: bool,
    pub in_transaction: bool,
    pub active_schema: Option<String>,
}

/// Real-time query execution progress event emitted to the UI (`<= 10 Hz`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryProgressEvent {
    pub task_id: String,
    pub tab_id: String,
    pub current_index: usize,
    pub total_statements: usize,
    pub percent: u8,
    pub phase: String,
    pub rows_fetched: usize,
    pub elapsed_ms: u64,
}

/// Converts a `mysql_async::Column` into [`ColumnMeta`].
#[must_use]
pub fn column_to_meta(col: &Column) -> ColumnMeta {
    let flags = col.flags();
    let col_type = format!("{:?}", col.column_type())
        .trim_start_matches("MYSQL_TYPE_")
        .to_string();
    ColumnMeta {
        name: col.name_str().into_owned(),
        org_name: col.org_name_str().into_owned(),
        table: col.table_str().into_owned(),
        org_table: col.org_table_str().into_owned(),
        schema: col.schema_str().into_owned(),
        column_type: col_type,
        is_nullable: !flags.contains(ColumnFlags::NOT_NULL_FLAG),
        is_primary_key: flags.contains(ColumnFlags::PRI_KEY_FLAG),
        is_auto_increment: flags.contains(ColumnFlags::AUTO_INCREMENT_FLAG),
        is_unsigned: flags.contains(ColumnFlags::UNSIGNED_FLAG),
        is_binary: flags.contains(ColumnFlags::BINARY_FLAG),
        max_length: col.column_length(),
    }
}

/// Converts a `mysql_async::Row` into `Vec<CellValue>`, preserving types and binary safety
/// even when MySQL text protocol delivers values as `Value::Bytes`.
#[must_use]
pub fn row_to_cells(row: &Row, cols: &[ColumnMeta]) -> Vec<CellValue> {
    let mut cells = Vec::with_capacity(cols.len());
    for (idx, col) in cols.iter().enumerate() {
        let val = row.as_ref(idx).unwrap_or(&Value::NULL);
        cells.push(value_to_cell_typed(val, col));
    }
    cells
}

fn format_bytes_hex(bytes: &[u8]) -> CellValue {
    let mut hex = String::with_capacity(2 + bytes.len().min(64) * 2);
    hex.push_str("0x");
    for b in bytes.iter().take(64) {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02X}");
    }
    if bytes.len() > 64 {
        hex.push_str("...");
    }
    CellValue::Bytes(hex)
}

fn value_to_cell_typed(val: &Value, col: &ColumnMeta) -> CellValue {
    if let Value::Bytes(bytes) = val {
        let ct = col.column_type.as_str();
        let is_blob_or_bin = col.is_binary
            && (ct.contains("BLOB") || ct.contains("BINARY") || ct == "BIT" || ct == "GEOMETRY");
        if is_blob_or_bin {
            return format_bytes_hex(bytes);
        }
        if let Ok(s) = std::str::from_utf8(bytes) {
            if matches!(
                ct,
                "TINY" | "SHORT" | "LONG" | "LONGLONG" | "INT24" | "YEAR"
            ) {
                if col.is_unsigned && s.parse::<u64>().is_ok() {
                    return CellValue::Uint(s.to_string());
                }
                if s.parse::<i64>().is_ok() {
                    return CellValue::Int(s.to_string());
                }
            } else if matches!(ct, "FLOAT" | "DOUBLE") {
                if let Ok(f) = s.parse::<f64>() {
                    if f.is_finite() {
                        return CellValue::Float(f);
                    }
                }
            }
            return CellValue::Text(s.to_string());
        }
        return format_bytes_hex(bytes);
    }
    value_to_cell(val)
}

/// Converts a `mysql_async::Value` into [`CellValue`].
#[must_use]
pub fn value_to_cell(val: &Value) -> CellValue {
    match val {
        Value::NULL => CellValue::Null,
        Value::Int(i) => CellValue::Int(i.to_string()),
        Value::UInt(u) => CellValue::Uint(u.to_string()),
        Value::Float(f) => CellValue::Float(f64::from(*f)),
        Value::Double(d) => CellValue::Float(*d),
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(s) => CellValue::Text(s.to_string()),
            Err(_) => {
                let mut hex = String::with_capacity(2 + bytes.len().min(64) * 2);
                hex.push_str("0x");
                for b in bytes.iter().take(64) {
                    use std::fmt::Write;
                    let _ = write!(&mut hex, "{b:02X}");
                }
                if bytes.len() > 64 {
                    hex.push_str("...");
                }
                CellValue::Bytes(hex)
            }
        },
        Value::Date(y, m, d, hh, mm, ss, micro) => {
            if *hh == 0 && *mm == 0 && *ss == 0 && *micro == 0 {
                CellValue::Text(format!("{y:04}-{m:02}-{d:02}"))
            } else if *micro == 0 {
                CellValue::Text(format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}"))
            } else {
                CellValue::Text(format!(
                    "{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}.{micro:06}"
                ))
            }
        }
        Value::Time(neg, days, hh, mm, ss, micro) => {
            let sign = if *neg { "-" } else { "" };
            let total_h = *days * 24 + u32::from(*hh);
            if *micro == 0 {
                CellValue::Text(format!("{sign}{total_h:02}:{mm:02}:{ss:02}"))
            } else {
                CellValue::Text(format!("{sign}{total_h:02}:{mm:02}:{ss:02}.{micro:06}"))
            }
        }
    }
}

/// Converts [`StatementKind`] into a stable display tag.
#[must_use]
pub const fn statement_kind_label(kind: StatementKind) -> &'static str {
    match kind {
        StatementKind::Select => "SELECT",
        StatementKind::Insert => "INSERT",
        StatementKind::Update => "UPDATE",
        StatementKind::Delete => "DELETE",
        StatementKind::Replace => "REPLACE",
        StatementKind::Create => "CREATE",
        StatementKind::Alter => "ALTER",
        StatementKind::Drop => "DROP",
        StatementKind::Truncate => "TRUNCATE",
        StatementKind::Call => "CALL",
        StatementKind::Show => "SHOW",
        StatementKind::Explain => "EXPLAIN",
        StatementKind::Describe => "DESCRIBE",
        StatementKind::Use => "USE",
        StatementKind::Set => "SET",
        StatementKind::Grant => "GRANT",
        StatementKind::Revoke => "REVOKE",
        StatementKind::Transaction => "TRANSACTION",
        StatementKind::Other => "OTHER",
    }
}

/// Extracts a 1-based line number from MySQL syntax errors (`"... at line N"`).
#[must_use]
pub fn extract_error_line(msg: &str) -> Option<u32> {
    let marker = "at line ";
    let idx = msg.rfind(marker)?;
    let rest = &msg[idx + marker.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<u32>().ok()
}

/// Builds a concise single-line SQL preview capped at 120 chars.
#[must_use]
pub fn sql_preview(sql: &str) -> String {
    let single: String = sql.split_whitespace().collect::<Vec<_>>().join(" ");
    if single.chars().count() <= 120 {
        single
    } else {
        let mut s: String = single.chars().take(117).collect();
        s.push_str("...");
        s
    }
}
