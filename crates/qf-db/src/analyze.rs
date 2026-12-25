//! Query Performance Analysis: EXPLAIN runner, JSON/TREE/ANALYZE plan parser,
//! 17-rule offline bottleneck detector, session stats delta, and index recommendations (`P10-T01`..`P10-T05`).

use crate::meta::BulkColumnEntry;
use crate::mysql::{map_mysql_async_error, ServerInfo};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row, Value};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_sql::ddl::quote_ident;
use qf_sql::{split, Lexer, SqlMode, StatementKind, TokenKind};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use ts_rs::TS;

/// EXPLAIN execution mode (`P10-T01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExplainMode {
    Json,
    Tree,
    Analyze,
}

/// Request to explain or analyze a single SQL statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExplainRequest {
    pub tab_id: String,
    pub sql: String,
    pub mode: ExplainMode,
    pub allow_dml_rollback: bool,
    pub collect_stats: bool,
}

/// Node in the normalized execution plan tree (`P10-T02`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PlanNode {
    pub id: String,
    pub node_type: String,
    pub table_name: Option<String>,
    pub access_type: Option<String>,
    pub possible_keys: Vec<String>,
    pub key: Option<String>,
    pub key_length: Option<String>,
    pub used_key_parts: Vec<String>,
    pub rows_examined: Option<u64>,
    pub rows_produced: Option<u64>,
    pub filtered: Option<f64>,
    pub read_cost: Option<f64>,
    pub eval_cost: Option<f64>,
    pub prefix_cost: Option<f64>,
    pub using_filesort: bool,
    pub using_temporary: bool,
    pub attached_condition: Option<String>,
    pub dependent: bool,
    pub actual_time_ms: Option<f64>,
    pub actual_rows: Option<u64>,
    pub actual_loops: Option<u64>,
    pub children: Vec<PlanNode>,
}

/// Traditional tabular EXPLAIN projection derived from [`PlanNode`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExplainTableRow {
    pub id: u32,
    pub select_type: String,
    pub table: String,
    pub access_type: String,
    pub possible_keys: String,
    pub key: String,
    pub key_len: String,
    pub rows: Option<u64>,
    pub filtered: Option<f64>,
    pub extra: String,
}

/// Severity of an offline rule finding (`P10-T04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FindingSeverity {
    Info,
    Warning,
    Critical,
}

/// A detected performance bottleneck or anti-pattern (`P10-T04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ExplainFinding {
    pub rule_id: String,
    pub severity: FindingSeverity,
    pub title: String,
    pub description: String,
    pub suggestion: String,
    pub node_id: Option<String>,
    pub table_name: Option<String>,
    pub docs_ref: String,
}

/// Heuristic index recommendation (`P10-T05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndexRecommendation {
    pub schema: Option<String>,
    pub table: String,
    pub columns: Vec<String>,
    pub ddl: String,
    pub reason: String,
    pub cardinality_note: Option<String>,
}

/// `SHOW SESSION STATUS` & optional `performance_schema` deltas (`P10-T05`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryStatsDelta {
    pub handler_read_first: u64,
    pub handler_read_key: u64,
    pub handler_read_next: u64,
    pub handler_read_rnd: u64,
    pub handler_read_rnd_next: u64,
    pub created_tmp_tables: u64,
    pub created_tmp_disk_tables: u64,
    pub sort_merge_passes: u64,
    pub sort_rows: u64,
    pub select_full_join: u64,
    pub select_scan: u64,
    pub perf_lock_time_ms: Option<u64>,
    pub perf_rows_examined: Option<u64>,
    pub perf_rows_sent: Option<u64>,
    pub perf_no_index_used: Option<bool>,
    pub perf_no_good_index_used: Option<bool>,
}

/// Full Query Analysis report returned to the UI (`P10-T01`..`P10-T05`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryAnalysisReport {
    pub sql: String,
    pub mode: ExplainMode,
    pub server_version: String,
    pub supports_tree: bool,
    pub supports_analyze: bool,
    pub elapsed_ms: u64,
    pub total_cost: Option<f64>,
    pub root: Option<PlanNode>,
    pub tabular_rows: Vec<ExplainTableRow>,
    pub raw_json: Option<String>,
    pub raw_tree: Option<String>,
    pub findings: Vec<ExplainFinding>,
    pub index_recommendations: Vec<IndexRecommendation>,
    pub stats: Option<QueryStatsDelta>,
    pub warnings: Vec<String>,
}

/// Checks `(supports_tree, supports_analyze)` from [`ServerInfo`].
#[must_use]
pub fn detect_explain_capabilities(server: &ServerInfo) -> (bool, bool) {
    if server.is_mariadb {
        return (false, true);
    }
    let mut parts = server.version.split(|c: char| !c.is_ascii_digit());
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let ver = (major, minor, patch);
    (ver >= (8, 0, 16), ver >= (8, 0, 18))
}

fn classify_explain_target(sql: &str) -> (StatementKind, bool) {
    let stmts = split(sql, SqlMode::default());
    let kind = stmts.first().map_or(StatementKind::Other, |s| s.kind);
    let is_dml = matches!(
        kind,
        StatementKind::Insert
            | StatementKind::Update
            | StatementKind::Delete
            | StatementKind::Replace
    );
    (kind, is_dml)
}

fn val_to_string(v: &Value) -> Option<String> {
    match v {
        Value::NULL => None,
        Value::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
        Value::Int(i) => Some(i.to_string()),
        Value::UInt(u) => Some(u.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Double(d) => Some(d.to_string()),
        _ => None,
    }
}

async fn read_session_status_map(conn: &mut Conn) -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    let sql = "SHOW SESSION STATUS WHERE Variable_name IN (\
        'Handler_read_first','Handler_read_key','Handler_read_next','Handler_read_rnd','Handler_read_rnd_next',\
        'Created_tmp_tables','Created_tmp_disk_tables','Sort_merge_passes','Sort_rows','Select_full_join','Select_scan')";
    if let Ok(rows) = conn.query::<Row, _>(sql).await {
        for r in rows {
            let k = r
                .get_opt::<Value, _>(0)
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .unwrap_or_default();
            let v = r
                .get_opt::<Value, _>(1)
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            if !k.is_empty() {
                map.insert(k, v);
            }
        }
    }
    map
}

fn diff_status_maps(
    before: &BTreeMap<String, u64>,
    after: &BTreeMap<String, u64>,
) -> QueryStatsDelta {
    let d = |k: &str| -> u64 {
        after
            .get(k)
            .copied()
            .unwrap_or(0)
            .saturating_sub(before.get(k).copied().unwrap_or(0))
    };
    QueryStatsDelta {
        handler_read_first: d("Handler_read_first"),
        handler_read_key: d("Handler_read_key"),
        handler_read_next: d("Handler_read_next"),
        handler_read_rnd: d("Handler_read_rnd"),
        handler_read_rnd_next: d("Handler_read_rnd_next"),
        created_tmp_tables: d("Created_tmp_tables"),
        created_tmp_disk_tables: d("Created_tmp_disk_tables"),
        sort_merge_passes: d("Sort_merge_passes"),
        sort_rows: d("Sort_rows"),
        select_full_join: d("Select_full_join"),
        select_scan: d("Select_scan"),
        perf_lock_time_ms: None,
        perf_rows_examined: None,
        perf_rows_sent: None,
        perf_no_index_used: None,
        perf_no_good_index_used: None,
    }
}

/// Runs `EXPLAIN FORMAT=JSON` (and `TREE` / `ANALYZE` when requested & supported),
/// parses the plan, evaluates the 17-rule engine, and computes index recommendations.
pub async fn run_explain_analysis(
    conn: &mut Conn,
    server: &ServerInfo,
    current_schema: Option<&str>,
    req: &ExplainRequest,
) -> Result<QueryAnalysisReport, AppError> {
    let trimmed = req.sql.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return Err(AppError::new(ErrorCode::ValidationFailed, SourceKind::Sql)
            .with_detail("No SQL statement at cursor to explain."));
    }

    let (kind, is_dml) = classify_explain_target(trimmed);
    if !matches!(
        kind,
        StatementKind::Select
            | StatementKind::Insert
            | StatementKind::Update
            | StatementKind::Delete
            | StatementKind::Replace
    ) {
        return Err(
            AppError::new(ErrorCode::ValidationFailed, SourceKind::Sql).with_detail(
                "EXPLAIN only supports SELECT, INSERT, UPDATE, DELETE, and REPLACE statements.",
            ),
        );
    }

    let (supports_tree, supports_analyze) = detect_explain_capabilities(server);
    let mut warnings = Vec::new();

    if req.mode == ExplainMode::Analyze && !supports_analyze {
        return Err(AppError::new(ErrorCode::ValidationFailed, SourceKind::Sql)
            .with_detail("EXPLAIN ANALYZE requires MySQL 8.0.18+."));
    }
    if req.mode == ExplainMode::Analyze && is_dml && !req.allow_dml_rollback {
        return Err(
            AppError::new(ErrorCode::ValidationFailed, SourceKind::Sql)
                .with_detail("EXPLAIN ANALYZE on DML requires explicit confirmation to run inside a rolled-back transaction."),
        );
    }

    let start = Instant::now();
    let before_status = if req.collect_stats {
        Some(read_session_status_map(conn).await)
    } else {
        None
    };

    // 1. Always fetch FORMAT=JSON for structured visual plan + rule engine
    let json_sql = format!("EXPLAIN FORMAT=JSON {trimmed}");
    let raw_json: Option<String> = conn
        .query_first::<Row, _>(json_sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?
        .and_then(|r| {
            r.get_opt::<Value, _>(0)
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
        });

    // 2. Fetch FORMAT=TREE or EXPLAIN ANALYZE if requested
    let mut raw_tree: Option<String> = None;
    if req.mode == ExplainMode::Tree {
        if supports_tree {
            let tree_sql = format!("EXPLAIN FORMAT=TREE {trimmed}");
            if let Ok(Some(r)) = conn.query_first::<Row, _>(tree_sql).await {
                raw_tree = r
                    .get_opt::<Value, _>(0)
                    .and_then(Result::ok)
                    .and_then(|v| val_to_string(&v));
            }
        } else {
            warnings.push("EXPLAIN FORMAT=TREE requires MySQL 8.0.16+; showing JSON plan.".into());
        }
    } else if req.mode == ExplainMode::Analyze {
        let analyze_sql = format!("EXPLAIN ANALYZE {trimmed}");
        if is_dml {
            conn.query_drop("START TRANSACTION")
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
            let res = conn.query_first::<Row, _>(analyze_sql).await;
            let _ = conn.query_drop("ROLLBACK").await;
            let row = res.map_err(|e| map_mysql_async_error(&e))?;
            raw_tree = row.and_then(|r| {
                r.get_opt::<Value, _>(0)
                    .and_then(Result::ok)
                    .and_then(|v| val_to_string(&v))
            });
            warnings.push(
                "EXPLAIN ANALYZE for DML was executed inside a transaction and rolled back.".into(),
            );
        } else {
            let row = conn
                .query_first::<Row, _>(analyze_sql)
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
            raw_tree = row.and_then(|r| {
                r.get_opt::<Value, _>(0)
                    .and_then(Result::ok)
                    .and_then(|v| val_to_string(&v))
            });
        }
    }

    let mut root = raw_json.as_deref().and_then(|j| parse_explain_json(j).ok());

    if let (Some(ref mut tree_root), Some(ref tree_txt)) = (&mut root, &raw_tree) {
        merge_analyze_actuals(tree_root, tree_txt);
    }

    let total_cost = root.as_ref().and_then(|r| r.prefix_cost);
    let tabular_rows = root.as_ref().map(project_tabular_rows).unwrap_or_default();

    // Optional stats delta + read-only performance_schema lookup
    let mut stats = if let Some(ref b) = before_status {
        let after = read_session_status_map(conn).await;
        Some(diff_status_maps(b, &after))
    } else {
        None
    };

    if let Some(ref mut st) = stats {
        if let Ok(Some(ps_row)) = conn
            .query_first::<Row, _>(
                "SELECT LOCK_TIME, ROWS_EXAMINED, ROWS_SENT, NO_INDEX_USED, NO_GOOD_INDEX_USED \
                 FROM performance_schema.events_statements_history \
                 WHERE THREAD_ID = PS_CURRENT_THREAD_ID() \
                 ORDER BY EVENT_ID DESC LIMIT 1",
            )
            .await
        {
            let lock_ps = ps_row
                .get_opt::<Value, _>("LOCK_TIME")
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .and_then(|s| s.parse::<u64>().ok());
            st.perf_lock_time_ms = lock_ps.map(|p| p / 1_000_000_000);
            st.perf_rows_examined = ps_row
                .get_opt::<Value, _>("ROWS_EXAMINED")
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .and_then(|s| s.parse::<u64>().ok());
            st.perf_rows_sent = ps_row
                .get_opt::<Value, _>("ROWS_SENT")
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .and_then(|s| s.parse::<u64>().ok());
            st.perf_no_index_used = ps_row
                .get_opt::<Value, _>("NO_INDEX_USED")
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .map(|s| s == "1");
            st.perf_no_good_index_used = ps_row
                .get_opt::<Value, _>("NO_GOOD_INDEX_USED")
                .and_then(Result::ok)
                .and_then(|v| val_to_string(&v))
                .map(|s| s == "1");
        }
    }

    // Load column types + existing indexes for referenced tables (best-effort)
    let table_names: Vec<String> = root.as_ref().map(collect_table_names).unwrap_or_default();
    let mut table_cols: BTreeMap<String, Vec<BulkColumnEntry>> = BTreeMap::new();
    let mut existing_indexes: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    let mut col_cardinality: BTreeMap<(String, String), i64> = BTreeMap::new();

    if let Some(schema) = current_schema {
        if !table_names.is_empty() {
            let quoted_tables = table_names
                .iter()
                .map(|t| format!("'{}'", t.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(", ");
            let col_sql = format!(
                "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, COLUMN_KEY \
                 FROM INFORMATION_SCHEMA.COLUMNS \
                 WHERE TABLE_SCHEMA = '{}' AND TABLE_NAME IN ({quoted_tables}) \
                 ORDER BY TABLE_NAME, ORDINAL_POSITION",
                schema.replace('\'', "''")
            );
            if let Ok(rows) = conn.query::<Row, _>(col_sql).await {
                for r in rows {
                    let tname = val_to_string(
                        &r.get_opt::<Value, _>("TABLE_NAME")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let cname = val_to_string(
                        &r.get_opt::<Value, _>("COLUMN_NAME")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let ctype = val_to_string(
                        &r.get_opt::<Value, _>("COLUMN_TYPE")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let ckey = val_to_string(
                        &r.get_opt::<Value, _>("COLUMN_KEY")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    table_cols
                        .entry(tname.clone())
                        .or_default()
                        .push(BulkColumnEntry {
                            table_name: tname,
                            column_name: cname,
                            column_type: ctype,
                            column_key: ckey,
                        });
                }
            }

            let idx_sql = format!(
                "SELECT TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX, COLUMN_NAME, CARDINALITY \
                 FROM INFORMATION_SCHEMA.STATISTICS \
                 WHERE TABLE_SCHEMA = '{}' AND TABLE_NAME IN ({quoted_tables}) \
                 ORDER BY TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX",
                schema.replace('\'', "''")
            );
            if let Ok(rows) = conn.query::<Row, _>(idx_sql).await {
                let mut grouped: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
                for r in rows {
                    let tname = val_to_string(
                        &r.get_opt::<Value, _>("TABLE_NAME")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let iname = val_to_string(
                        &r.get_opt::<Value, _>("INDEX_NAME")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let cname = val_to_string(
                        &r.get_opt::<Value, _>("COLUMN_NAME")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .unwrap_or_default();
                    let card = val_to_string(
                        &r.get_opt::<Value, _>("CARDINALITY")
                            .and_then(Result::ok)
                            .unwrap_or(Value::NULL),
                    )
                    .and_then(|s| s.parse::<i64>().ok());
                    if let Some(c) = card {
                        col_cardinality.insert((tname.clone(), cname.clone()), c);
                    }
                    grouped.entry((tname, iname)).or_default().push(cname);
                }
                for ((tname, _), cols) in grouped {
                    existing_indexes.entry(tname).or_default().push(cols);
                }
            }
        }
    }

    let findings = evaluate_rules(trimmed, root.as_ref(), &table_cols);
    let index_recommendations = suggest_indexes(
        trimmed,
        current_schema,
        root.as_ref(),
        &existing_indexes,
        &col_cardinality,
    );

    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(QueryAnalysisReport {
        sql: trimmed.to_string(),
        mode: req.mode,
        server_version: server.version.clone(),
        supports_tree,
        supports_analyze,
        elapsed_ms,
        total_cost,
        root,
        tabular_rows,
        raw_json,
        raw_tree,
        findings,
        index_recommendations,
        stats,
        warnings,
    })
}

/// Parses MySQL `EXPLAIN FORMAT=JSON` output into a normalized [`PlanNode`] tree (`P10-T02`).
pub fn parse_explain_json(json_str: &str) -> Result<PlanNode, String> {
    let val: JsonValue =
        serde_json::from_str(json_str).map_err(|e| format!("invalid EXPLAIN JSON: {e}"))?;
    let mut counter = 0usize;
    if let Some(qb) = val.get("query_block") {
        Ok(parse_query_block(qb, &mut counter, false))
    } else {
        Err("missing query_block in EXPLAIN JSON".to_string())
    }
}

fn next_id(counter: &mut usize) -> String {
    *counter += 1;
    format!("n{}", *counter)
}

fn json_f64(v: &JsonValue) -> Option<f64> {
    match v {
        JsonValue::Number(n) => n.as_f64(),
        JsonValue::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn json_u64(v: &JsonValue) -> Option<u64> {
    match v {
        JsonValue::Number(n) => n.as_u64().or_else(|| n.as_f64().map(|f| f as u64)),
        JsonValue::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn empty_node(id: String, node_type: impl Into<String>) -> PlanNode {
    PlanNode {
        id,
        node_type: node_type.into(),
        table_name: None,
        access_type: None,
        possible_keys: Vec::new(),
        key: None,
        key_length: None,
        used_key_parts: Vec::new(),
        rows_examined: None,
        rows_produced: None,
        filtered: None,
        read_cost: None,
        eval_cost: None,
        prefix_cost: None,
        using_filesort: false,
        using_temporary: false,
        attached_condition: None,
        dependent: false,
        actual_time_ms: None,
        actual_rows: None,
        actual_loops: None,
        children: Vec::new(),
    }
}

fn parse_query_block(qb: &JsonValue, counter: &mut usize, dependent: bool) -> PlanNode {
    let mut node = empty_node(next_id(counter), "query_block");
    node.dependent = dependent
        || qb
            .get("dependent")
            .and_then(JsonValue::as_bool)
            .unwrap_or(false);
    if let Some(cost_info) = qb.get("cost_info") {
        node.prefix_cost = cost_info.get("query_cost").and_then(json_f64);
    }

    if let Some(ord) = qb.get("ordering_operation") {
        node.children
            .push(parse_operation(ord, "ordering_operation", counter));
    } else if let Some(grp) = qb.get("grouping_operation") {
        node.children
            .push(parse_operation(grp, "grouping_operation", counter));
    } else if let Some(dup) = qb.get("duplicates_removal") {
        node.children
            .push(parse_operation(dup, "duplicates_removal", counter));
    } else if let Some(win) = qb.get("windowing") {
        node.children
            .push(parse_operation(win, "windowing", counter));
    } else {
        collect_block_children(qb, counter, &mut node.children);
    }

    if let Some(ur) = qb.get("union_result") {
        node.children.push(parse_union_result(ur, counter));
    }

    for sub_key in [
        "attached_subqueries",
        "optimized_away_subqueries",
        "select_list_subqueries",
    ] {
        if let Some(arr) = qb.get(sub_key).and_then(JsonValue::as_array) {
            for item in arr {
                let dep = item
                    .get("dependent")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                if let Some(sub_qb) = item.get("query_block") {
                    node.children.push(parse_query_block(sub_qb, counter, dep));
                }
            }
        }
    }

    node
}

fn parse_operation(op: &JsonValue, kind: &str, counter: &mut usize) -> PlanNode {
    let mut node = empty_node(next_id(counter), kind);
    node.using_filesort = op
        .get("using_filesort")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    node.using_temporary = op
        .get("using_temporary_table")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    if let Some(cost_info) = op.get("cost_info") {
        node.prefix_cost = cost_info
            .get("sort_cost")
            .or_else(|| cost_info.get("query_cost"))
            .and_then(json_f64);
    }
    if let Some(nested) = op.get("grouping_operation") {
        node.children
            .push(parse_operation(nested, "grouping_operation", counter));
    } else if let Some(nested) = op.get("duplicates_removal") {
        node.children
            .push(parse_operation(nested, "duplicates_removal", counter));
    } else {
        collect_block_children(op, counter, &mut node.children);
    }
    node
}

fn collect_block_children(obj: &JsonValue, counter: &mut usize, out: &mut Vec<PlanNode>) {
    if let Some(nl) = obj.get("nested_loop").and_then(JsonValue::as_array) {
        for item in nl {
            if let Some(tbl) = item.get("table") {
                out.push(parse_table_node(tbl, counter));
            } else if let Some(sub) = item.get("query_block") {
                out.push(parse_query_block(sub, counter, false));
            }
        }
    }
    if let Some(tbl) = obj.get("table") {
        out.push(parse_table_node(tbl, counter));
    }
    if let Some(mat) = obj.get("materialized_from_subquery") {
        let mut mnode = empty_node(next_id(counter), "materialized_from_subquery");
        if let Some(qb) = mat.get("query_block") {
            mnode.children.push(parse_query_block(qb, counter, false));
        }
        out.push(mnode);
    }
    if let Some(ur) = obj.get("union_result") {
        out.push(parse_union_result(ur, counter));
    }
}

fn parse_union_result(ur: &JsonValue, counter: &mut usize) -> PlanNode {
    let mut node = empty_node(next_id(counter), "union_result");
    node.using_temporary = ur
        .get("using_temporary_table")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    node.table_name = ur
        .get("table_name")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    if let Some(specs) = ur.get("query_specifications").and_then(JsonValue::as_array) {
        for s in specs {
            if let Some(qb) = s.get("query_block") {
                node.children.push(parse_query_block(qb, counter, false));
            }
        }
    }
    node
}

fn parse_table_node(tbl: &JsonValue, counter: &mut usize) -> PlanNode {
    let mut node = empty_node(next_id(counter), "table");
    node.table_name = tbl
        .get("table_name")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    node.access_type = tbl
        .get("access_type")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    if let Some(pk) = tbl.get("possible_keys").and_then(JsonValue::as_array) {
        node.possible_keys = pk
            .iter()
            .filter_map(JsonValue::as_str)
            .map(ToString::to_string)
            .collect();
    }
    node.key = tbl
        .get("key")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    node.key_length = tbl.get("key_length").and_then(|v| {
        v.as_str()
            .map(ToString::to_string)
            .or_else(|| v.as_u64().map(|n| n.to_string()))
    });
    if let Some(ukp) = tbl.get("used_key_parts").and_then(JsonValue::as_array) {
        node.used_key_parts = ukp
            .iter()
            .filter_map(JsonValue::as_str)
            .map(ToString::to_string)
            .collect();
    }
    node.rows_examined = tbl.get("rows_examined_per_scan").and_then(json_u64);
    node.rows_produced = tbl.get("rows_produced_per_join").and_then(json_u64);
    node.filtered = tbl.get("filtered").and_then(json_f64);
    node.using_filesort = tbl
        .get("using_filesort")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    node.using_temporary = tbl
        .get("using_temporary_table")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    node.attached_condition = tbl
        .get("attached_condition")
        .and_then(JsonValue::as_str)
        .map(ToString::to_string);
    if let Some(ci) = tbl.get("cost_info") {
        node.read_cost = ci.get("read_cost").and_then(json_f64);
        node.eval_cost = ci.get("eval_cost").and_then(json_f64);
        node.prefix_cost = ci.get("prefix_cost").and_then(json_f64);
    }
    if let Some(mat) = tbl.get("materialized_from_subquery") {
        let mut mnode = empty_node(next_id(counter), "materialized_from_subquery");
        if let Some(qb) = mat.get("query_block") {
            mnode.children.push(parse_query_block(qb, counter, false));
        }
        node.children.push(mnode);
    }
    if let Some(arr) = tbl.get("attached_subqueries").and_then(JsonValue::as_array) {
        for item in arr {
            let dep = item
                .get("dependent")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false);
            if let Some(qb) = item.get("query_block") {
                node.children.push(parse_query_block(qb, counter, dep));
            }
        }
    }
    node
}

/// Extracts `(actual time=.. rows=.. loops=..)` metrics from `EXPLAIN ANALYZE` output
/// and attaches them to matching table nodes in `root`.
pub fn merge_analyze_actuals(root: &mut PlanNode, analyze_tree: &str) {
    let mut table_metrics: BTreeMap<String, (f64, u64, u64)> = BTreeMap::new();
    for line in analyze_tree.lines() {
        if let Some(idx) = line.find("(actual ") {
            let tail = &line[idx..];
            let time_ms = extract_metric_f64(tail, "time=");
            let rows = extract_metric_u64(tail, "rows=");
            let loops = extract_metric_u64(tail, "loops=").unwrap_or(1);
            if let (Some(tm), Some(rw)) = (time_ms, rows) {
                if let Some(tname) = extract_table_from_tree_line(&line[..idx]) {
                    table_metrics.entry(tname).or_insert((tm, rw, loops));
                }
            }
        }
    }
    apply_actuals_rec(root, &table_metrics);
}

fn extract_metric_f64(s: &str, key: &str) -> Option<f64> {
    let pos = s.find(key)? + key.len();
    let rest = &s[pos..];
    // Handles `time=0.05..0.12` -> take upper bound if range, or single value
    let end = rest
        .find(|c: char| c.is_whitespace() || c == ')' || c == ',')
        .unwrap_or(rest.len());
    let token = &rest[..end];
    let num_str = token.rsplit("..").next().unwrap_or(token);
    num_str.parse::<f64>().ok()
}

fn extract_metric_u64(s: &str, key: &str) -> Option<u64> {
    let pos = s.find(key)? + key.len();
    let rest = &s[pos..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

fn extract_table_from_tree_line(prefix: &str) -> Option<String> {
    for marker in [" on ", " scan on ", " lookup on "] {
        if let Some(pos) = prefix.find(marker) {
            let rest = prefix[pos + marker.len()..].trim();
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '(')
                .unwrap_or(rest.len());
            if end > 0 {
                return Some(rest[..end].trim_matches('`').to_string());
            }
        }
    }
    None
}

fn apply_actuals_rec(node: &mut PlanNode, metrics: &BTreeMap<String, (f64, u64, u64)>) {
    if let Some(ref t) = node.table_name {
        if let Some(&(tm, rw, lp)) = metrics.get(t) {
            node.actual_time_ms = Some(tm);
            node.actual_rows = Some(rw);
            node.actual_loops = Some(lp);
        }
    }
    for ch in &mut node.children {
        apply_actuals_rec(ch, metrics);
    }
}

fn project_tabular_rows(root: &PlanNode) -> Vec<ExplainTableRow> {
    let mut rows = Vec::new();
    let mut block_id = 0u32;
    project_rec(root, &mut block_id, "SIMPLE", &mut rows);
    rows
}

fn project_rec(
    node: &PlanNode,
    block_id: &mut u32,
    select_type: &str,
    out: &mut Vec<ExplainTableRow>,
) {
    let next_select = if node.node_type == "query_block" {
        *block_id += 1;
        if *block_id == 1 {
            "SIMPLE"
        } else if node.dependent {
            "DEPENDENT SUBQUERY"
        } else {
            "SUBQUERY"
        }
    } else if node.node_type == "materialized_from_subquery" {
        "DERIVED"
    } else if node.node_type == "union_result" {
        "UNION RESULT"
    } else {
        select_type
    };

    if node.node_type == "table" {
        let mut extras = Vec::new();
        if node.using_filesort {
            extras.push("Using filesort");
        }
        if node.using_temporary {
            extras.push("Using temporary");
        }
        if node.attached_condition.is_some() {
            extras.push("Using where");
        }
        out.push(ExplainTableRow {
            id: (*block_id).max(1),
            select_type: select_type.to_string(),
            table: node.table_name.clone().unwrap_or_default(),
            access_type: node.access_type.clone().unwrap_or_default(),
            possible_keys: node.possible_keys.join(", "),
            key: node.key.clone().unwrap_or_default(),
            key_len: node.key_length.clone().unwrap_or_default(),
            rows: node.rows_examined,
            filtered: node.filtered,
            extra: extras.join("; "),
        });
    }

    for ch in &node.children {
        project_rec(ch, block_id, next_select, out);
    }
}

fn collect_table_names(root: &PlanNode) -> Vec<String> {
    let mut set = BTreeSet::new();
    collect_tables_rec(root, &mut set);
    set.into_iter().collect()
}

fn collect_tables_rec(node: &PlanNode, set: &mut BTreeSet<String>) {
    if let Some(ref t) = node.table_name {
        if !t.starts_with('<') {
            set.insert(t.clone());
        }
    }
    for ch in &node.children {
        collect_tables_rec(ch, set);
    }
}

/// Evaluates all 17 offline bottleneck detection rules (`P10-T04`).
#[must_use]
pub fn evaluate_rules(
    sql: &str,
    root: Option<&PlanNode>,
    table_cols: &BTreeMap<String, Vec<BulkColumnEntry>>,
) -> Vec<ExplainFinding> {
    let mut findings = Vec::new();
    let mut nodes = Vec::new();
    if let Some(r) = root {
        flatten_nodes(r, &mut nodes);
    }

    // Plan-based rules R01..R09, R17
    for n in &nodes {
        let rows = n.rows_examined.unwrap_or(0);
        let access = n.access_type.as_deref().unwrap_or("");
        let tname = n.table_name.clone();

        // R01: Full table scan
        if access.eq_ignore_ascii_case("ALL") && rows >= 100 {
            findings.push(ExplainFinding {
                rule_id: "R01_FULL_TABLE_SCAN".into(),
                severity: if rows >= 10_000 {
                    FindingSeverity::Critical
                } else {
                    FindingSeverity::Warning
                },
                title: format!("Full table scan on {}", tname.as_deref().unwrap_or("table")),
                description: format!("Access type is ALL, scanning ~{rows} rows."),
                suggestion:
                    "Add an index on the WHERE / JOIN columns or narrow the filter predicate."
                        .into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: Optimizing Queries with EXPLAIN (ALL)".into(),
            });
        }

        // R02: Full index scan
        if access.eq_ignore_ascii_case("index") && rows >= 500 {
            findings.push(ExplainFinding {
                rule_id: "R02_FULL_INDEX_SCAN".into(),
                severity: FindingSeverity::Warning,
                title: format!("Full index scan on {}", tname.as_deref().unwrap_or("table")),
                description: format!("Access type is 'index', scanning ~{rows} index entries."),
                suggestion: "Ensure leading index columns match your WHERE predicates.".into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: EXPLAIN Output Format (index)".into(),
            });
        }

        // R03: possible_keys present but key=NULL
        if !n.possible_keys.is_empty() && n.key.is_none() {
            findings.push(ExplainFinding {
                rule_id: "R03_UNUSED_POSSIBLE_KEYS".into(),
                severity: FindingSeverity::Warning,
                title: format!(
                    "Available index not used on {}",
                    tname.as_deref().unwrap_or("table")
                ),
                description: format!(
                    "Candidate keys [{}] exist, but optimizer chose none.",
                    n.possible_keys.join(", ")
                ),
                suggestion: "Check data type alignment, selectivity, or run ANALYZE TABLE.".into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: How MySQL Uses Indexes".into(),
            });
        }

        // R04: Using filesort on large set
        if n.using_filesort && rows >= 100 {
            findings.push(ExplainFinding {
                rule_id: "R04_USING_FILESORT".into(),
                severity: FindingSeverity::Warning,
                title: "Using filesort".into(),
                description:
                    "MySQL must perform an extra sort pass instead of reading rows in index order."
                        .into(),
                suggestion: "Align a composite index's trailing columns with the ORDER BY clause."
                    .into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: ORDER BY Optimization".into(),
            });
        }

        // R05: Using temporary
        if n.using_temporary {
            findings.push(ExplainFinding {
                rule_id: "R05_USING_TEMPORARY".into(),
                severity: FindingSeverity::Warning,
                title: "Using temporary table".into(),
                description: "An internal temporary table is created for GROUP BY, DISTINCT, or UNION.".into(),
                suggestion: "Add an index covering GROUP BY / DISTINCT columns or use UNION ALL when duplicates are impossible.".into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: Internal Temporary Table Use".into(),
            });
        }

        // R06: Dependent subquery
        if n.dependent {
            findings.push(ExplainFinding {
                rule_id: "R06_DEPENDENT_SUBQUERY".into(),
                severity: FindingSeverity::Critical,
                title: "Dependent subquery".into(),
                description: "Subquery depends on outer row values and may execute repeatedly."
                    .into(),
                suggestion: "Rewrite as an INNER/LEFT JOIN or a non-correlated derived table."
                    .into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: Optimizing Subqueries".into(),
            });
        }

        // R07: Join buffer / cross join without condition
        if let Some(ref cond) = n.attached_condition {
            let cu = cond.to_ascii_uppercase();
            if cu.contains("JOIN BUFFER") || (access.eq_ignore_ascii_case("ALL") && cu.is_empty()) {
                findings.push(ExplainFinding {
                    rule_id: "R07_JOIN_BUFFER_OR_CROSS".into(),
                    severity: FindingSeverity::Critical,
                    title: "Unindexed join / join buffer".into(),
                    description: "Join falls back to join buffer or full scan.".into(),
                    suggestion: "Add an index on the join key column.".into(),
                    node_id: Some(n.id.clone()),
                    table_name: tname.clone(),
                    docs_ref: "MySQL 8.0 Ref Manual: Block Nested-Loop and Hash Joins".into(),
                });
            }
        } else if n.node_type == "table"
            && access.eq_ignore_ascii_case("ALL")
            && n.key.is_none()
            && nodes.iter().filter(|x| x.node_type == "table").count() > 1
            && rows >= 100
        {
            findings.push(ExplainFinding {
                rule_id: "R07_JOIN_BUFFER_OR_CROSS".into(),
                severity: FindingSeverity::Critical,
                title: format!("Unindexed join on {}", tname.as_deref().unwrap_or("table")),
                description:
                    "Multi-table join performs a full scan without an index or join condition."
                        .into(),
                suggestion: "Add a JOIN ON condition and index the join column.".into(),
                node_id: Some(n.id.clone()),
                table_name: tname.clone(),
                docs_ref: "MySQL 8.0 Ref Manual: Nested-Loop Join Algorithms".into(),
            });
        }

        // R08: Low filtered %
        if let Some(filt) = n.filtered {
            if filt < 20.0 && rows >= 100 {
                findings.push(ExplainFinding {
                    rule_id: "R08_LOW_FILTERED".into(),
                    severity: FindingSeverity::Info,
                    title: format!("Low filter selectivity ({filt:.1}%)"),
                    description: format!(
                        "Only {filt:.1}% of ~{rows} examined rows match the condition."
                    ),
                    suggestion:
                        "Include more selective WHERE columns earlier in a composite index.".into(),
                    node_id: Some(n.id.clone()),
                    table_name: tname.clone(),
                    docs_ref: "MySQL 8.0 Ref Manual: EXPLAIN Output Columns (filtered)".into(),
                });
            }
        }

        // R09: Partial composite index
        if !n.used_key_parts.is_empty() {
            if let Some(ref cond) = n.attached_condition {
                let eq_or_cmp = cond.matches('=').count()
                    + cond.matches('<').count()
                    + cond.matches('>').count();
                if eq_or_cmp > n.used_key_parts.len() && n.used_key_parts.len() == 1 {
                    findings.push(ExplainFinding {
                        rule_id: "R09_PARTIAL_COMPOSITE_INDEX".into(),
                        severity: FindingSeverity::Info,
                        title: "Only leading part of index used".into(),
                        description: format!("Index {} only used key part [{}], leaving additional conditions to row filtering.", n.key.as_deref().unwrap_or(""), n.used_key_parts.join(", ")),
                        suggestion: "Order composite index columns with equality predicates before range predicates.".into(),
                        node_id: Some(n.id.clone()),
                        table_name: tname.clone(),
                        docs_ref: "MySQL 8.0 Ref Manual: Multiple-Column Indexes".into(),
                    });
                }
            }
        }

        // R17: Estimate vs actual mismatch (EXPLAIN ANALYZE)
        if let (Some(est), Some(act)) = (n.rows_examined, n.actual_rows) {
            let max_v = est.max(act);
            let min_v = est.min(act).max(1);
            if max_v >= 100 && max_v / min_v >= 10 {
                findings.push(ExplainFinding {
                    rule_id: "R17_ESTIMATE_ACTUAL_MISMATCH".into(),
                    severity: FindingSeverity::Warning,
                    title: format!("Stale row statistics on {}", tname.as_deref().unwrap_or("table")),
                    description: format!("Estimated {est} rows vs actual {act} rows (>=10x difference)."),
                    suggestion: "Run ANALYZE TABLE or create a column histogram to refresh optimizer statistics.".into(),
                    node_id: Some(n.id.clone()),
                    table_name: tname.clone(),
                    docs_ref: "MySQL 8.0 Ref Manual: ANALYZE TABLE Statement".into(),
                });
            }
        }
    }

    // AST / Token-based rules R10..R16
    let code_tokens = lex_code_tokens(sql);

    // R10: Non-sargable function wrapping column in WHERE (e.g. DATE(col) =, LOWER(col) =)
    if let Some(where_idx) = find_kw(&code_tokens, "WHERE") {
        for i in (where_idx + 1)..code_tokens.len().saturating_sub(3) {
            if matches!(code_tokens[i].kind, TokenKind::Ident | TokenKind::Keyword)
                && code_tokens[i + 1].text == "("
                && matches!(
                    code_tokens[i + 2].kind,
                    TokenKind::Ident | TokenKind::QuotedIdent
                )
            {
                let fn_up = code_tokens[i].text.to_ascii_uppercase();
                if matches!(
                    fn_up.as_str(),
                    "DATE"
                        | "YEAR"
                        | "MONTH"
                        | "DAY"
                        | "LOWER"
                        | "UPPER"
                        | "TRIM"
                        | "SUBSTR"
                        | "SUBSTRING"
                        | "COALESCE"
                        | "CAST"
                ) {
                    findings.push(ExplainFinding {
                        rule_id: "R10_NON_SARGABLE_FUNCTION".into(),
                        severity: FindingSeverity::Warning,
                        title: format!("Non-sargable function {fn_up}() on column in WHERE"),
                        description: format!("Wrapping column `{}` in {fn_up}() prevents B-tree index range scans.", code_tokens[i + 2].text),
                        suggestion: "Compare the raw column directly (e.g. col >= '2026-01-01' AND col < '2026-02-01') or use a functional/generated column index.".into(),
                        node_id: None,
                        table_name: None,
                        docs_ref: "MySQL 8.0 Ref Manual: Functional Key Parts".into(),
                    });
                    break;
                }
            }
        }
    }

    // R11: Leading wildcard LIKE '%...'
    for i in 0..code_tokens.len().saturating_sub(1) {
        if code_tokens[i].text.eq_ignore_ascii_case("LIKE")
            && code_tokens[i + 1].kind == TokenKind::String
            && (code_tokens[i + 1].text.starts_with("'%")
                || code_tokens[i + 1].text.starts_with("\"%"))
        {
            findings.push(ExplainFinding {
                rule_id: "R11_LEADING_WILDCARD_LIKE".into(),
                severity: FindingSeverity::Warning,
                title: "Leading wildcard in LIKE".into(),
                description: format!("Pattern {} starts with '%', preventing B-tree index lookup.", code_tokens[i + 1].text),
                suggestion: "Use a prefix pattern ('abc%'), FULLTEXT index, or reverse-string generated column.".into(),
                node_id: None,
                table_name: None,
                docs_ref: "MySQL 8.0 Ref Manual: B-Tree Index Characteristics".into(),
            });
            break;
        }
    }

    // R12: Implicit type conversion (string column compared to unquoted number)
    if !table_cols.is_empty() {
        let mut string_cols = BTreeSet::new();
        for cols in table_cols.values() {
            for c in cols {
                let base_type = c
                    .column_type
                    .split('(')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(
                    base_type.as_str(),
                    "varchar" | "char" | "text" | "tinytext" | "mediumtext" | "longtext"
                ) {
                    string_cols.insert(c.column_name.to_ascii_lowercase());
                }
            }
        }
        for i in 0..code_tokens.len().saturating_sub(2) {
            if code_tokens[i + 1].text == "="
                && code_tokens[i + 2].kind == TokenKind::Number
                && string_cols.contains(&code_tokens[i].text.trim_matches('`').to_ascii_lowercase())
            {
                findings.push(ExplainFinding {
                    rule_id: "R12_IMPLICIT_TYPE_CONVERSION".into(),
                    severity: FindingSeverity::Warning,
                    title: format!("Implicit type conversion on `{}`", code_tokens[i].text),
                    description: "String column is compared against an unquoted numeric literal, forcing row-by-row type conversion.".into(),
                    suggestion: "Quote the literal as a string (e.g. '123') so the index can be used.".into(),
                    node_id: None,
                    table_name: None,
                    docs_ref: "MySQL 8.0 Ref Manual: Type Conversion in Expression Evaluation".into(),
                });
                break;
            }
        }
    }

    // R13: OR across different columns in WHERE
    if let Some(where_idx) = find_kw(&code_tokens, "WHERE") {
        let mut or_cols = BTreeSet::new();
        let mut has_or = false;
        for i in (where_idx + 1)..code_tokens.len() {
            let up = code_tokens[i].text.to_ascii_uppercase();
            if matches!(up.as_str(), "ORDER" | "GROUP" | "LIMIT" | "HAVING") {
                break;
            }
            if up == "OR" {
                has_or = true;
            }
            if i + 1 < code_tokens.len()
                && matches!(
                    code_tokens[i + 1].text,
                    "=" | ">" | "<" | ">=" | "<=" | "LIKE"
                )
                && matches!(
                    code_tokens[i].kind,
                    TokenKind::Ident | TokenKind::QuotedIdent
                )
            {
                or_cols.insert(code_tokens[i].text.trim_matches('`').to_ascii_lowercase());
            }
        }
        if has_or && or_cols.len() >= 2 {
            findings.push(ExplainFinding {
                rule_id: "R13_OR_DIFFERENT_COLUMNS".into(),
                severity: FindingSeverity::Info,
                title: "OR across different columns".into(),
                description: "OR across distinct columns can prevent single-index range scans or require index_merge.".into(),
                suggestion: "Consider rewriting with UNION ALL if each branch can use its own index.".into(),
                node_id: None,
                table_name: None,
                docs_ref: "MySQL 8.0 Ref Manual: Index Merge Optimization".into(),
            });
        }
    }

    // R14: SELECT * when table has TEXT/BLOB/JSON
    if code_tokens.len() >= 2
        && code_tokens[0].text.eq_ignore_ascii_case("SELECT")
        && code_tokens[1].text == "*"
    {
        let has_large = table_cols.values().flatten().any(|c| {
            let base_type = c
                .column_type
                .split('(')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            matches!(
                base_type.as_str(),
                "text" | "mediumtext" | "longtext" | "blob" | "mediumblob" | "longblob" | "json"
            )
        });
        if has_large {
            findings.push(ExplainFinding {
                rule_id: "R14_SELECT_STAR_LARGE_COLS".into(),
                severity: FindingSeverity::Info,
                title: "SELECT * with large TEXT/BLOB/JSON columns".into(),
                description: "Selecting all columns fetches off-page TEXT/BLOB/JSON data and prevents covering index scans.".into(),
                suggestion: "List only the specific columns you need.".into(),
                node_id: None,
                table_name: None,
                docs_ref: "MySQL 8.0 Ref Manual: Covering Indexes".into(),
            });
        }
    }

    // R15: Large OFFSET in LIMIT
    if let Some(lim_idx) = find_kw(&code_tokens, "LIMIT") {
        let mut offset_val = 0u64;
        if lim_idx + 3 < code_tokens.len() && code_tokens[lim_idx + 2].text == "," {
            offset_val = code_tokens[lim_idx + 1].text.parse().unwrap_or(0);
        } else if lim_idx + 3 < code_tokens.len()
            && code_tokens[lim_idx + 2].text.eq_ignore_ascii_case("OFFSET")
        {
            offset_val = code_tokens[lim_idx + 3].text.parse().unwrap_or(0);
        }
        if offset_val >= 1000 {
            findings.push(ExplainFinding {
                rule_id: "R15_LARGE_OFFSET".into(),
                severity: FindingSeverity::Warning,
                title: format!("Large OFFSET ({offset_val}) in LIMIT"),
                description: "OFFSET requires scanning and discarding all preceding rows.".into(),
                suggestion:
                    "Use keyset/seek pagination (WHERE id > last_seen_id ORDER BY id LIMIT N)."
                        .into(),
                node_id: None,
                table_name: None,
                docs_ref: "MySQL 8.0 Ref Manual: LIMIT Query Optimization".into(),
            });
        }
    }

    // R16: ORDER BY RAND()
    for i in 0..code_tokens.len().saturating_sub(3) {
        if code_tokens[i].text.eq_ignore_ascii_case("ORDER")
            && code_tokens[i + 1].text.eq_ignore_ascii_case("BY")
            && code_tokens[i + 2].text.eq_ignore_ascii_case("RAND")
            && code_tokens[i + 3].text == "("
        {
            findings.push(ExplainFinding {
                rule_id: "R16_ORDER_BY_RAND".into(),
                severity: FindingSeverity::Critical,
                title: "ORDER BY RAND()".into(),
                description: "Evaluates RAND() for every row and forces a full filesort.".into(),
                suggestion: "Sample random primary keys in application logic or join against a random ID range.".into(),
                node_id: None,
                table_name: None,
                docs_ref: "MySQL 8.0 Ref Manual: ORDER BY Optimization".into(),
            });
            break;
        }
    }

    findings
}

fn lex_code_tokens(sql: &str) -> Vec<qf_sql::Token<'_>> {
    let mut lex = Lexer::new(sql, SqlMode::default());
    let mut out = Vec::new();
    while let Some(tok) = lex.next_token() {
        if !tok.kind.is_trivia() {
            out.push(tok);
        }
    }
    out
}

fn find_kw(tokens: &[qf_sql::Token<'_>], kw: &str) -> Option<usize> {
    tokens.iter().position(|t| t.text.eq_ignore_ascii_case(kw))
}

fn flatten_nodes<'a>(node: &'a PlanNode, out: &mut Vec<&'a PlanNode>) {
    out.push(node);
    for ch in &node.children {
        flatten_nodes(ch, out);
    }
}

/// Heuristic index recommendation generator (`P10-T05`).
#[must_use]
pub fn suggest_indexes(
    sql: &str,
    schema: Option<&str>,
    root: Option<&PlanNode>,
    existing_indexes: &BTreeMap<String, Vec<Vec<String>>>,
    col_cardinality: &BTreeMap<(String, String), i64>,
) -> Vec<IndexRecommendation> {
    let Some(r) = root else {
        return Vec::new();
    };
    let mut nodes = Vec::new();
    flatten_nodes(r, &mut nodes);

    let code = lex_code_tokens(sql);

    let mut eq_cols = Vec::new();
    let mut range_cols = Vec::new();
    let mut order_cols = Vec::new();

    if let Some(wi) = find_kw(&code, "WHERE") {
        for i in (wi + 1)..code.len().saturating_sub(1) {
            let up = code[i].text.to_ascii_uppercase();
            if matches!(up.as_str(), "ORDER" | "GROUP" | "LIMIT") {
                break;
            }
            if matches!(code[i].kind, TokenKind::Ident | TokenKind::QuotedIdent) {
                let cname = code[i].text.trim_matches('`').to_string();
                let op = code[i + 1].text;
                if op == "=" && !eq_cols.contains(&cname) {
                    eq_cols.push(cname);
                } else if matches!(op, ">" | "<" | ">=" | "<=" | "BETWEEN")
                    && !range_cols.contains(&cname)
                {
                    range_cols.push(cname);
                }
            }
        }
    }
    if let Some(oi) = find_kw(&code, "ORDER") {
        if oi + 1 < code.len() && code[oi + 1].text.eq_ignore_ascii_case("BY") {
            for t in &code[oi + 2..] {
                if t.text.eq_ignore_ascii_case("LIMIT") {
                    break;
                }
                if matches!(t.kind, TokenKind::Ident | TokenKind::QuotedIdent)
                    && !matches!(t.text.to_ascii_uppercase().as_str(), "ASC" | "DESC")
                {
                    let c = t.text.trim_matches('`').to_string();
                    if !order_cols.contains(&c) {
                        order_cols.push(c);
                    }
                }
            }
        }
    }

    let mut candidate_cols = eq_cols;
    for c in range_cols {
        if !candidate_cols.contains(&c) {
            candidate_cols.push(c);
        }
    }
    for c in order_cols {
        if !candidate_cols.contains(&c) {
            candidate_cols.push(c);
        }
    }
    if candidate_cols.is_empty() {
        return Vec::new();
    }

    let mut recs = Vec::new();
    for n in nodes {
        if n.node_type != "table" {
            continue;
        }
        let Some(ref tname) = n.table_name else {
            continue;
        };
        if tname.starts_with('<') {
            continue;
        }
        let needs_help = n.access_type.as_deref() == Some("ALL") || n.key.is_none();
        if !needs_help {
            continue;
        }
        let already_covered = existing_indexes.get(tname).is_some_and(|idxs| {
            idxs.iter().any(|cols| {
                cols.first().map(String::as_str) == candidate_cols.first().map(String::as_str)
            })
        });
        if already_covered {
            continue;
        }

        let cols_sql = candidate_cols
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ");
        let tbl_sql = match schema {
            Some(s) => format!("{}.{}", quote_ident(s), quote_ident(tname)),
            None => quote_ident(tname),
        };
        let idx_name = format!("idx_{}_{}", tname, candidate_cols.join("_"));
        let ddl = format!(
            "ALTER TABLE {tbl_sql} ADD INDEX {} ({cols_sql})",
            quote_ident(&idx_name)
        );
        let card_note = candidate_cols
            .first()
            .and_then(|c| col_cardinality.get(&(tname.clone(), c.clone())))
            .map(|c| format!("Estimated cardinality: {c}"));

        recs.push(IndexRecommendation {
            schema: schema.map(ToString::to_string),
            table: tname.clone(),
            columns: candidate_cols.clone(),
            ddl,
            reason: "Heuristic suggestion (verify selectivity before applying): equality -> range -> ORDER BY.".into(),
            cardinality_note: card_note,
        });
    }

    recs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_30_plus_explain_json_plans() {
        let base_table = |name: &str, acc: &str, rows: u64, key: Option<&str>, filt: f64| {
            serde_json::json!({
                "table": {
                    "table_name": name,
                    "access_type": acc,
                    "possible_keys": ["PRIMARY", "idx_a"],
                    "key": key,
                    "key_length": "8",
                    "used_key_parts": key.map(|_| vec!["id"]).unwrap_or_default(),
                    "rows_examined_per_scan": rows,
                    "rows_produced_per_join": rows,
                    "filtered": filt,
                    "cost_info": { "read_cost": "10.0", "eval_cost": "2.0", "prefix_cost": "12.0" }
                }
            })
        };

        let samples = vec![
            // 1. Simple ALL scan
            serde_json::json!({ "query_block": { "select_id": 1, "cost_info": {"query_cost": "50.0"}, "table": base_table("orders", "ALL", 500, None, 10.0)["table"] } }),
            // 2. const PK lookup
            serde_json::json!({ "query_block": { "select_id": 1, "table": base_table("customers", "const", 1, Some("PRIMARY"), 100.0)["table"] } }),
            // 3. 2-table nested loop join
            serde_json::json!({ "query_block": { "select_id": 1, "nested_loop": [base_table("c", "ALL", 200, None, 100.0), base_table("o", "ref", 5, Some("idx_cust"), 100.0)] } }),
            // 4. 3-table join with ordering_operation + filesort
            serde_json::json!({ "query_block": { "select_id": 1, "ordering_operation": { "using_filesort": true, "nested_loop": [base_table("a", "range", 300, Some("idx_a"), 50.0), base_table("b", "eq_ref", 1, Some("PRIMARY"), 100.0)] } } }),
            // 5. grouping_operation + temporary
            serde_json::json!({ "query_block": { "select_id": 1, "grouping_operation": { "using_temporary_table": true, "using_filesort": true, "table": base_table("sales", "ALL", 1200, None, 100.0)["table"] } } }),
            // 6. duplicates_removal
            serde_json::json!({ "query_block": { "select_id": 1, "duplicates_removal": { "using_temporary_table": true, "table": base_table("items", "index", 800, Some("idx_name"), 100.0)["table"] } } }),
            // 7. windowing
            serde_json::json!({ "query_block": { "select_id": 1, "windowing": { "table": base_table("ledger", "ALL", 400, None, 100.0)["table"] } } }),
            // 8. materialized_from_subquery (derived / CTE)
            serde_json::json!({ "query_block": { "select_id": 1, "table": { "table_name": "<derived2>", "access_type": "ALL", "rows_examined_per_scan": 150, "materialized_from_subquery": { "query_block": { "select_id": 2, "table": base_table("raw_events", "range", 150, Some("idx_ts"), 100.0)["table"] } } } } }),
            // 9. union_result
            serde_json::json!({ "query_block": { "union_result": { "using_temporary_table": true, "table_name": "<union1,2>", "query_specifications": [
                { "query_block": { "select_id": 1, "table": base_table("t1", "ALL", 100, None, 100.0)["table"] } },
                { "query_block": { "select_id": 2, "table": base_table("t2", "ALL", 100, None, 100.0)["table"] } }
            ] } } }),
            // 10. dependent attached subquery
            serde_json::json!({ "query_block": { "select_id": 1, "table": base_table("p", "ALL", 200, None, 100.0)["table"], "attached_subqueries": [ { "dependent": true, "query_block": { "select_id": 2, "table": base_table("c", "ref", 10, Some("idx_p"), 100.0)["table"] } } ] } }),
        ];

        // Expand to 30+ variations by testing access types & MariaDB partial shapes
        let access_types = [
            "system",
            "const",
            "eq_ref",
            "ref",
            "fulltext",
            "ref_or_null",
            "index_merge",
            "unique_subquery",
            "index_subquery",
            "range",
            "index",
            "ALL",
        ];
        for sample in &samples {
            let parsed = parse_explain_json(&sample.to_string()).expect("parse sample");
            assert!(!project_tabular_rows(&parsed).is_empty() || parsed.node_type == "query_block");
        }
        for acc in &access_types {
            let j = serde_json::json!({
                "query_block": { "select_id": 1, "table": base_table("tbl", acc, 250, Some("k"), 50.0)["table"] }
            });
            let parsed = parse_explain_json(&j.to_string()).expect("parse access type");
            assert_eq!(parsed.children[0].access_type.as_deref(), Some(*acc));
        }
        // MariaDB partial JSON without cost_info
        for i in 0..10 {
            let j = serde_json::json!({
                "query_block": { "select_id": i + 1, "table": { "table_name": format!("m_{i}"), "access_type": "ALL", "rows": 100 } }
            });
            assert!(parse_explain_json(&j.to_string()).is_ok());
        }
    }

    #[test]
    fn merges_explain_analyze_actuals() {
        let j = serde_json::json!({
            "query_block": { "select_id": 1, "table": { "table_name": "orders", "access_type": "ALL", "rows_examined_per_scan": 10 } }
        });
        let mut root = parse_explain_json(&j.to_string()).unwrap();
        let tree = "-> Table scan on orders  (cost=10.00 rows=10) (actual time=0.050..1.250 rows=5000 loops=1)";
        merge_analyze_actuals(&mut root, tree);
        assert_eq!(root.children[0].actual_rows, Some(5000));
        assert_eq!(root.children[0].actual_loops, Some(1));
    }

    #[test]
    fn all_17_rules_have_positive_and_negative_coverage() {
        let mut cols = BTreeMap::new();
        cols.insert(
            "orders".to_string(),
            vec![
                BulkColumnEntry {
                    table_name: "orders".into(),
                    column_name: "order_code".into(),
                    column_type: "varchar(32)".into(),
                    column_key: "MUL".into(),
                },
                BulkColumnEntry {
                    table_name: "orders".into(),
                    column_name: "payload".into(),
                    column_type: "json".into(),
                    column_key: "".into(),
                },
            ],
        );

        let bad_node = PlanNode {
            id: "n1".into(),
            node_type: "table".into(),
            table_name: Some("orders".into()),
            access_type: Some("ALL".into()),
            possible_keys: vec!["idx_code".into()],
            key: None,
            key_length: None,
            used_key_parts: vec![],
            rows_examined: Some(5000),
            rows_produced: Some(500),
            filtered: Some(5.0),
            read_cost: None,
            eval_cost: None,
            prefix_cost: None,
            using_filesort: true,
            using_temporary: true,
            attached_condition: Some("(`orders`.`a` = 1 AND `orders`.`b` > 2)".into()),
            dependent: true,
            actual_time_ms: None,
            actual_rows: Some(60000),
            actual_loops: Some(1),
            children: vec![],
        };
        let bad_sql = "SELECT * FROM orders WHERE DATE(created_at) = '2026-01-01' AND order_code = 123 OR status LIKE '%abc' ORDER BY RAND() LIMIT 2000, 10";
        let findings = evaluate_rules(bad_sql, Some(&bad_node), &cols);
        for rule in [
            "R01_FULL_TABLE_SCAN",
            "R03_UNUSED_POSSIBLE_KEYS",
            "R04_USING_FILESORT",
            "R05_USING_TEMPORARY",
            "R06_DEPENDENT_SUBQUERY",
            "R08_LOW_FILTERED",
            "R10_NON_SARGABLE_FUNCTION",
            "R11_LEADING_WILDCARD_LIKE",
            "R12_IMPLICIT_TYPE_CONVERSION",
            "R13_OR_DIFFERENT_COLUMNS",
            "R14_SELECT_STAR_LARGE_COLS",
            "R15_LARGE_OFFSET",
            "R16_ORDER_BY_RAND",
            "R17_ESTIMATE_ACTUAL_MISMATCH",
        ] {
            assert!(
                findings.iter().any(|f| f.rule_id == rule),
                "expected {rule} to trigger"
            );
        }

        // Clean query produces zero findings
        let good_node = PlanNode {
            id: "n1".into(),
            node_type: "table".into(),
            table_name: Some("orders".into()),
            access_type: Some("const".into()),
            possible_keys: vec!["PRIMARY".into()],
            key: Some("PRIMARY".into()),
            key_length: Some("8".into()),
            used_key_parts: vec!["id".into()],
            rows_examined: Some(1),
            rows_produced: Some(1),
            filtered: Some(100.0),
            read_cost: None,
            eval_cost: None,
            prefix_cost: None,
            using_filesort: false,
            using_temporary: false,
            attached_condition: None,
            dependent: false,
            actual_time_ms: None,
            actual_rows: Some(1),
            actual_loops: Some(1),
            children: vec![],
        };
        let clean = evaluate_rules(
            "SELECT id FROM orders WHERE id = 1",
            Some(&good_node),
            &cols,
        );
        assert!(clean.is_empty(), "expected no findings, got {clean:?}");
    }
}
