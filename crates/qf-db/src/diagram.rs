//! Read-only reverse-engineered Database Diagram metadata & relationship graph (`P11-T01`).

use crate::mysql::map_mysql_async_error;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row, Value};
use qf_core::error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// Column metadata displayed inside a diagram table node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagramColumn {
    pub name: String,
    pub column_type: String,
    pub is_pk: bool,
    pub is_nullable: bool,
    pub is_unique: bool,
    pub is_fk: bool,
}

/// Table node in the ER diagram (`id = "schema.table"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagramTable {
    pub id: String,
    pub schema: String,
    pub name: String,
    pub columns: Vec<DiagramColumn>,
}

/// Inferred relationship cardinality (`1-1` vs `1-n`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DiagramCardinality {
    OneToOne,
    OneToMany,
}

/// Foreign-key edge between two tables (including cross-schema FKs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagramEdge {
    pub id: String,
    pub constraint_name: String,
    pub source_schema: String,
    pub source_table: String,
    pub source_columns: Vec<String>,
    pub target_schema: String,
    pub target_table: String,
    pub target_columns: Vec<String>,
    pub cardinality: DiagramCardinality,
    pub is_optional: bool,
}

/// Complete reverse-engineered relationship graph for one or more schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagramGraph {
    pub schemas: Vec<String>,
    pub tables: Vec<DiagramTable>,
    pub edges: Vec<DiagramEdge>,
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

/// Queries tables, columns, unique keys, and foreign keys in bulk for `schemas` (`P11-T01`).
pub async fn query_diagram_graph(
    conn: &mut Conn,
    schemas: &[String],
) -> Result<DiagramGraph, AppError> {
    if schemas.is_empty() {
        return Ok(DiagramGraph {
            schemas: Vec::new(),
            tables: Vec::new(),
            edges: Vec::new(),
        });
    }

    let in_list = schemas
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ");

    // 1. Bulk tables (BASE TABLE only)
    let tbl_sql = format!(
        "SELECT TABLE_SCHEMA, TABLE_NAME \
         FROM INFORMATION_SCHEMA.TABLES \
         WHERE TABLE_SCHEMA IN ({in_list}) AND TABLE_TYPE = 'BASE TABLE' \
         ORDER BY TABLE_SCHEMA, TABLE_NAME"
    );
    let tbl_rows: Vec<Row> = conn
        .query(tbl_sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut table_map: BTreeMap<(String, String), Vec<DiagramColumn>> = BTreeMap::new();
    for r in tbl_rows {
        let s = val_str(&r, "TABLE_SCHEMA");
        let t = val_str(&r, "TABLE_NAME");
        if !s.is_empty() && !t.is_empty() {
            table_map.insert((s, t), Vec::new());
        }
    }

    // 2. Bulk unique/PK index sets per table
    let idx_sql = format!(
        "SELECT TABLE_SCHEMA, TABLE_NAME, INDEX_NAME, COLUMN_NAME \
         FROM INFORMATION_SCHEMA.STATISTICS \
         WHERE TABLE_SCHEMA IN ({in_list}) AND NON_UNIQUE = 0 \
         ORDER BY TABLE_SCHEMA, TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX"
    );
    let mut unique_sets: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();
    let mut unique_cols: BTreeSet<(String, String, String)> = BTreeSet::new();
    if let Ok(idx_rows) = conn.query::<Row, _>(idx_sql).await {
        for r in idx_rows {
            let s = val_str(&r, "TABLE_SCHEMA");
            let t = val_str(&r, "TABLE_NAME");
            let i = val_str(&r, "INDEX_NAME");
            let c = val_str(&r, "COLUMN_NAME");
            unique_cols.insert((s.clone(), t.clone(), c.clone()));
            unique_sets.entry((s, t, i)).or_default().push(c);
        }
    }

    // 3. Bulk foreign keys (supports cross-schema references)
    let fk_sql = format!(
        "SELECT k.CONSTRAINT_SCHEMA, k.TABLE_NAME, k.CONSTRAINT_NAME, k.COLUMN_NAME, \
                k.REFERENCED_TABLE_SCHEMA, k.REFERENCED_TABLE_NAME, k.REFERENCED_COLUMN_NAME \
         FROM INFORMATION_SCHEMA.KEY_COLUMN_USAGE k \
         INNER JOIN INFORMATION_SCHEMA.REFERENTIAL_CONSTRAINTS rc \
           ON k.CONSTRAINT_SCHEMA = rc.CONSTRAINT_SCHEMA \
          AND k.CONSTRAINT_NAME = rc.CONSTRAINT_NAME \
         WHERE k.CONSTRAINT_SCHEMA IN ({in_list}) \
           AND k.REFERENCED_TABLE_NAME IS NOT NULL \
         ORDER BY k.CONSTRAINT_SCHEMA, k.TABLE_NAME, k.CONSTRAINT_NAME, k.ORDINAL_POSITION"
    );
    let fk_rows: Vec<Row> = conn
        .query(fk_sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut fk_cols_set: BTreeSet<(String, String, String)> = BTreeSet::new();
    struct FkAcc {
        source_schema: String,
        source_table: String,
        constraint_name: String,
        source_columns: Vec<String>,
        target_schema: String,
        target_table: String,
        target_columns: Vec<String>,
    }
    let mut fk_groups: BTreeMap<(String, String, String), FkAcc> = BTreeMap::new();
    for r in fk_rows {
        let ss = val_str(&r, "CONSTRAINT_SCHEMA");
        let st = val_str(&r, "TABLE_NAME");
        let cn = val_str(&r, "CONSTRAINT_NAME");
        let sc = val_str(&r, "COLUMN_NAME");
        let ts = val_str(&r, "REFERENCED_TABLE_SCHEMA");
        let tt = val_str(&r, "REFERENCED_TABLE_NAME");
        let tc = val_str(&r, "REFERENCED_COLUMN_NAME");
        fk_cols_set.insert((ss.clone(), st.clone(), sc.clone()));
        let acc = fk_groups
            .entry((ss.clone(), st.clone(), cn.clone()))
            .or_insert_with(|| FkAcc {
                source_schema: ss,
                source_table: st,
                constraint_name: cn,
                source_columns: Vec::new(),
                target_schema: ts,
                target_table: tt,
                target_columns: Vec::new(),
            });
        acc.source_columns.push(sc);
        acc.target_columns.push(tc);
    }

    // 4. Bulk columns
    let col_sql = format!(
        "SELECT TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY \
         FROM INFORMATION_SCHEMA.COLUMNS \
         WHERE TABLE_SCHEMA IN ({in_list}) \
         ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION"
    );
    let col_rows: Vec<Row> = conn
        .query(col_sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut nullable_map: BTreeSet<(String, String, String)> = BTreeSet::new();
    for r in col_rows {
        let s = val_str(&r, "TABLE_SCHEMA");
        let t = val_str(&r, "TABLE_NAME");
        let c = val_str(&r, "COLUMN_NAME");
        let ct = val_str(&r, "COLUMN_TYPE");
        let is_null = val_str(&r, "IS_NULLABLE").eq_ignore_ascii_case("YES");
        let ckey = val_str(&r, "COLUMN_KEY");
        if is_null {
            nullable_map.insert((s.clone(), t.clone(), c.clone()));
        }
        if let Some(cols) = table_map.get_mut(&(s.clone(), t.clone())) {
            let is_pk = ckey == "PRI";
            let is_unique =
                is_pk || ckey == "UNI" || unique_cols.contains(&(s.clone(), t.clone(), c.clone()));
            let is_fk = fk_cols_set.contains(&(s, t, c.clone()));
            cols.push(DiagramColumn {
                name: c,
                column_type: ct,
                is_pk,
                is_nullable: is_null,
                is_unique,
                is_fk,
            });
        }
    }

    let tables: Vec<DiagramTable> = table_map
        .into_iter()
        .map(|((schema, name), columns)| DiagramTable {
            id: format!("{schema}.{name}"),
            schema,
            name,
            columns,
        })
        .collect();

    let edges: Vec<DiagramEdge> = fk_groups
        .into_values()
        .map(|acc| {
            let is_one_to_one = unique_sets.iter().any(|((s, t, _), idx_cols)| {
                s == &acc.source_schema && t == &acc.source_table && idx_cols == &acc.source_columns
            });
            let is_optional = acc.source_columns.iter().any(|c| {
                nullable_map.contains(&(
                    acc.source_schema.clone(),
                    acc.source_table.clone(),
                    c.clone(),
                ))
            });
            DiagramEdge {
                id: format!(
                    "{}.{}.{}",
                    acc.source_schema, acc.source_table, acc.constraint_name
                ),
                constraint_name: acc.constraint_name,
                source_schema: acc.source_schema,
                source_table: acc.source_table,
                source_columns: acc.source_columns,
                target_schema: acc.target_schema,
                target_table: acc.target_table,
                target_columns: acc.target_columns,
                cardinality: if is_one_to_one {
                    DiagramCardinality::OneToOne
                } else {
                    DiagramCardinality::OneToMany
                },
                is_optional,
            }
        })
        .collect();

    Ok(DiagramGraph {
        schemas: schemas.to_vec(),
        tables,
        edges,
    })
}
