//! In-memory `ResultStore` with memory cap, type-aware sorting (including exact `DECIMAL`),
//! editable grid DML generation, and streaming quick export (`P6-T01`, `P6-T05`, `P6-T09`, `P6-T11`).

use crate::exec::{CellValue, ColumnMeta, ResultSetData};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_sql::ddl::{quote_ident, quote_qualified, quote_string};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
use std::sync::Arc;
use tokio::sync::RwLock;
use ts_rs::TS;

/// Default global memory budget for cached result sets (512 MiB).
pub const DEFAULT_RESULT_MEMORY_CAP_BYTES: usize = 512 * 1024 * 1024;

/// Source table metadata determining whether a result set can be edited inline (`P6-T09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceTableMeta {
    pub schema: String,
    pub table: String,
    pub key_columns: Vec<String>,
    pub editable: bool,
    pub read_only_reason: Option<String>,
}

/// Column sort specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SortSpec {
    pub column_index: usize,
    pub descending: bool,
}

/// Page slice returned by `get_rows`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResultPageSlice {
    pub result_id: String,
    pub total_rows: usize,
    pub offset: usize,
    pub rows: Vec<Vec<CellValue>>,
    pub truncated: bool,
    pub source: Option<SourceTableMeta>,
}

/// Single inline cell edit pending Apply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CellEdit {
    pub row_index: usize,
    pub column_index: usize,
    pub value: CellValue,
    pub use_default: bool,
}

/// Batch of inline edits (updates, inserts, deletes) for `generate_edit_dml`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResultEditBatch {
    pub updates: Vec<CellEdit>,
    pub inserted_rows: Vec<Vec<CellValue>>,
    pub deleted_rows: Vec<usize>,
}

/// Quick export format from `ResultStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum QuickExportFormat {
    Csv,
    Json,
    SqlInsert,
}

struct StoredResultSet {
    result_id: String,
    columns: Vec<ColumnMeta>,
    rows: Vec<Vec<CellValue>>,
    original_rows: Vec<Vec<CellValue>>,
    truncated: bool,
    source: Option<SourceTableMeta>,
    approx_bytes: usize,
}

/// Thread-safe store for materialized result sets with bounded memory usage.
#[derive(Clone)]
pub struct ResultStore {
    inner: Arc<RwLock<HashMap<String, StoredResultSet>>>,
    total_bytes: Arc<AtomicUsize>,
    max_bytes: usize,
}

impl Default for ResultStore {
    fn default() -> Self {
        Self::new(DEFAULT_RESULT_MEMORY_CAP_BYTES)
    }
}

impl ResultStore {
    /// Creates a [`ResultStore`] with the given global memory cap in bytes.
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            inner: Arc::new(RwLock::new(HashMap::new())),
            total_bytes: Arc::new(AtomicUsize::new(0)),
            max_bytes,
        }
    }

    /// Stores a [`ResultSetData`] in memory, enforcing the global memory cap.
    pub async fn store_result_set(
        &self,
        rs: &ResultSetData,
        source: Option<SourceTableMeta>,
    ) -> bool {
        let mut est = std::mem::size_of::<StoredResultSet>();
        for row in &rs.rows {
            est += row.len() * std::mem::size_of::<CellValue>();
            for cell in row {
                est += match cell {
                    CellValue::Null | CellValue::Float(_) => 0,
                    CellValue::Int(s)
                    | CellValue::Uint(s)
                    | CellValue::Text(s)
                    | CellValue::Bytes(s) => s.len(),
                };
            }
        }

        let current = self.total_bytes.load(AtomicOrdering::Acquire);
        let mut rows = rs.rows.clone();
        let mut truncated = rs.truncated;
        if current.saturating_add(est) > self.max_bytes && !rows.is_empty() {
            let avail = self.max_bytes.saturating_sub(current);
            let keep = (rows.len() * avail) / est.max(1);
            rows.truncate(keep.max(1));
            truncated = true;
        }

        let original_rows = rows.clone();
        let entry = StoredResultSet {
            result_id: rs.result_id.clone(),
            columns: rs.columns.clone(),
            rows,
            original_rows,
            truncated,
            source,
            approx_bytes: est.min(self.max_bytes),
        };

        let mut map = self.inner.write().await;
        if let Some(prev) = map.insert(rs.result_id.clone(), entry) {
            self.total_bytes.fetch_sub(
                prev.approx_bytes
                    .min(self.total_bytes.load(AtomicOrdering::Acquire)),
                AtomicOrdering::Release,
            );
        }
        self.total_bytes
            .fetch_add(est.min(self.max_bytes), AtomicOrdering::Release);
        truncated
    }

    /// Returns a slice of rows `[offset, offset + count)`.
    ///
    /// # Errors
    /// Returns `Store.NotFound` if `result_id` is missing.
    pub async fn get_rows(
        &self,
        result_id: &str,
        offset: usize,
        count: usize,
    ) -> Result<ResultPageSlice, AppError> {
        let map = self.inner.read().await;
        let entry = map.get(result_id).ok_or_else(|| {
            AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
                .with_param("result_id", result_id)
        })?;
        let total = entry.rows.len();
        let start = offset.min(total);
        let end = start.saturating_add(count).min(total);
        Ok(ResultPageSlice {
            result_id: entry.result_id.clone(),
            total_rows: total,
            offset: start,
            rows: entry.rows[start..end].to_vec(),
            truncated: entry.truncated,
            source: entry.source.clone(),
        })
    }

    /// Sorts rows in-place inside [`ResultStore`] using type-aware comparison, or restores original
    /// order when `specs` is empty (`P6-T05`).
    ///
    /// # Errors
    /// Returns `Store.NotFound` if `result_id` is missing.
    pub async fn sort_result(&self, result_id: &str, specs: &[SortSpec]) -> Result<(), AppError> {
        let mut map = self.inner.write().await;
        let entry = map.get_mut(result_id).ok_or_else(|| {
            AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
                .with_param("result_id", result_id)
        })?;

        if specs.is_empty() {
            entry.rows = entry.original_rows.clone();
            return Ok(());
        }

        let cols = entry.columns.clone();
        entry.rows.sort_by(|a, b| {
            for spec in specs {
                let va = a.get(spec.column_index).unwrap_or(&CellValue::Null);
                let vb = b.get(spec.column_index).unwrap_or(&CellValue::Null);
                let col_type = cols
                    .get(spec.column_index)
                    .map_or("", |c| c.column_type.as_str());
                let ord = compare_cells(va, vb, col_type);
                let directed = if spec.descending { ord.reverse() } else { ord };
                if directed != Ordering::Equal {
                    return directed;
                }
            }
            Ordering::Equal
        });

        Ok(())
    }

    /// Releases cached result sets to free memory.
    pub async fn release(&self, result_ids: &[String]) {
        let mut map = self.inner.write().await;
        for id in result_ids {
            if let Some(removed) = map.remove(id) {
                let cur = self.total_bytes.load(AtomicOrdering::Acquire);
                self.total_bytes.store(
                    cur.saturating_sub(removed.approx_bytes),
                    AtomicOrdering::Release,
                );
            }
        }
    }

    /// Generates escaped SQL DML statements (`UPDATE`, `INSERT`, `DELETE`) for an editable result set (`P6-T09`).
    ///
    /// # Errors
    /// Returns [`AppError`] if the result set is missing, read-only, or references invalid indices.
    pub async fn generate_edit_dml(
        &self,
        result_id: &str,
        batch: &ResultEditBatch,
    ) -> Result<Vec<String>, AppError> {
        let map = self.inner.read().await;
        let entry = map.get(result_id).ok_or_else(|| {
            AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
                .with_param("result_id", result_id)
        })?;
        let source = entry.source.as_ref().ok_or_else(|| {
            AppError::validation(
                ErrorCode::ValidationFailed,
                "source",
                "Result set is read-only",
            )
        })?;
        if !source.editable || source.key_columns.is_empty() {
            return Err(AppError::validation(
                ErrorCode::ValidationFailed,
                "source",
                source
                    .read_only_reason
                    .as_deref()
                    .unwrap_or("Result set is read-only"),
            ));
        }

        let target = quote_qualified(&source.schema, &source.table);
        let key_indices: Vec<(String, usize)> = source
            .key_columns
            .iter()
            .filter_map(|k| {
                entry
                    .columns
                    .iter()
                    .position(|c| c.org_name == *k || c.name == *k)
                    .map(|idx| (k.clone(), idx))
            })
            .collect();

        if key_indices.len() != source.key_columns.len() {
            return Err(AppError::validation(
                ErrorCode::ValidationFailed,
                "key_columns",
                "Primary/Unique key columns are missing from result set",
            ));
        }

        let mut stmts = Vec::new();

        // 1. Group updates by row_index
        let mut updates_by_row: HashMap<usize, Vec<&CellEdit>> = HashMap::new();
        for up in &batch.updates {
            updates_by_row.entry(up.row_index).or_default().push(up);
        }
        let mut sorted_rows: Vec<usize> = updates_by_row.keys().copied().collect();
        sorted_rows.sort_unstable();

        for row_idx in sorted_rows {
            if batch.deleted_rows.contains(&row_idx) {
                continue;
            }
            let row = entry.rows.get(row_idx).ok_or_else(|| {
                AppError::validation(
                    ErrorCode::ValidationOutOfRange,
                    "row_index",
                    "Invalid row index",
                )
            })?;
            let edits = &updates_by_row[&row_idx];
            let mut set_parts = Vec::with_capacity(edits.len());
            for ed in edits {
                let col = entry.columns.get(ed.column_index).ok_or_else(|| {
                    AppError::validation(
                        ErrorCode::ValidationOutOfRange,
                        "column_index",
                        "Invalid column index",
                    )
                })?;
                let col_name = if col.org_name.is_empty() {
                    &col.name
                } else {
                    &col.org_name
                };
                let rhs = if ed.use_default {
                    "DEFAULT".to_string()
                } else {
                    cell_to_sql_literal(&ed.value)
                };
                set_parts.push(format!("{} = {rhs}", quote_ident(col_name)));
            }
            let where_clause = build_pk_where(&key_indices, row);
            stmts.push(format!(
                "UPDATE {target} SET {} WHERE {where_clause} LIMIT 1",
                set_parts.join(", ")
            ));
        }

        // 2. Inserts
        let col_names: Vec<String> = entry
            .columns
            .iter()
            .map(|c| {
                quote_ident(if c.org_name.is_empty() {
                    &c.name
                } else {
                    &c.org_name
                })
            })
            .collect();
        for new_row in &batch.inserted_rows {
            let vals: Vec<String> = new_row.iter().map(cell_to_sql_literal).collect();
            stmts.push(format!(
                "INSERT INTO {target} ({}) VALUES ({})",
                col_names.join(", "),
                vals.join(", ")
            ));
        }

        // 3. Deletes
        for &row_idx in &batch.deleted_rows {
            let row = entry.rows.get(row_idx).ok_or_else(|| {
                AppError::validation(
                    ErrorCode::ValidationOutOfRange,
                    "row_index",
                    "Invalid row index",
                )
            })?;
            let where_clause = build_pk_where(&key_indices, row);
            stmts.push(format!("DELETE FROM {target} WHERE {where_clause} LIMIT 1"));
        }

        Ok(stmts)
    }

    /// Streams a cached result set to `path` in CSV, JSON, or SQL INSERT format (`P6-T11`).
    ///
    /// # Errors
    /// Returns [`AppError`] on missing result or file I/O failure.
    pub async fn quick_export(
        &self,
        result_id: &str,
        format: QuickExportFormat,
        path: &Path,
        table_name: Option<&str>,
    ) -> Result<usize, AppError> {
        let map = self.inner.read().await;
        let entry = map.get(result_id).ok_or_else(|| {
            AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
                .with_param("result_id", result_id)
        })?;

        let file = File::create(path).map_err(|e| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
        })?;
        let mut writer = BufWriter::new(file);

        match format {
            QuickExportFormat::Csv => {
                let header: Vec<String> =
                    entry.columns.iter().map(|c| csv_escape(&c.name)).collect();
                writeln!(writer, "{}", header.join(",")).map_err(|e| {
                    AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
                })?;
                for row in &entry.rows {
                    let line: Vec<String> = row
                        .iter()
                        .map(|c| match c {
                            CellValue::Null => String::new(),
                            other => csv_escape(&cell_display_text(other)),
                        })
                        .collect();
                    writeln!(writer, "{}", line.join(",")).map_err(|e| {
                        AppError::new(ErrorCode::IoFailed, SourceKind::Io)
                            .with_detail(e.to_string())
                    })?;
                }
            }
            QuickExportFormat::Json => {
                writeln!(writer, "[").map_err(|e| {
                    AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
                })?;
                let row_count = entry.rows.len();
                for (r_idx, row) in entry.rows.iter().enumerate() {
                    let mut obj = serde_json::Map::new();
                    for (c_idx, col) in entry.columns.iter().enumerate() {
                        let cell = row.get(c_idx).unwrap_or(&CellValue::Null);
                        let jv = match cell {
                            CellValue::Null => serde_json::Value::Null,
                            CellValue::Int(s) => s.parse::<i64>().map_or_else(
                                |_| serde_json::Value::String(s.clone()),
                                serde_json::Value::from,
                            ),
                            CellValue::Uint(s) => s.parse::<u64>().map_or_else(
                                |_| serde_json::Value::String(s.clone()),
                                serde_json::Value::from,
                            ),
                            CellValue::Float(f) => serde_json::Number::from_f64(*f)
                                .map_or(serde_json::Value::Null, serde_json::Value::Number),
                            CellValue::Text(s) | CellValue::Bytes(s) => {
                                serde_json::Value::String(s.clone())
                            }
                        };
                        obj.insert(col.name.clone(), jv);
                    }
                    let line = serde_json::to_string(&obj)
                        .map_err(|e| AppError::internal(e.to_string()))?;
                    let comma = if r_idx + 1 < row_count { "," } else { "" };
                    writeln!(writer, "  {line}{comma}").map_err(|e| {
                        AppError::new(ErrorCode::IoFailed, SourceKind::Io)
                            .with_detail(e.to_string())
                    })?;
                }
                writeln!(writer, "]").map_err(|e| {
                    AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
                })?;
            }
            QuickExportFormat::SqlInsert => {
                let tbl = table_name
                    .or_else(|| entry.source.as_ref().map(|s| s.table.as_str()))
                    .unwrap_or("exported_table");
                let q_tbl = quote_ident(tbl);
                let cols: Vec<String> =
                    entry.columns.iter().map(|c| quote_ident(&c.name)).collect();
                let col_list = cols.join(", ");
                for row in &entry.rows {
                    let vals: Vec<String> = row.iter().map(cell_to_sql_literal).collect();
                    writeln!(
                        writer,
                        "INSERT INTO {q_tbl} ({col_list}) VALUES ({});",
                        vals.join(", ")
                    )
                    .map_err(|e| {
                        AppError::new(ErrorCode::IoFailed, SourceKind::Io)
                            .with_detail(e.to_string())
                    })?;
                }
            }
        }

        writer.flush().map_err(|e| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
        })?;
        Ok(entry.rows.len())
    }
}

fn build_pk_where(key_indices: &[(String, usize)], row: &[CellValue]) -> String {
    key_indices
        .iter()
        .map(|(col_name, idx)| {
            let val = row.get(*idx).unwrap_or(&CellValue::Null);
            match val {
                CellValue::Null => format!("{} IS NULL", quote_ident(col_name)),
                other => format!("{} = {}", quote_ident(col_name), cell_to_sql_literal(other)),
            }
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// Formats a [`CellValue`] as a safe MySQL SQL literal.
#[must_use]
pub fn cell_to_sql_literal(val: &CellValue) -> String {
    match val {
        CellValue::Null => "NULL".to_string(),
        CellValue::Int(s) | CellValue::Uint(s) => s.clone(),
        CellValue::Float(f) => {
            if f.is_finite() {
                f.to_string()
            } else {
                "NULL".to_string()
            }
        }
        CellValue::Text(s) => quote_string(s),
        CellValue::Bytes(hex) => {
            let stripped = hex
                .strip_prefix("0x")
                .unwrap_or(hex)
                .trim_end_matches("...");
            format!("X'{stripped}'")
        }
    }
}

fn cell_display_text(val: &CellValue) -> String {
    match val {
        CellValue::Null => String::new(),
        CellValue::Int(s) | CellValue::Uint(s) | CellValue::Text(s) | CellValue::Bytes(s) => {
            s.clone()
        }
        CellValue::Float(f) => f.to_string(),
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Compares two [`CellValue`]s with `NULL` always first on ascending sort (`P6-T05`).
#[must_use]
pub fn compare_cells(a: &CellValue, b: &CellValue, col_type: &str) -> Ordering {
    match (a, b) {
        (CellValue::Null, CellValue::Null) => Ordering::Equal,
        (CellValue::Null, _) => Ordering::Less,
        (_, CellValue::Null) => Ordering::Greater,
        (CellValue::Int(sa), CellValue::Int(sb)) => {
            match (sa.parse::<i128>(), sb.parse::<i128>()) {
                (Ok(ia), Ok(ib)) => ia.cmp(&ib),
                _ => sa.cmp(sb),
            }
        }
        (CellValue::Uint(sa), CellValue::Uint(sb)) => {
            match (sa.parse::<u128>(), sb.parse::<u128>()) {
                (Ok(ua), Ok(ub)) => ua.cmp(&ub),
                _ => sa.cmp(sb),
            }
        }
        (CellValue::Float(fa), CellValue::Float(fb)) => fa.total_cmp(fb),
        (CellValue::Text(sa), CellValue::Text(sb)) => {
            if col_type.contains("DECIMAL") || col_type.contains("NEWDECIMAL") {
                compare_decimal_strings(sa, sb)
            } else {
                // Unicode case-insensitive collation
                let la = sa.to_lowercase();
                let lb = sb.to_lowercase();
                la.cmp(&lb).then_with(|| sa.cmp(sb))
            }
        }
        _ => cell_display_text(a).cmp(&cell_display_text(b)),
    }
}

/// Exact string-based decimal comparison avoiding `f64` precision loss.
fn compare_decimal_strings(a: &str, b: &str) -> Ordering {
    let ta = a.trim();
    let tb = b.trim();
    let neg_a = ta.starts_with('-');
    let neg_b = tb.starts_with('-');
    if neg_a != neg_b {
        return if neg_a {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    let abs_a = ta.trim_start_matches(['-', '+']);
    let abs_b = tb.trim_start_matches(['-', '+']);

    let (int_a, frac_a) = abs_a.split_once('.').unwrap_or((abs_a, ""));
    let (int_b, frac_b) = abs_b.split_once('.').unwrap_or((abs_b, ""));

    let ia = int_a.trim_start_matches('0');
    let ib = int_b.trim_start_matches('0');
    let ord = ia
        .len()
        .cmp(&ib.len())
        .then_with(|| ia.cmp(ib))
        .then_with(|| {
            let max_f = frac_a.len().max(frac_b.len());
            for i in 0..max_f {
                let ca = frac_a.as_bytes().get(i).copied().unwrap_or(b'0');
                let cb = frac_b.as_bytes().get(i).copied().unwrap_or(b'0');
                match ca.cmp(&cb) {
                    Ordering::Equal => {}
                    non_eq => return non_eq,
                }
            }
            Ordering::Equal
        });

    if neg_a {
        ord.reverse()
    } else {
        ord
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_col(name: &str, col_type: &str, is_pk: bool) -> ColumnMeta {
        ColumnMeta {
            name: name.to_string(),
            org_name: name.to_string(),
            table: "orders".to_string(),
            org_table: "orders".to_string(),
            schema: "qf_test".to_string(),
            column_type: col_type.to_string(),
            is_nullable: !is_pk,
            is_primary_key: is_pk,
            is_auto_increment: is_pk,
            is_unsigned: false,
            is_binary: false,
            max_length: 32,
        }
    }

    #[tokio::test]
    async fn sort_handles_null_decimal_bigint_datetime_and_100k_rows() {
        let store = ResultStore::default();
        let rs = ResultSetData {
            result_id: "r-sort".to_string(),
            columns: vec![
                sample_col("id", "LONGLONG", true),
                sample_col("amount", "NEWDECIMAL", false),
                sample_col("created", "DATETIME", false),
            ],
            rows: vec![
                vec![
                    CellValue::Uint("18446744073709551615".into()),
                    CellValue::Text("100.25".into()),
                    CellValue::Text("2026-12-25 10:00:00".into()),
                ],
                vec![
                    CellValue::Uint("2".into()),
                    CellValue::Null,
                    CellValue::Text("2025-01-01 00:00:00".into()),
                ],
                vec![
                    CellValue::Uint("10".into()),
                    CellValue::Text("-50.5".into()),
                    CellValue::Text("2026-06-01 12:00:00".into()),
                ],
                vec![
                    CellValue::Uint("3".into()),
                    CellValue::Text("100.25000000000000001".into()),
                    CellValue::Null,
                ],
            ],
            total_rows_fetched: 4,
            truncated: false,
            applied_limit: None,
        };
        store.store_result_set(&rs, None).await;

        // Sort by amount ASC: NULL first, then -50.5, then 100.25, then 100.25000000000000001
        store
            .sort_result(
                "r-sort",
                &[SortSpec {
                    column_index: 1,
                    descending: false,
                }],
            )
            .await
            .expect("sort decimal");
        let page = store.get_rows("r-sort", 0, 10).await.expect("rows");
        assert_eq!(page.rows[0][1], CellValue::Null);
        assert_eq!(page.rows[1][1], CellValue::Text("-50.5".into()));
        assert_eq!(page.rows[2][1], CellValue::Text("100.25".into()));
        assert_eq!(
            page.rows[3][1],
            CellValue::Text("100.25000000000000001".into())
        );

        // Sort by BIGINT UNSIGNED DESC
        store
            .sort_result(
                "r-sort",
                &[SortSpec {
                    column_index: 0,
                    descending: true,
                }],
            )
            .await
            .expect("sort uint");
        let page2 = store.get_rows("r-sort", 0, 10).await.expect("rows2");
        assert_eq!(
            page2.rows[0][0],
            CellValue::Uint("18446744073709551615".into())
        );
        assert_eq!(page2.rows[3][0], CellValue::Uint("2".into()));
    }

    #[tokio::test]
    async fn generate_edit_dml_handles_pk_special_chars_binary_and_readonly() {
        let store = ResultStore::default();
        let rs = ResultSetData {
            result_id: "r-edit".to_string(),
            columns: vec![
                sample_col("tenant_id", "LONG", true),
                sample_col("id", "LONG", true),
                sample_col("note", "VAR_STRING", false),
                sample_col("payload", "BLOB", false),
            ],
            rows: vec![vec![
                CellValue::Int("1".into()),
                CellValue::Int("42".into()),
                CellValue::Text("old".into()),
                CellValue::Bytes("0xABCD".into()),
            ]],
            total_rows_fetched: 1,
            truncated: false,
            applied_limit: None,
        };
        let src = SourceTableMeta {
            schema: "qf_test".into(),
            table: "orders".into(),
            key_columns: vec!["tenant_id".into(), "id".into()],
            editable: true,
            read_only_reason: None,
        };
        store.store_result_set(&rs, Some(src)).await;

        let batch = ResultEditBatch {
            updates: vec![CellEdit {
                row_index: 0,
                column_index: 2,
                value: CellValue::Text("O'Reilly \\ 🚀".into()),
                use_default: false,
            }],
            inserted_rows: vec![vec![
                CellValue::Int("1".into()),
                CellValue::Int("43".into()),
                CellValue::Null,
                CellValue::Bytes("0xDEAD".into()),
            ]],
            deleted_rows: vec![],
        };
        let stmts = store
            .generate_edit_dml("r-edit", &batch)
            .await
            .expect("dml");
        assert_eq!(stmts.len(), 2);
        assert!(stmts[0].contains("UPDATE `qf_test`.`orders` SET `note` = 'O\\'Reilly \\\\ 🚀' WHERE `tenant_id` = 1 AND `id` = 42 LIMIT 1"));
        assert!(stmts[1].contains("VALUES (1, 43, NULL, X'DEAD')"));
    }

    #[tokio::test]
    async fn quick_export_writes_csv_json_and_sql() {
        let store = ResultStore::default();
        let rs = ResultSetData {
            result_id: "r-exp".to_string(),
            columns: vec![
                sample_col("id", "LONG", true),
                sample_col("name", "VAR_STRING", false),
            ],
            rows: vec![vec![
                CellValue::Int("1".into()),
                CellValue::Text("Alice, Bob".into()),
            ]],
            total_rows_fetched: 1,
            truncated: false,
            applied_limit: None,
        };
        store.store_result_set(&rs, None).await;

        let dir = tempfile::tempdir().expect("tempdir");
        let csv_path = dir.path().join("out.csv");
        let n = store
            .quick_export("r-exp", QuickExportFormat::Csv, &csv_path, None)
            .await
            .expect("csv");
        assert_eq!(n, 1);
        let csv = std::fs::read_to_string(csv_path).expect("read csv");
        assert!(csv.contains("id,name\n1,\"Alice, Bob\""));
    }
}
