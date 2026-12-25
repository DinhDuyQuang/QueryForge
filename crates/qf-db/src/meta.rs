//! MySQL `information_schema` and `SHOW CREATE` metadata queries (`P4-T01`).

use crate::mysql::map_mysql_async_error;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row, Value};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_sql::ddl::{quote_ident, quote_qualified};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;
use ts_rs::TS;

/// System schemas hidden when `include_system` is false.
pub const SYSTEM_SCHEMAS: &[&str] = &["mysql", "sys", "performance_schema", "information_schema"];

/// Database object kind for `SHOW CREATE` and Navigator menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ObjectKind {
    Schema,
    Table,
    View,
    Procedure,
    Function,
    Trigger,
    Event,
}

/// Schema summary from `information_schema.SCHEMATA`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaInfo {
    pub name: String,
    pub charset: String,
    pub collation: String,
    pub is_system: bool,
}

/// Base table summary from `information_schema.TABLES`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TableInfo {
    pub schema: String,
    pub name: String,
    pub engine: Option<String>,
    pub estimated_rows: Option<u64>,
    pub data_length: Option<u64>,
    pub index_length: Option<u64>,
    pub comment: Option<String>,
    pub create_time: Option<String>,
    pub collation: Option<String>,
}

/// View summary from `information_schema.VIEWS` / `TABLES`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ViewInfo {
    pub schema: String,
    pub name: String,
    pub definer: Option<String>,
    pub security_type: Option<String>,
    pub is_updatable: bool,
}

/// Stored procedure or function summary from `information_schema.ROUTINES`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoutineInfo {
    pub schema: String,
    pub name: String,
    pub routine_type: String,
    pub data_type: Option<String>,
    pub definer: Option<String>,
    pub is_deterministic: bool,
    pub comment: Option<String>,
}

/// Trigger summary from `information_schema.TRIGGERS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TriggerInfo {
    pub schema: String,
    pub name: String,
    pub table_name: String,
    pub timing: String,
    pub event: String,
    pub statement: String,
}

/// Scheduled event summary from `information_schema.EVENTS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EventInfo {
    pub schema: String,
    pub name: String,
    pub status: String,
    pub event_type: String,
}

/// Column metadata from `information_schema.COLUMNS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnInfo {
    pub schema: String,
    pub table: String,
    pub name: String,
    pub ordinal_position: u32,
    pub column_type: String,
    pub nullable: bool,
    pub column_key: String,
    pub default_expr: Option<String>,
    pub extra: String,
    pub generation_expression: Option<String>,
    pub comment: String,
    pub charset: Option<String>,
    pub collation: Option<String>,
}

/// Single column entry inside an [`IndexInfo`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndexColInfo {
    pub column: String,
    pub seq_in_index: u32,
    pub sub_part: Option<u32>,
    pub collation: Option<String>,
}

/// Table index grouped from `information_schema.STATISTICS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndexInfo {
    pub schema: String,
    pub table: String,
    pub name: String,
    pub non_unique: bool,
    pub index_type: String,
    pub visible: bool,
    pub comment: String,
    pub columns: Vec<IndexColInfo>,
}

/// Foreign key grouped from `KEY_COLUMN_USAGE` + `REFERENTIAL_CONSTRAINTS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ForeignKeyInfo {
    pub schema: String,
    pub table: String,
    pub name: String,
    pub columns: Vec<String>,
    pub ref_schema: String,
    pub ref_table: String,
    pub ref_columns: Vec<String>,
    pub update_rule: String,
    pub delete_rule: String,
}

/// Lightweight `(table, column, column_type, column_key)` entry for SQL autocomplete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BulkColumnEntry {
    pub table_name: String,
    pub column_name: String,
    pub column_type: String,
    pub column_key: String,
}

/// Result of executing a single DDL statement inside `Review SQL`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DdlStepResult {
    pub index: usize,
    pub sql: String,
    pub success: bool,
    pub duration_ms: u64,
    pub error: Option<AppError>,
}

/// Aggregate report returned by `ddl_execute_script`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DdlExecReport {
    pub success: bool,
    pub results: Vec<DdlStepResult>,
}

fn val_to_opt_string(val: Value) -> Option<String> {
    match val {
        Value::NULL => None,
        Value::Bytes(b) => Some(String::from_utf8_lossy(&b).into_owned()),
        Value::Int(i) => Some(i.to_string()),
        Value::UInt(u) => Some(u.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Double(d) => Some(d.to_string()),
        Value::Date(y, m, d, h, min, s, _) => {
            Some(format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"))
        }
        Value::Time(neg, d, h, m, s, _) => {
            let sign = if neg { "-" } else { "" };
            Some(format!("{sign}{d} {h:02}:{m:02}:{s:02}"))
        }
    }
}

pub(crate) fn row_opt_str(row: &Row, idx: usize) -> Option<String> {
    row.get_opt::<Value, _>(idx)
        .and_then(Result::ok)
        .and_then(val_to_opt_string)
}

pub(crate) fn row_str(row: &Row, idx: usize) -> String {
    row_opt_str(row, idx).unwrap_or_default()
}

pub(crate) fn row_opt_u64(row: &Row, idx: usize) -> Option<u64> {
    match row.get_opt::<Value, _>(idx).and_then(Result::ok)? {
        Value::UInt(u) => Some(u),
        Value::Int(i) => u64::try_from(i).ok(),
        Value::Bytes(b) => String::from_utf8_lossy(&b).trim().parse::<u64>().ok(),
        _ => None,
    }
}

/// Lists schemas from `information_schema.SCHEMATA`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_schemas(
    conn: &mut Conn,
    include_system: bool,
) -> Result<Vec<SchemaInfo>, AppError> {
    let rows: Vec<Row> = conn
        .query(
            "SELECT SCHEMA_NAME, DEFAULT_CHARACTER_SET_NAME, DEFAULT_COLLATION_NAME \
             FROM information_schema.SCHEMATA ORDER BY SCHEMA_NAME ASC",
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let name = row_str(&row, 0);
        let is_system = SYSTEM_SCHEMAS.iter().any(|s| s.eq_ignore_ascii_case(&name));
        if !include_system && is_system {
            continue;
        }
        out.push(SchemaInfo {
            name,
            charset: row_str(&row, 1),
            collation: row_str(&row, 2),
            is_system,
        });
    }
    Ok(out)
}

/// Lists base tables in `schema`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_tables(conn: &mut Conn, schema: &str) -> Result<Vec<TableInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT TABLE_NAME, ENGINE, TABLE_ROWS, DATA_LENGTH, INDEX_LENGTH, \
             TABLE_COMMENT, CREATE_TIME, TABLE_COLLATION \
             FROM information_schema.TABLES \
             WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE' \
             ORDER BY TABLE_NAME ASC",
            (schema,),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| TableInfo {
            schema: schema.to_string(),
            name: row_str(&row, 0),
            engine: row_opt_str(&row, 1),
            estimated_rows: row_opt_u64(&row, 2),
            data_length: row_opt_u64(&row, 3),
            index_length: row_opt_u64(&row, 4),
            comment: row_opt_str(&row, 5).filter(|s| !s.is_empty()),
            create_time: row_opt_str(&row, 6),
            collation: row_opt_str(&row, 7),
        })
        .collect())
}

/// Lists views in `schema`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_views(conn: &mut Conn, schema: &str) -> Result<Vec<ViewInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT TABLE_NAME, DEFINER, SECURITY_TYPE, IS_UPDATABLE \
             FROM information_schema.VIEWS \
             WHERE TABLE_SCHEMA = ? \
             ORDER BY TABLE_NAME ASC",
            (schema,),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| ViewInfo {
            schema: schema.to_string(),
            name: row_str(&row, 0),
            definer: row_opt_str(&row, 1),
            security_type: row_opt_str(&row, 2),
            is_updatable: row_str(&row, 3).eq_ignore_ascii_case("YES"),
        })
        .collect())
}

/// Lists stored procedures and functions in `schema`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_routines(conn: &mut Conn, schema: &str) -> Result<Vec<RoutineInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT ROUTINE_NAME, ROUTINE_TYPE, DATA_TYPE, DEFINER, IS_DETERMINISTIC, ROUTINE_COMMENT \
             FROM information_schema.ROUTINES \
             WHERE ROUTINE_SCHEMA = ? \
             ORDER BY ROUTINE_TYPE ASC, ROUTINE_NAME ASC",
            (schema,),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| RoutineInfo {
            schema: schema.to_string(),
            name: row_str(&row, 0),
            routine_type: row_str(&row, 1),
            data_type: row_opt_str(&row, 2).filter(|s| !s.is_empty()),
            definer: row_opt_str(&row, 3),
            is_deterministic: row_str(&row, 4).eq_ignore_ascii_case("YES"),
            comment: row_opt_str(&row, 5).filter(|s| !s.is_empty()),
        })
        .collect())
}

/// Lists triggers in `schema` (optionally filtered to `table`).
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_triggers(
    conn: &mut Conn,
    schema: &str,
    table: Option<&str>,
) -> Result<Vec<TriggerInfo>, AppError> {
    let rows: Vec<Row> = if let Some(tbl) = table {
        conn.exec(
            "SELECT TRIGGER_NAME, EVENT_OBJECT_TABLE, ACTION_TIMING, EVENT_MANIPULATION, ACTION_STATEMENT \
             FROM information_schema.TRIGGERS \
             WHERE TRIGGER_SCHEMA = ? AND EVENT_OBJECT_TABLE = ? \
             ORDER BY TRIGGER_NAME ASC",
            (schema, tbl),
        )
        .await
    } else {
        conn.exec(
            "SELECT TRIGGER_NAME, EVENT_OBJECT_TABLE, ACTION_TIMING, EVENT_MANIPULATION, ACTION_STATEMENT \
             FROM information_schema.TRIGGERS \
             WHERE TRIGGER_SCHEMA = ? \
             ORDER BY TRIGGER_NAME ASC",
            (schema,),
        )
        .await
    }
    .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| TriggerInfo {
            schema: schema.to_string(),
            name: row_str(&row, 0),
            table_name: row_str(&row, 1),
            timing: row_str(&row, 2),
            event: row_str(&row, 3),
            statement: row_str(&row, 4),
        })
        .collect())
}

/// Lists scheduled events in `schema`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_events(conn: &mut Conn, schema: &str) -> Result<Vec<EventInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT EVENT_NAME, STATUS, EVENT_TYPE \
             FROM information_schema.EVENTS \
             WHERE EVENT_SCHEMA = ? \
             ORDER BY EVENT_NAME ASC",
            (schema,),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| EventInfo {
            schema: schema.to_string(),
            name: row_str(&row, 0),
            status: row_str(&row, 1),
            event_type: row_str(&row, 2),
        })
        .collect())
}

/// Lists columns of `schema.table` ordered by `ORDINAL_POSITION`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_columns(
    conn: &mut Conn,
    schema: &str,
    table: &str,
) -> Result<Vec<ColumnInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT COLUMN_NAME, ORDINAL_POSITION, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, \
             COLUMN_DEFAULT, EXTRA, GENERATION_EXPRESSION, COLUMN_COMMENT, \
             CHARACTER_SET_NAME, COLLATION_NAME \
             FROM information_schema.COLUMNS \
             WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
             ORDER BY ORDINAL_POSITION ASC",
            (schema, table),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| ColumnInfo {
            schema: schema.to_string(),
            table: table.to_string(),
            name: row_str(&row, 0),
            ordinal_position: u32::try_from(row_opt_u64(&row, 1).unwrap_or(0)).unwrap_or(0),
            column_type: row_str(&row, 2),
            nullable: row_str(&row, 3).eq_ignore_ascii_case("YES"),
            column_key: row_str(&row, 4),
            default_expr: row_opt_str(&row, 5),
            extra: row_str(&row, 6),
            generation_expression: row_opt_str(&row, 7).filter(|s| !s.is_empty()),
            comment: row_str(&row, 8),
            charset: row_opt_str(&row, 9),
            collation: row_opt_str(&row, 10),
        })
        .collect())
}

/// Lists indexes of `schema.table` grouped from `information_schema.STATISTICS`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_indexes(
    conn: &mut Conn,
    schema: &str,
    table: &str,
) -> Result<Vec<IndexInfo>, AppError> {
    // Query without IS_VISIBLE first if MariaDB/older server; try with IS_VISIBLE on MySQL 8+
    let res = conn
        .exec(
            "SELECT INDEX_NAME, NON_UNIQUE, INDEX_TYPE, IS_VISIBLE, INDEX_COMMENT, \
             COLUMN_NAME, SEQ_IN_INDEX, SUB_PART, COLLATION \
             FROM information_schema.STATISTICS \
             WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
             ORDER BY INDEX_NAME ASC, SEQ_IN_INDEX ASC",
            (schema, table),
        )
        .await;

    let rows: Vec<Row> = match res {
        Ok(r) => r,
        Err(_) => conn
            .exec(
                "SELECT INDEX_NAME, NON_UNIQUE, INDEX_TYPE, 'YES' AS IS_VISIBLE, INDEX_COMMENT, \
                 COLUMN_NAME, SEQ_IN_INDEX, SUB_PART, COLLATION \
                 FROM information_schema.STATISTICS \
                 WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
                 ORDER BY INDEX_NAME ASC, SEQ_IN_INDEX ASC",
                (schema, table),
            )
            .await
            .map_err(|e| map_mysql_async_error(&e))?,
    };

    let mut grouped: BTreeMap<String, IndexInfo> = BTreeMap::new();
    for row in rows {
        let idx_name = row_str(&row, 0);
        let entry = grouped
            .entry(idx_name.clone())
            .or_insert_with(|| IndexInfo {
                schema: schema.to_string(),
                table: table.to_string(),
                name: idx_name,
                non_unique: row_opt_u64(&row, 1).unwrap_or(1) != 0,
                index_type: row_str(&row, 2),
                visible: !row_str(&row, 3).eq_ignore_ascii_case("NO"),
                comment: row_str(&row, 4),
                columns: Vec::new(),
            });
        entry.columns.push(IndexColInfo {
            column: row_str(&row, 5),
            seq_in_index: u32::try_from(row_opt_u64(&row, 6).unwrap_or(1)).unwrap_or(1),
            sub_part: row_opt_u64(&row, 7).and_then(|v| u32::try_from(v).ok()),
            collation: row_opt_str(&row, 8),
        });
    }

    Ok(grouped.into_values().collect())
}

/// Lists foreign keys of `schema.table`.
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_foreign_keys(
    conn: &mut Conn,
    schema: &str,
    table: &str,
) -> Result<Vec<ForeignKeyInfo>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT kcu.CONSTRAINT_NAME, kcu.COLUMN_NAME, kcu.REFERENCED_TABLE_SCHEMA, \
             kcu.REFERENCED_TABLE_NAME, kcu.REFERENCED_COLUMN_NAME, \
             rc.UPDATE_RULE, rc.DELETE_RULE \
             FROM information_schema.KEY_COLUMN_USAGE kcu \
             JOIN information_schema.REFERENTIAL_CONSTRAINTS rc \
               ON rc.CONSTRAINT_SCHEMA = kcu.CONSTRAINT_SCHEMA \
              AND rc.CONSTRAINT_NAME = kcu.CONSTRAINT_NAME \
              AND rc.TABLE_NAME = kcu.TABLE_NAME \
             WHERE kcu.TABLE_SCHEMA = ? AND kcu.TABLE_NAME = ? \
               AND kcu.REFERENCED_TABLE_NAME IS NOT NULL \
             ORDER BY kcu.CONSTRAINT_NAME ASC, kcu.ORDINAL_POSITION ASC",
            (schema, table),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut grouped: BTreeMap<String, ForeignKeyInfo> = BTreeMap::new();
    for row in rows {
        let fk_name = row_str(&row, 0);
        let entry = grouped
            .entry(fk_name.clone())
            .or_insert_with(|| ForeignKeyInfo {
                schema: schema.to_string(),
                table: table.to_string(),
                name: fk_name,
                columns: Vec::new(),
                ref_schema: row_str(&row, 2),
                ref_table: row_str(&row, 3),
                ref_columns: Vec::new(),
                update_rule: row_str(&row, 5),
                delete_rule: row_str(&row, 6),
            });
        entry.columns.push(row_str(&row, 1));
        entry.ref_columns.push(row_str(&row, 4));
    }

    Ok(grouped.into_values().collect())
}

/// Fetches all columns for an entire `schema` in a single query (for SQL autocomplete).
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn query_columns_bulk(
    conn: &mut Conn,
    schema: &str,
) -> Result<Vec<BulkColumnEntry>, AppError> {
    let rows: Vec<Row> = conn
        .exec(
            "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, COLUMN_KEY \
             FROM information_schema.COLUMNS \
             WHERE TABLE_SCHEMA = ? \
             ORDER BY TABLE_NAME ASC, ORDINAL_POSITION ASC",
            (schema,),
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    Ok(rows
        .into_iter()
        .map(|row| BulkColumnEntry {
            table_name: row_str(&row, 0),
            column_name: row_str(&row, 1),
            column_type: row_str(&row, 2),
            column_key: row_str(&row, 3),
        })
        .collect())
}

/// Executes `SHOW CREATE <KIND> \`schema\`.\`name\`` and returns the DDL string.
///
/// # Errors
/// Returns [`AppError`] on unsupported kind or query failure.
pub async fn query_show_create(
    conn: &mut Conn,
    kind: ObjectKind,
    schema: &str,
    name: &str,
) -> Result<String, AppError> {
    let (sql, ddl_col_idx) = match kind {
        ObjectKind::Schema => (
            format!("SHOW CREATE DATABASE {}", quote_ident(name)),
            1usize,
        ),
        ObjectKind::Table => (
            format!("SHOW CREATE TABLE {}", quote_qualified(schema, name)),
            1,
        ),
        ObjectKind::View => (
            format!("SHOW CREATE VIEW {}", quote_qualified(schema, name)),
            1,
        ),
        ObjectKind::Procedure => (
            format!("SHOW CREATE PROCEDURE {}", quote_qualified(schema, name)),
            2,
        ),
        ObjectKind::Function => (
            format!("SHOW CREATE FUNCTION {}", quote_qualified(schema, name)),
            2,
        ),
        ObjectKind::Trigger => (
            format!("SHOW CREATE TRIGGER {}", quote_qualified(schema, name)),
            2,
        ),
        ObjectKind::Event => (
            format!("SHOW CREATE EVENT {}", quote_qualified(schema, name)),
            3,
        ),
    };

    let row: Option<Row> = conn
        .query_first(sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;
    let Some(row) = row else {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Sql)
            .with_detail(format!("Object {schema}.{name} not found")));
    };

    let ddl = row_str(&row, ddl_col_idx);
    if ddl.is_empty() {
        return Err(
            AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(
                "SHOW CREATE returned empty DDL (insufficient privileges or missing body)",
            ),
        );
    }
    Ok(ddl)
}

/// Executes a sequence of DDL statements on `conn`, stopping on the first error
/// and recording per-statement timing and error details.
pub async fn run_ddl_statements(conn: &mut Conn, statements: &[String]) -> DdlExecReport {
    let mut results = Vec::with_capacity(statements.len());
    for (idx, sql) in statements.iter().enumerate() {
        let t0 = Instant::now();
        match conn.query_drop(sql.as_str()).await {
            Ok(()) => {
                results.push(DdlStepResult {
                    index: idx,
                    sql: sql.clone(),
                    success: true,
                    duration_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
                    error: None,
                });
            }
            Err(e) => {
                results.push(DdlStepResult {
                    index: idx,
                    sql: sql.clone(),
                    success: false,
                    duration_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
                    error: Some(map_mysql_async_error(&e)),
                });
                return DdlExecReport {
                    success: false,
                    results,
                };
            }
        }
    }

    DdlExecReport {
        success: true,
        results,
    }
}
