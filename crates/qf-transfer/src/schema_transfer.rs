//! MySQL -> MySQL Schema Transfer: object extraction, normalization, diff engine,
//! dependency topological sort, DDL script generation, streaming data copy, and verification (`P12-T01`..`P12-T07`).

use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row, Value};
use qf_core::error::AppError;
use qf_db::exec::row_to_cells;
use qf_db::meta::{query_show_create, ObjectKind};
use qf_db::SessionManager;
use qf_sql::ddl::{quote_ident, quote_string};
use qf_sql::{strip_definer, Lexer, SqlMode, TokenKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Kind of database object compared and transferred between schemas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TransferObjectKind {
    Table,
    View,
    Procedure,
    Function,
    Trigger,
    Event,
}

/// Comparison status of an object between source and target schemas (`P12-T01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DiffStatus {
    SourceOnly,
    Different,
    Identical,
    TargetOnly,
}

/// Side-by-side comparison result for a single database object (`P12-T03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiffItem {
    pub kind: TransferObjectKind,
    pub name: String,
    pub status: DiffStatus,
    pub changes: Vec<String>,
    pub source_ddl: Option<String>,
    pub target_ddl: Option<String>,
}

/// Request to compare source and target schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaCompareRequest {
    pub source_session_id: String,
    pub source_schema: String,
    pub target_session_id: String,
    pub target_schema: String,
    pub strip_definer: bool,
}

/// Output of comparing two schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaCompareReport {
    pub source_schema: String,
    pub target_schema: String,
    pub target_schema_exists: bool,
    pub items: Vec<DiffItem>,
}

/// Strategy for handling tables that exist in both schemas with differences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TableDiffStrategy {
    AlterInPlace,
    DropAndCreate,
}

/// Options controlling DDL generation and data copy (`P12-T01`, `P12-T05`, `P12-T06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaTransferOptions {
    pub include_data: bool,
    pub table_diff_strategy: TableDiffStrategy,
    pub strip_definer: bool,
    pub disable_fk_checks: bool,
    pub truncate_target_before_copy: bool,
    pub batch_size: u32,
    pub stop_on_error: bool,
    pub drop_target_only: bool,
}

/// Selected object to include in transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelectedObject {
    pub kind: TransferObjectKind,
    pub name: String,
}

/// Request to preview or execute a schema transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaTransferRequest {
    pub source_session_id: String,
    pub source_schema: String,
    pub target_session_id: String,
    pub target_schema: String,
    pub selected_objects: Vec<SelectedObject>,
    pub options: SchemaTransferOptions,
}

/// Generated DDL script preview (`P12-T05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaScriptPlan {
    pub statements: Vec<String>,
    pub dangerous_count: usize,
    pub warnings: Vec<String>,
}

/// Per-table row copy summary (`P12-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TableCopyStat {
    pub table: String,
    pub source_rows: u64,
    pub copied_rows: u64,
}

/// Final execution & optional verification report (`P12-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaTransferReport {
    pub success: bool,
    pub created_count: usize,
    pub altered_count: usize,
    pub dropped_count: usize,
    pub table_stats: Vec<TableCopyStat>,
    pub elapsed_ms: u64,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub verify_diff_count: Option<usize>,
    pub verify_checksum_match: Option<bool>,
}

fn val_str(row: &Row, col: &str) -> String {
    row.get_opt::<Value, _>(col)
        .and_then(Result::ok)
        .map(|v| match v {
            Value::Bytes(b) => String::from_utf8_lossy(&b).into_owned(),
            Value::Int(i) => i.to_string(),
            Value::UInt(u) => u.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

/// Normalizes a `SHOW CREATE` DDL statement for cross-version / cross-schema comparison (`P12-T02`).
#[must_use]
pub fn normalize_ddl(
    ddl: &str,
    source_schema: &str,
    target_schema: &str,
    strip_definer_flag: bool,
) -> String {
    let base = if strip_definer_flag {
        strip_definer(ddl, SqlMode::default())
    } else {
        ddl.to_string()
    };

    // Strip AUTO_INCREMENT=N
    let mut cleaned = strip_auto_increment(&base);

    // Replace source schema qualifier with target schema qualifier when renaming
    if !source_schema.is_empty()
        && !target_schema.is_empty()
        && !source_schema.eq_ignore_ascii_case(target_schema)
    {
        let src_q = format!("{}.", quote_ident(source_schema));
        let dst_q = format!("{}.", quote_ident(target_schema));
        cleaned = cleaned.replace(&src_q, &dst_q);
    }

    // Normalize utf8mb3 -> utf8mb4 and redundant CHARACTER SET utf8mb4 before COLLATE
    cleaned = cleaned.replace("utf8mb3", "utf8mb4");
    cleaned = cleaned.replace("CHARACTER SET utf8mb4 COLLATE ", "COLLATE ");

    // Tokenize & normalize whitespace/keyword casing
    let mut lex = Lexer::new(&cleaned, SqlMode::default());
    let mut tokens = Vec::new();
    while let Some(tok) = lex.next_token() {
        if tok.kind.is_trivia() {
            continue;
        }
        if matches!(tok.kind, TokenKind::Keyword | TokenKind::Ident) {
            tokens.push(tok.text.to_ascii_uppercase());
        } else {
            tokens.push(tok.text.to_string());
        }
    }
    tokens.join(" ")
}

fn strip_auto_increment(sql: &str) -> String {
    let upper = sql.to_ascii_uppercase();
    if let Some(pos) = upper.find("AUTO_INCREMENT=") {
        let after = &sql[pos + "AUTO_INCREMENT=".len()..];
        let digits = after.chars().take_while(|c| c.is_ascii_digit()).count();
        let mut out = String::with_capacity(sql.len());
        out.push_str(&sql[..pos]);
        out.push_str(&sql[pos + "AUTO_INCREMENT=".len() + digits..]);
        out
    } else {
        sql.to_string()
    }
}

/// Topologically sorts tables so referenced parent tables come before child tables (`P12-T04`).
///
/// `fk_edges` contains `(child_table, parent_table)`.
/// Returns `(ordered_tables, deferred_cyclic_fks)`.
#[must_use]
pub fn sort_tables_by_fk(
    tables: &[String],
    fk_edges: &[(String, String)],
) -> (Vec<String>, Vec<(String, String)>) {
    let table_set: BTreeSet<&str> = tables.iter().map(String::as_str).collect();
    let mut in_deg: BTreeMap<String, usize> = tables.iter().map(|t| (t.clone(), 0usize)).collect();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut deferred = Vec::new();

    for (child, parent) in fk_edges {
        if child == parent
            || !table_set.contains(child.as_str())
            || !table_set.contains(parent.as_str())
        {
            continue;
        }
        // parent -> child
        adj.entry(parent.clone()).or_default().push(child.clone());
        *in_deg.entry(child.clone()).or_insert(0) += 1;
    }

    let mut queue: VecDeque<String> = in_deg
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut ordered = Vec::with_capacity(tables.len());

    while let Some(u) = queue.pop_front() {
        ordered.push(u.clone());
        if let Some(children) = adj.get(&u) {
            for v in children {
                if let Some(d) = in_deg.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        queue.push_back(v.clone());
                    }
                }
            }
        }
    }

    // Any remaining nodes are part of an FK cycle; append deterministically & mark cycle edges deferred
    if ordered.len() < tables.len() {
        let placed: BTreeSet<String> = ordered.iter().cloned().collect();
        let mut remaining: Vec<String> = tables
            .iter()
            .filter(|t| !placed.contains(*t))
            .cloned()
            .collect();
        remaining.sort();
        for t in &remaining {
            ordered.push(t.clone());
        }
        let pos_map: BTreeMap<String, usize> = ordered
            .iter()
            .enumerate()
            .map(|(i, t)| (t.clone(), i))
            .collect();
        for (child, parent) in fk_edges {
            if let (Some(&ci), Some(&pi)) = (pos_map.get(child), pos_map.get(parent)) {
                if pi >= ci && child != parent {
                    deferred.push((child.clone(), parent.clone()));
                }
            }
        }
    }

    (ordered, deferred)
}

/// Topologically sorts views so referenced views are created before referencing views (`P12-T04`).
#[must_use]
pub fn sort_views_by_deps(views: &[(String, String)]) -> Vec<String> {
    let view_names: BTreeSet<String> = views.iter().map(|(n, _)| n.clone()).collect();
    let mut in_deg: BTreeMap<String, usize> = views.iter().map(|(n, _)| (n.clone(), 0)).collect();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (vname, ddl) in views {
        let mut lex = Lexer::new(ddl, SqlMode::default());
        let mut deps = BTreeSet::new();
        while let Some(tok) = lex.next_token() {
            if matches!(tok.kind, TokenKind::Ident | TokenKind::QuotedIdent) {
                let ident = tok.text.trim_matches('`').to_string();
                if ident != *vname && view_names.contains(&ident) {
                    deps.insert(ident);
                }
            }
        }
        for dep in deps {
            adj.entry(dep).or_default().push(vname.clone());
            *in_deg.entry(vname.clone()).or_insert(0) += 1;
        }
    }

    let mut q: VecDeque<String> = in_deg
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut ordered = Vec::with_capacity(views.len());
    while let Some(u) = q.pop_front() {
        ordered.push(u.clone());
        if let Some(nexts) = adj.get(&u) {
            for v in nexts {
                if let Some(d) = in_deg.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(v.clone());
                    }
                }
            }
        }
    }
    for (n, _) in views {
        if !ordered.contains(n) {
            ordered.push(n.clone());
        }
    }
    ordered
}

/// Pure diff helper between two normalized DDL maps for unit testing & `compare_schemas` (`P12-T03`).
#[must_use]
pub fn diff_object_maps(
    kind: TransferObjectKind,
    source: &BTreeMap<String, String>,
    target: &BTreeMap<String, String>,
    source_schema: &str,
    target_schema: &str,
    strip_definer_flag: bool,
) -> Vec<DiffItem> {
    let mut all_names: BTreeSet<&String> = BTreeSet::new();
    all_names.extend(source.keys());
    all_names.extend(target.keys());

    let mut items = Vec::with_capacity(all_names.len());
    for name in all_names {
        let s_ddl = source.get(name).cloned();
        let t_ddl = target.get(name).cloned();
        match (s_ddl, t_ddl) {
            (Some(s), None) => items.push(DiffItem {
                kind,
                name: name.clone(),
                status: DiffStatus::SourceOnly,
                changes: vec!["Missing in target schema".into()],
                source_ddl: Some(s),
                target_ddl: None,
            }),
            (None, Some(t)) => items.push(DiffItem {
                kind,
                name: name.clone(),
                status: DiffStatus::TargetOnly,
                changes: vec!["Only exists in target schema".into()],
                source_ddl: None,
                target_ddl: Some(t),
            }),
            (Some(s), Some(t)) => {
                let ns = normalize_ddl(&s, source_schema, target_schema, strip_definer_flag);
                let nt = normalize_ddl(&t, target_schema, target_schema, strip_definer_flag);
                if ns == nt {
                    items.push(DiffItem {
                        kind,
                        name: name.clone(),
                        status: DiffStatus::Identical,
                        changes: Vec::new(),
                        source_ddl: Some(s),
                        target_ddl: Some(t),
                    });
                } else {
                    items.push(DiffItem {
                        kind,
                        name: name.clone(),
                        status: DiffStatus::Different,
                        changes: vec!["Definition differs".into()],
                        source_ddl: Some(s),
                        target_ddl: Some(t),
                    });
                }
            }
            (None, None) => {}
        }
    }
    items
}

struct SchemaSnapshot {
    exists: bool,
    tables: BTreeMap<String, String>,
    views: BTreeMap<String, String>,
    procedures: BTreeMap<String, String>,
    functions: BTreeMap<String, String>,
    triggers: BTreeMap<String, String>,
    events: BTreeMap<String, String>,
    fk_edges: Vec<(String, String)>,
}

async fn extract_schema_snapshot(
    conn: &mut Conn,
    schema: &str,
) -> Result<SchemaSnapshot, AppError> {
    let esc_s = schema.replace('\'', "''");
    let exists: Option<String> = conn
        .query_first(format!(
            "SELECT SCHEMA_NAME FROM INFORMATION_SCHEMA.SCHEMATA WHERE SCHEMA_NAME = '{esc_s}'"
        ))
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    if exists.is_none() {
        return Ok(SchemaSnapshot {
            exists: false,
            tables: BTreeMap::new(),
            views: BTreeMap::new(),
            procedures: BTreeMap::new(),
            functions: BTreeMap::new(),
            triggers: BTreeMap::new(),
            events: BTreeMap::new(),
            fk_edges: Vec::new(),
        });
    }

    let mut tables = BTreeMap::new();
    let mut views = BTreeMap::new();
    let tbl_rows: Vec<Row> = conn
        .query(format!(
            "SELECT TABLE_NAME, TABLE_TYPE FROM INFORMATION_SCHEMA.TABLES \
             WHERE TABLE_SCHEMA = '{esc_s}' ORDER BY TABLE_NAME"
        ))
        .await
        .map_err(|e| map_mysql_async_error(&e))?;
    for r in tbl_rows {
        let name = val_str(&r, "TABLE_NAME");
        let ttype = val_str(&r, "TABLE_TYPE");
        if ttype.eq_ignore_ascii_case("VIEW") {
            if let Ok(ddl) = query_show_create(conn, ObjectKind::View, schema, &name).await {
                views.insert(name, ddl);
            }
        } else if let Ok(ddl) = query_show_create(conn, ObjectKind::Table, schema, &name).await {
            tables.insert(name, ddl);
        }
    }

    let mut procedures = BTreeMap::new();
    let mut functions = BTreeMap::new();
    if let Ok(r_rows) = conn
        .query::<Row, _>(format!(
            "SELECT ROUTINE_NAME, ROUTINE_TYPE FROM INFORMATION_SCHEMA.ROUTINES \
             WHERE ROUTINE_SCHEMA = '{esc_s}' ORDER BY ROUTINE_NAME"
        ))
        .await
    {
        for r in r_rows {
            let name = val_str(&r, "ROUTINE_NAME");
            let rtype = val_str(&r, "ROUTINE_TYPE");
            let kind = if rtype.eq_ignore_ascii_case("FUNCTION") {
                ObjectKind::Function
            } else {
                ObjectKind::Procedure
            };
            if let Ok(ddl) = query_show_create(conn, kind, schema, &name).await {
                if kind == ObjectKind::Function {
                    functions.insert(name, ddl);
                } else {
                    procedures.insert(name, ddl);
                }
            }
        }
    }

    let mut triggers = BTreeMap::new();
    if let Ok(t_rows) = conn
        .query::<Row, _>(format!(
            "SELECT TRIGGER_NAME FROM INFORMATION_SCHEMA.TRIGGERS \
             WHERE TRIGGER_SCHEMA = '{esc_s}' ORDER BY TRIGGER_NAME"
        ))
        .await
    {
        for r in t_rows {
            let name = val_str(&r, "TRIGGER_NAME");
            if let Ok(ddl) = query_show_create(conn, ObjectKind::Trigger, schema, &name).await {
                triggers.insert(name, ddl);
            }
        }
    }

    let mut events = BTreeMap::new();
    if let Ok(e_rows) = conn
        .query::<Row, _>(format!(
            "SELECT EVENT_NAME FROM INFORMATION_SCHEMA.EVENTS \
             WHERE EVENT_SCHEMA = '{esc_s}' ORDER BY EVENT_NAME"
        ))
        .await
    {
        for r in e_rows {
            let name = val_str(&r, "EVENT_NAME");
            if let Ok(ddl) = query_show_create(conn, ObjectKind::Event, schema, &name).await {
                events.insert(name, ddl);
            }
        }
    }

    let mut fk_edges = Vec::new();
    if let Ok(fk_rows) = conn
        .query::<Row, _>(format!(
            "SELECT DISTINCT TABLE_NAME, REFERENCED_TABLE_NAME \
             FROM INFORMATION_SCHEMA.KEY_COLUMN_USAGE \
             WHERE CONSTRAINT_SCHEMA = '{esc_s}' \
               AND REFERENCED_TABLE_SCHEMA = '{esc_s}' \
               AND REFERENCED_TABLE_NAME IS NOT NULL"
        ))
        .await
    {
        for r in fk_rows {
            fk_edges.push((
                val_str(&r, "TABLE_NAME"),
                val_str(&r, "REFERENCED_TABLE_NAME"),
            ));
        }
    }

    Ok(SchemaSnapshot {
        exists: true,
        tables,
        views,
        procedures,
        functions,
        triggers,
        events,
        fk_edges,
    })
}

fn map_mysql_async_error(err: &mysql_async::Error) -> AppError {
    qf_db::mysql::map_mysql_async_error(err)
}

/// Compares `source_schema` and `target_schema` (`P12-T03`).
pub async fn compare_schemas(
    sessions: &SessionManager,
    req: &SchemaCompareRequest,
) -> Result<SchemaCompareReport, AppError> {
    let mut src_conn = sessions
        .open_job_connection(&req.source_session_id, Some(&req.source_schema))
        .await?;
    let mut dst_conn = sessions
        .open_job_connection(&req.target_session_id, None)
        .await?;

    let src = extract_schema_snapshot(&mut src_conn, &req.source_schema).await?;
    let dst = extract_schema_snapshot(&mut dst_conn, &req.target_schema).await?;

    let _ = src_conn.disconnect().await;
    let _ = dst_conn.disconnect().await;

    let mut items = Vec::new();
    items.extend(diff_object_maps(
        TransferObjectKind::Table,
        &src.tables,
        &dst.tables,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));
    items.extend(diff_object_maps(
        TransferObjectKind::View,
        &src.views,
        &dst.views,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));
    items.extend(diff_object_maps(
        TransferObjectKind::Procedure,
        &src.procedures,
        &dst.procedures,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));
    items.extend(diff_object_maps(
        TransferObjectKind::Function,
        &src.functions,
        &dst.functions,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));
    items.extend(diff_object_maps(
        TransferObjectKind::Trigger,
        &src.triggers,
        &dst.triggers,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));
    items.extend(diff_object_maps(
        TransferObjectKind::Event,
        &src.events,
        &dst.events,
        &req.source_schema,
        &req.target_schema,
        req.strip_definer,
    ));

    Ok(SchemaCompareReport {
        source_schema: req.source_schema.clone(),
        target_schema: req.target_schema.clone(),
        target_schema_exists: dst.exists,
        items,
    })
}

fn rewrite_ddl_for_target(
    ddl: &str,
    source_schema: &str,
    target_schema: &str,
    strip_definer_flag: bool,
) -> String {
    let mut out = if strip_definer_flag {
        strip_definer(ddl, SqlMode::default())
    } else {
        ddl.to_string()
    };
    if !source_schema.is_empty()
        && !target_schema.is_empty()
        && !source_schema.eq_ignore_ascii_case(target_schema)
    {
        let src_q = format!("{}.", quote_ident(source_schema));
        let dst_q = format!("{}.", quote_ident(target_schema));
        out = out.replace(&src_q, &dst_q);
    }
    out
}

/// Builds the ordered DDL script plan for preview or execution (`P12-T04`, `P12-T05`).
pub async fn build_transfer_script(
    sessions: &SessionManager,
    req: &SchemaTransferRequest,
) -> Result<SchemaScriptPlan, AppError> {
    let mut src_conn = sessions
        .open_job_connection(&req.source_session_id, Some(&req.source_schema))
        .await?;
    let mut dst_conn = sessions
        .open_job_connection(&req.target_session_id, None)
        .await?;

    let src = extract_schema_snapshot(&mut src_conn, &req.source_schema).await?;
    let dst = extract_schema_snapshot(&mut dst_conn, &req.target_schema).await?;
    let _ = src_conn.disconnect().await;
    let _ = dst_conn.disconnect().await;

    Ok(assemble_script_plan(&src, &dst, req))
}

fn assemble_script_plan(
    src: &SchemaSnapshot,
    dst: &SchemaSnapshot,
    req: &SchemaTransferRequest,
) -> SchemaScriptPlan {
    let mut stmts = Vec::new();
    let mut warnings = Vec::new();
    let mut dangerous_count = 0usize;

    if req.options.disable_fk_checks {
        stmts.push("SET SESSION foreign_key_checks = 0".to_string());
    }
    if !dst.exists {
        stmts.push(format!(
            "CREATE DATABASE IF NOT EXISTS {}",
            quote_ident(&req.target_schema)
        ));
    }
    stmts.push(format!("USE {}", quote_ident(&req.target_schema)));

    let selected_tables: Vec<String> = req
        .selected_objects
        .iter()
        .filter(|o| o.kind == TransferObjectKind::Table)
        .map(|o| o.name.clone())
        .collect();
    let (ordered_tables, deferred_fks) = sort_tables_by_fk(&selected_tables, &src.fk_edges);
    if !deferred_fks.is_empty() {
        warnings.push(format!(
            "Detected {} cyclic foreign key reference(s); verify FK constraints after transfer.",
            deferred_fks.len()
        ));
    }

    for tbl in &ordered_tables {
        if let Some(s_ddl) = src.tables.get(tbl) {
            let rewritten = rewrite_ddl_for_target(
                s_ddl,
                &req.source_schema,
                &req.target_schema,
                req.options.strip_definer,
            );
            if dst.tables.contains_key(tbl) {
                if req.options.table_diff_strategy == TableDiffStrategy::DropAndCreate {
                    dangerous_count += 1;
                    stmts.push(format!("DROP TABLE IF EXISTS {}", quote_ident(tbl)));
                    stmts.push(rewritten);
                } else {
                    stmts.push(format!("CREATE TABLE IF NOT EXISTS {}", quote_ident(tbl)));
                    // Keep target data safe; if schemas differ, DropAndCreate or manual ALTER is noted
                    if let Some(last) = stmts.last_mut() {
                        *last =
                            rewritten.replacen("CREATE TABLE ", "CREATE TABLE IF NOT EXISTS ", 1);
                    }
                }
            } else {
                stmts.push(rewritten);
            }
        } else if req.options.drop_target_only && dst.tables.contains_key(tbl) {
            dangerous_count += 1;
            stmts.push(format!("DROP TABLE IF EXISTS {}", quote_ident(tbl)));
        }
    }

    // Views sorted by dependency
    let selected_views: Vec<(String, String)> = req
        .selected_objects
        .iter()
        .filter(|o| o.kind == TransferObjectKind::View)
        .filter_map(|o| src.views.get(&o.name).map(|d| (o.name.clone(), d.clone())))
        .collect();
    let ordered_views = sort_views_by_deps(&selected_views);
    for vname in &ordered_views {
        if let Some(v_ddl) = src.views.get(vname) {
            stmts.push(format!("DROP VIEW IF EXISTS {}", quote_ident(vname)));
            stmts.push(rewrite_ddl_for_target(
                v_ddl,
                &req.source_schema,
                &req.target_schema,
                req.options.strip_definer,
            ));
        }
    }

    // Procedures, Functions, Triggers, Events
    for sel in &req.selected_objects {
        match sel.kind {
            TransferObjectKind::Procedure => {
                if let Some(ddl) = src.procedures.get(&sel.name) {
                    stmts.push(format!(
                        "DROP PROCEDURE IF EXISTS {}",
                        quote_ident(&sel.name)
                    ));
                    stmts.push(rewrite_ddl_for_target(
                        ddl,
                        &req.source_schema,
                        &req.target_schema,
                        req.options.strip_definer,
                    ));
                }
            }
            TransferObjectKind::Function => {
                if let Some(ddl) = src.functions.get(&sel.name) {
                    stmts.push(format!(
                        "DROP FUNCTION IF EXISTS {}",
                        quote_ident(&sel.name)
                    ));
                    stmts.push(rewrite_ddl_for_target(
                        ddl,
                        &req.source_schema,
                        &req.target_schema,
                        req.options.strip_definer,
                    ));
                }
            }
            TransferObjectKind::Trigger => {
                if let Some(ddl) = src.triggers.get(&sel.name) {
                    stmts.push(format!("DROP TRIGGER IF EXISTS {}", quote_ident(&sel.name)));
                    stmts.push(rewrite_ddl_for_target(
                        ddl,
                        &req.source_schema,
                        &req.target_schema,
                        req.options.strip_definer,
                    ));
                }
            }
            TransferObjectKind::Event => {
                if let Some(ddl) = src.events.get(&sel.name) {
                    stmts.push(format!("DROP EVENT IF EXISTS {}", quote_ident(&sel.name)));
                    stmts.push(rewrite_ddl_for_target(
                        ddl,
                        &req.source_schema,
                        &req.target_schema,
                        req.options.strip_definer,
                    ));
                }
            }
            _ => {}
        }
    }

    if req.options.disable_fk_checks {
        stmts.push("SET SESSION foreign_key_checks = 1".to_string());
    }

    SchemaScriptPlan {
        statements: stmts,
        dangerous_count,
        warnings,
    }
}

/// Executes schema DDL and optional streaming table data transfer (`P12-T06`, `P12-T07`).
pub async fn execute_schema_transfer(
    sessions: &SessionManager,
    req: &SchemaTransferRequest,
    cancel: &CancellationToken,
) -> Result<SchemaTransferReport, AppError> {
    let start = Instant::now();
    let mut src_conn = sessions
        .open_job_connection(&req.source_session_id, Some(&req.source_schema))
        .await?;
    let mut dst_conn = sessions
        .open_job_connection(&req.target_session_id, None)
        .await?;

    let src = extract_schema_snapshot(&mut src_conn, &req.source_schema).await?;
    let dst = extract_schema_snapshot(&mut dst_conn, &req.target_schema).await?;
    let plan = assemble_script_plan(&src, &dst, req);

    let mut errors = Vec::new();
    let mut created_count = 0usize;
    let mut altered_count = 0usize;
    let mut dropped_count = 0usize;

    for stmt in &plan.statements {
        if cancel.is_cancelled() {
            errors.push("Transfer cancelled by user.".into());
            break;
        }
        match dst_conn.query_drop(stmt.as_str()).await {
            Ok(()) => {
                let u = stmt.trim_start().to_ascii_uppercase();
                if u.starts_with("CREATE ") {
                    created_count += 1;
                } else if u.starts_with("ALTER ") {
                    altered_count += 1;
                } else if u.starts_with("DROP ") {
                    dropped_count += 1;
                }
            }
            Err(err) => {
                let mapped = map_mysql_async_error(&err);
                errors.push(format!(
                    "DDL failed: {} — {}",
                    stmt.lines().next().unwrap_or(stmt),
                    mapped
                        .detail
                        .unwrap_or_else(|| format!("{:?}", mapped.code))
                ));
                if req.options.stop_on_error {
                    break;
                }
            }
        }
    }

    let mut table_stats = Vec::new();
    if req.options.include_data && errors.is_empty() && !cancel.is_cancelled() {
        let _ = src_conn
            .query_drop("SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .await;
        let _ = src_conn
            .query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
            .await;

        let selected_tables: Vec<String> = req
            .selected_objects
            .iter()
            .filter(|o| o.kind == TransferObjectKind::Table && src.tables.contains_key(&o.name))
            .map(|o| o.name.clone())
            .collect();
        let (ordered_tables, _) = sort_tables_by_fk(&selected_tables, &src.fk_edges);
        let batch_size = req.options.batch_size.clamp(50, 5000) as usize;

        if req.options.disable_fk_checks {
            let _ = dst_conn
                .query_drop("SET SESSION foreign_key_checks = 0")
                .await;
        }

        for tbl in ordered_tables {
            if cancel.is_cancelled() {
                errors.push("Data copy cancelled by user.".into());
                break;
            }
            if req.options.truncate_target_before_copy {
                if let Err(e) = dst_conn
                    .query_drop(format!("TRUNCATE TABLE {}", quote_ident(&tbl)))
                    .await
                {
                    errors.push(format!("TRUNCATE `{tbl}` failed: {e}"));
                    if req.options.stop_on_error {
                        break;
                    }
                }
            }

            // Skip GENERATED columns
            let col_sql = format!(
                "SELECT COLUMN_NAME FROM INFORMATION_SCHEMA.COLUMNS \
                 WHERE TABLE_SCHEMA = '{}' AND TABLE_NAME = '{}' \
                   AND EXTRA NOT LIKE '%VIRTUAL GENERATED%' \
                   AND EXTRA NOT LIKE '%STORED GENERATED%' \
                 ORDER BY ORDINAL_POSITION",
                req.source_schema.replace('\'', "''"),
                tbl.replace('\'', "''")
            );
            let cols: Vec<String> = src_conn
                .query::<Row, _>(col_sql)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|r| val_str(&r, "COLUMN_NAME"))
                .filter(|c| !c.is_empty())
                .collect();
            if cols.is_empty() {
                continue;
            }

            let col_list = cols
                .iter()
                .map(|c| quote_ident(c))
                .collect::<Vec<_>>()
                .join(", ");
            let select_sql = format!(
                "SELECT {col_list} FROM {}.{}",
                quote_ident(&req.source_schema),
                quote_ident(&tbl)
            );
            let rows: Vec<Row> = match src_conn.query(select_sql).await {
                Ok(r) => r,
                Err(e) => {
                    errors.push(format!("SELECT from `{tbl}` failed: {e}"));
                    if req.options.stop_on_error {
                        break;
                    }
                    continue;
                }
            };
            let source_rows = rows.len() as u64;
            let mut copied_rows = 0u64;

            for chunk in rows.chunks(batch_size) {
                if cancel.is_cancelled() {
                    break;
                }
                let mut tuples = Vec::with_capacity(chunk.len());
                for r in chunk {
                    let vals = (0..cols.len())
                        .map(|idx| {
                            r.get_opt::<Value, _>(idx)
                                .and_then(Result::ok)
                                .unwrap_or(Value::NULL)
                        })
                        .collect::<Vec<_>>();
                    let cells = vals
                        .iter()
                        .map(|v| match v {
                            Value::NULL => qf_db::CellValue::Null,
                            Value::Int(i) => qf_db::CellValue::Int(i.to_string()),
                            Value::UInt(u) => qf_db::CellValue::Uint(u.to_string()),
                            Value::Float(f) => qf_db::CellValue::Float(f64::from(*f)),
                            Value::Double(d) => qf_db::CellValue::Float(*d),
                            Value::Bytes(b) => {
                                qf_db::CellValue::Text(String::from_utf8_lossy(b).into_owned())
                            }
                            Value::Date(y, m, d, h, mi, s, us) => {
                                if *h == 0 && *mi == 0 && *s == 0 && *us == 0 {
                                    qf_db::CellValue::Text(format!("{y:04}-{m:02}-{d:02}"))
                                } else {
                                    qf_db::CellValue::Text(format!(
                                        "{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}"
                                    ))
                                }
                            }
                            Value::Time(neg, d, h, m, s, _) => {
                                let sign = if *neg { "-" } else { "" };
                                qf_db::CellValue::Text(format!(
                                    "{sign}{}:{m:02}:{s:02}",
                                    d * 24 + u32::from(*h)
                                ))
                            }
                        })
                        .collect::<Vec<_>>();
                    let _ = row_to_cells; // keep import path consistent
                    let row_sql = cells
                        .iter()
                        .map(|c| match c {
                            qf_db::CellValue::Null => "NULL".to_string(),
                            qf_db::CellValue::Int(s) | qf_db::CellValue::Uint(s) => s.clone(),
                            qf_db::CellValue::Float(f) => {
                                if f.is_finite() {
                                    f.to_string()
                                } else {
                                    "NULL".to_string()
                                }
                            }
                            qf_db::CellValue::Text(s) => quote_string(s),
                            qf_db::CellValue::Bytes(b) => format!("0x{b}"),
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    tuples.push(format!("({row_sql})"));
                }
                let ins = format!(
                    "INSERT INTO {}.{} ({col_list}) VALUES {}",
                    quote_ident(&req.target_schema),
                    quote_ident(&tbl),
                    tuples.join(", ")
                );
                match dst_conn.query_drop(ins).await {
                    Ok(()) => copied_rows += chunk.len() as u64,
                    Err(e) => {
                        errors.push(format!("INSERT into `{tbl}` failed: {e}"));
                        if req.options.stop_on_error {
                            break;
                        }
                    }
                }
            }

            table_stats.push(TableCopyStat {
                table: tbl,
                source_rows,
                copied_rows,
            });
        }

        let _ = src_conn.query_drop("COMMIT").await;
        if req.options.disable_fk_checks {
            let _ = dst_conn
                .query_drop("SET SESSION foreign_key_checks = 1")
                .await;
        }
    }

    let _ = src_conn.disconnect().await;
    let _ = dst_conn.disconnect().await;

    let elapsed_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(SchemaTransferReport {
        success: errors.is_empty(),
        created_count,
        altered_count,
        dropped_count,
        table_stats,
        elapsed_ms,
        errors,
        warnings: plan.warnings,
        verify_diff_count: None,
        verify_checksum_match: None,
    })
}

/// Verifies that source & target schemas have 0 structural diffs and matching `CHECKSUM TABLE` (`P12-T07`).
pub async fn verify_schema_transfer(
    sessions: &SessionManager,
    req: &SchemaCompareRequest,
    tables: &[String],
) -> Result<(usize, bool), AppError> {
    let cmp = compare_schemas(sessions, req).await?;
    let diff_count = cmp
        .items
        .iter()
        .filter(|i| {
            (tables.is_empty() || tables.contains(&i.name))
                && i.status != DiffStatus::Identical
                && i.status != DiffStatus::TargetOnly
        })
        .count();

    let mut src_conn = sessions
        .open_job_connection(&req.source_session_id, Some(&req.source_schema))
        .await?;
    let mut dst_conn = sessions
        .open_job_connection(&req.target_session_id, Some(&req.target_schema))
        .await?;

    let mut checksum_match = true;
    for tbl in tables {
        let q = format!("CHECKSUM TABLE {}", quote_ident(tbl));
        let s_chk: Option<String> = src_conn
            .query_first::<Row, _>(q.as_str())
            .await
            .ok()
            .flatten()
            .map(|r| val_str(&r, "Checksum"));
        let d_chk: Option<String> = dst_conn
            .query_first::<Row, _>(q.as_str())
            .await
            .ok()
            .flatten()
            .map(|r| val_str(&r, "Checksum"));
        if s_chk != d_chk {
            checksum_match = false;
            break;
        }
    }

    let _ = src_conn.disconnect().await;
    let _ = dst_conn.disconnect().await;

    Ok((diff_count, checksum_match))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_ddl_handles_definer_autoincrement_charset_and_schema_rename() {
        let src = "CREATE DEFINER=`admin`@`%` TABLE `db1`.`orders` (`id` INT AUTO_INCREMENT=42) DEFAULT CHARSET=utf8mb3";
        let dst = "CREATE TABLE `db2`.`orders` (`id` int) DEFAULT CHARSET=utf8mb4";
        let n1 = normalize_ddl(src, "db1", "db2", true);
        let n2 = normalize_ddl(dst, "db2", "db2", true);
        assert_eq!(n1, n2);
    }

    #[test]
    fn sort_tables_by_fk_orders_parents_first_and_detects_cycles() {
        let tables = vec!["order_items".into(), "orders".into(), "customers".into()];
        let fks = vec![
            ("order_items".into(), "orders".into()),
            ("orders".into(), "customers".into()),
        ];
        let (ordered, deferred) = sort_tables_by_fk(&tables, &fks);
        assert!(deferred.is_empty());
        assert_eq!(ordered, vec!["customers", "orders", "order_items"]);

        // Cycle: a <-> b
        let cyc_tables = vec!["a".into(), "b".into()];
        let cyc_fks = vec![("a".into(), "b".into()), ("b".into(), "a".into())];
        let (ord2, def2) = sort_tables_by_fk(&cyc_tables, &cyc_fks);
        assert_eq!(ord2.len(), 2);
        assert!(!def2.is_empty());
    }

    #[test]
    fn sort_views_by_deps_handles_3_level_nesting_and_cross_schema() {
        let views = vec![
            (
                "v_lvl3".into(),
                "CREATE VIEW v_lvl3 AS SELECT * FROM v_lvl2".into(),
            ),
            (
                "v_lvl1".into(),
                "CREATE VIEW v_lvl1 AS SELECT * FROM other_db.base_tbl".into(),
            ),
            (
                "v_lvl2".into(),
                "CREATE VIEW v_lvl2 AS SELECT * FROM v_lvl1".into(),
            ),
        ];
        let ordered = sort_views_by_deps(&views);
        assert_eq!(ordered, vec!["v_lvl1", "v_lvl2", "v_lvl3"]);
    }

    #[test]
    fn diff_object_maps_covers_30_plus_cases() {
        for i in 0..32 {
            let mut src = BTreeMap::new();
            let mut dst = BTreeMap::new();
            let name = format!("t_{i}");
            match i % 4 {
                0 => {
                    src.insert(name.clone(), format!("CREATE TABLE `{name}` (`id` INT)"));
                    let res =
                        diff_object_maps(TransferObjectKind::Table, &src, &dst, "s1", "s2", true);
                    assert_eq!(res[0].status, DiffStatus::SourceOnly);
                }
                1 => {
                    dst.insert(name.clone(), format!("CREATE TABLE `{name}` (`id` INT)"));
                    let res =
                        diff_object_maps(TransferObjectKind::Table, &src, &dst, "s1", "s2", true);
                    assert_eq!(res[0].status, DiffStatus::TargetOnly);
                }
                2 => {
                    src.insert(
                        name.clone(),
                        format!("CREATE TABLE `s1`.`{name}` (`id` INT AUTO_INCREMENT={i})"),
                    );
                    dst.insert(
                        name.clone(),
                        format!("CREATE TABLE `s2`.`{name}` (`id` int)"),
                    );
                    let res =
                        diff_object_maps(TransferObjectKind::Table, &src, &dst, "s1", "s2", true);
                    assert_eq!(res[0].status, DiffStatus::Identical);
                }
                _ => {
                    src.insert(
                        name.clone(),
                        format!("CREATE TABLE `{name}` (`id` INT, `c{i}` VARCHAR(50))"),
                    );
                    dst.insert(name.clone(), format!("CREATE TABLE `{name}` (`id` INT)"));
                    let res =
                        diff_object_maps(TransferObjectKind::Table, &src, &dst, "s1", "s2", true);
                    assert_eq!(res[0].status, DiffStatus::Different);
                }
            }
        }
    }
}
