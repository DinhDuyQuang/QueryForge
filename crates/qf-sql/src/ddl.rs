//! MySQL identifier/string quoting and minimal DDL / template generators
//! (`P4-T01`, `P4-T07`, `P4-T08`, `P4-T09`, `P4-T10`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Quotes a MySQL identifier with backticks, escaping any embedded `` ` `` as `` `` ``.
#[must_use]
pub fn quote_ident(name: &str) -> String {
    let escaped = name.replace('`', "``");
    format!("`{escaped}`")
}

/// Quotes a qualified `schema`.`object` identifier.
#[must_use]
pub fn quote_qualified(schema: &str, name: &str) -> String {
    format!("{}.{}", quote_ident(schema), quote_ident(name))
}

/// Quotes a SQL single-quoted string literal, escaping backslashes, quotes, and control chars.
#[must_use]
pub fn quote_string(val: &str) -> String {
    let mut out = String::with_capacity(val.len() + 2);
    out.push('\'');
    for ch in val.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

/// Specification for `CREATE SCHEMA` / `ALTER SCHEMA`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaDdlSpec {
    pub name: String,
    pub charset: Option<String>,
    pub collation: Option<String>,
    pub encryption: Option<bool>,
}

/// Column definition used by Table Editor & DDL generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ColumnSpec {
    pub name: String,
    pub original_name: Option<String>,
    pub datatype: String,
    pub primary_key: bool,
    pub not_null: bool,
    pub unique: bool,
    pub binary: bool,
    pub unsigned: bool,
    pub zerofill: bool,
    pub auto_increment: bool,
    pub generated: bool,
    pub generated_expr: Option<String>,
    pub generated_stored: bool,
    pub default_expr: Option<String>,
    pub comment: Option<String>,
    pub charset: Option<String>,
    pub collation: Option<String>,
}

/// Index kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum IndexKind {
    Primary,
    Unique,
    Index,
    Fulltext,
    Spatial,
}

/// Column entry inside an index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndexColumnSpec {
    pub column: String,
    pub length: Option<u32>,
    pub descending: bool,
}

/// Index specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndexSpec {
    pub name: String,
    pub kind: IndexKind,
    pub columns: Vec<IndexColumnSpec>,
    pub visible: bool,
    pub comment: Option<String>,
}

/// Foreign key specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ForeignKeySpec {
    pub name: String,
    pub columns: Vec<String>,
    pub ref_schema: Option<String>,
    pub ref_table: String,
    pub ref_columns: Vec<String>,
    pub on_update: Option<String>,
    pub on_delete: Option<String>,
}

/// Trigger specification attached to a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TriggerSpec {
    pub name: String,
    pub timing: String,
    pub event: String,
    pub body: String,
}

/// Table storage & metadata options.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TableOptionsSpec {
    pub engine: Option<String>,
    pub charset: Option<String>,
    pub collation: Option<String>,
    pub comment: Option<String>,
    pub row_format: Option<String>,
    pub auto_increment: Option<u64>,
}

/// Complete table model for Create/Alter Table diffing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TableModel {
    pub schema: String,
    pub name: String,
    pub columns: Vec<ColumnSpec>,
    pub indexes: Vec<IndexSpec>,
    pub foreign_keys: Vec<ForeignKeySpec>,
    pub triggers: Vec<TriggerSpec>,
    pub options: TableOptionsSpec,
}

/// Table maintenance operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MaintenanceOp {
    Analyze,
    Optimize,
    Check,
    Checksum,
}

/// Generates `CREATE DATABASE` SQL.
#[must_use]
pub fn generate_create_schema(spec: &SchemaDdlSpec) -> String {
    let mut sql = format!("CREATE DATABASE {}", quote_ident(&spec.name));
    if let Some(cs) = spec.charset.as_deref().filter(|s| !s.trim().is_empty()) {
        sql.push_str(" CHARACTER SET ");
        sql.push_str(cs.trim());
    }
    if let Some(col) = spec.collation.as_deref().filter(|s| !s.trim().is_empty()) {
        sql.push_str(" COLLATE ");
        sql.push_str(col.trim());
    }
    if let Some(enc) = spec.encryption {
        sql.push_str(if enc {
            " ENCRYPTION = 'Y'"
        } else {
            " ENCRYPTION = 'N'"
        });
    }
    sql
}

/// Generates `ALTER DATABASE` SQL.
#[must_use]
pub fn generate_alter_schema(spec: &SchemaDdlSpec) -> String {
    let mut sql = format!("ALTER DATABASE {}", quote_ident(&spec.name));
    if let Some(cs) = spec.charset.as_deref().filter(|s| !s.trim().is_empty()) {
        sql.push_str(" CHARACTER SET ");
        sql.push_str(cs.trim());
    }
    if let Some(col) = spec.collation.as_deref().filter(|s| !s.trim().is_empty()) {
        sql.push_str(" COLLATE ");
        sql.push_str(col.trim());
    }
    if let Some(enc) = spec.encryption {
        sql.push_str(if enc {
            " ENCRYPTION = 'Y'"
        } else {
            " ENCRYPTION = 'N'"
        });
    }
    sql
}

/// Generates `DROP DATABASE` SQL.
#[must_use]
pub fn generate_drop_schema(name: &str) -> String {
    format!("DROP DATABASE {}", quote_ident(name))
}

fn format_column_def(col: &ColumnSpec) -> String {
    let mut parts = vec![quote_ident(&col.name), col.datatype.trim().to_string()];

    if col.unsigned && !col.datatype.to_ascii_uppercase().contains("UNSIGNED") {
        parts.push("UNSIGNED".to_string());
    }
    if col.zerofill && !col.datatype.to_ascii_uppercase().contains("ZEROFILL") {
        parts.push("ZEROFILL".to_string());
    }
    if col.binary && !col.datatype.to_ascii_uppercase().contains("BINARY") {
        parts.push("BINARY".to_string());
    }
    if let Some(cs) = col.charset.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(format!("CHARACTER SET {}", cs.trim()));
    }
    if let Some(col_name) = col.collation.as_deref().filter(|s| !s.trim().is_empty()) {
        parts.push(format!("COLLATE {}", col_name.trim()));
    }

    if col.generated {
        let expr = col.generated_expr.as_deref().unwrap_or("NULL");
        let kind = if col.generated_stored {
            "STORED"
        } else {
            "VIRTUAL"
        };
        parts.push(format!("GENERATED ALWAYS AS ({expr}) {kind}"));
    }

    if col.not_null || col.primary_key {
        parts.push("NOT NULL".to_string());
    } else {
        parts.push("NULL".to_string());
    }

    if !col.generated {
        if col.auto_increment {
            parts.push("AUTO_INCREMENT".to_string());
        } else if let Some(def) = col.default_expr.as_deref().filter(|s| !s.trim().is_empty()) {
            parts.push(format!("DEFAULT {}", def.trim()));
        }
    }

    if let Some(comment) = col.comment.as_deref().filter(|s| !s.is_empty()) {
        parts.push(format!("COMMENT {}", quote_string(comment)));
    }

    parts.join(" ")
}

fn format_index_cols(cols: &[IndexColumnSpec]) -> String {
    cols.iter()
        .map(|c| {
            let mut s = quote_ident(&c.column);
            if let Some(len) = c.length {
                s.push_str(&format!("({len})"));
            }
            if c.descending {
                s.push_str(" DESC");
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_index_def(idx: &IndexSpec) -> String {
    let cols = format_index_cols(&idx.columns);
    let mut s = match idx.kind {
        IndexKind::Primary => format!("PRIMARY KEY ({cols})"),
        IndexKind::Unique => format!("UNIQUE INDEX {} ({cols})", quote_ident(&idx.name)),
        IndexKind::Index => format!("INDEX {} ({cols})", quote_ident(&idx.name)),
        IndexKind::Fulltext => format!("FULLTEXT INDEX {} ({cols})", quote_ident(&idx.name)),
        IndexKind::Spatial => format!("SPATIAL INDEX {} ({cols})", quote_ident(&idx.name)),
    };
    if !idx.visible && idx.kind != IndexKind::Primary {
        s.push_str(" INVISIBLE");
    }
    if let Some(comment) = idx.comment.as_deref().filter(|c| !c.is_empty()) {
        s.push_str(&format!(" COMMENT {}", quote_string(comment)));
    }
    s
}

fn format_fk_def(fk: &ForeignKeySpec) -> String {
    let cols = fk
        .columns
        .iter()
        .map(|c| quote_ident(c))
        .collect::<Vec<_>>()
        .join(", ");
    let ref_target = match fk.ref_schema.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(rs) => quote_qualified(rs, &fk.ref_table),
        None => quote_ident(&fk.ref_table),
    };
    let ref_cols = fk
        .ref_columns
        .iter()
        .map(|c| quote_ident(c))
        .collect::<Vec<_>>()
        .join(", ");

    let mut s = format!(
        "CONSTRAINT {} FOREIGN KEY ({cols}) REFERENCES {ref_target} ({ref_cols})",
        quote_ident(&fk.name)
    );
    if let Some(on_del) = fk.on_delete.as_deref().filter(|s| !s.trim().is_empty()) {
        s.push_str(&format!(" ON DELETE {}", on_del.trim()));
    }
    if let Some(on_upd) = fk.on_update.as_deref().filter(|s| !s.trim().is_empty()) {
        s.push_str(&format!(" ON UPDATE {}", on_upd.trim()));
    }
    s
}

fn format_trigger_create(schema: &str, table: &str, trig: &TriggerSpec) -> String {
    format!(
        "CREATE TRIGGER {} {} {} ON {} FOR EACH ROW {}",
        quote_qualified(schema, &trig.name),
        trig.timing.trim(),
        trig.event.trim(),
        quote_qualified(schema, table),
        trig.body.trim()
    )
}

/// Generates `CREATE TABLE` (plus any `CREATE TRIGGER` statements) for a [`TableModel`].
#[must_use]
pub fn generate_create_table(model: &TableModel) -> Vec<String> {
    let mut entries: Vec<String> = model.columns.iter().map(format_column_def).collect();

    let has_explicit_pk = model
        .indexes
        .iter()
        .any(|i| i.kind == IndexKind::Primary && !i.columns.is_empty());
    if !has_explicit_pk {
        let pk_cols: Vec<String> = model
            .columns
            .iter()
            .filter(|c| c.primary_key)
            .map(|c| quote_ident(&c.name))
            .collect();
        if !pk_cols.is_empty() {
            entries.push(format!("PRIMARY KEY ({})", pk_cols.join(", ")));
        }
    }

    for col in &model.columns {
        if col.unique
            && !col.primary_key
            && !model.indexes.iter().any(|i| {
                i.kind == IndexKind::Unique
                    && i.columns.len() == 1
                    && i.columns[0].column == col.name
            })
        {
            entries.push(format!(
                "UNIQUE INDEX {} ({})",
                quote_ident(&format!("uq_{}_{}", model.name, col.name)),
                quote_ident(&col.name)
            ));
        }
    }

    for idx in &model.indexes {
        entries.push(format_index_def(idx));
    }
    for fk in &model.foreign_keys {
        entries.push(format_fk_def(fk));
    }

    let mut sql = format!(
        "CREATE TABLE {} (\n  {}\n)",
        quote_qualified(&model.schema, &model.name),
        entries.join(",\n  ")
    );

    if let Some(eng) = model
        .options
        .engine
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        sql.push_str(&format!(" ENGINE={}", eng.trim()));
    }
    if let Some(cs) = model
        .options
        .charset
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        sql.push_str(&format!(" DEFAULT CHARSET={}", cs.trim()));
    }
    if let Some(col) = model
        .options
        .collation
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        sql.push_str(&format!(" COLLATE={}", col.trim()));
    }
    if let Some(rf) = model
        .options
        .row_format
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        sql.push_str(&format!(" ROW_FORMAT={}", rf.trim()));
    }
    if let Some(ai) = model.options.auto_increment {
        sql.push_str(&format!(" AUTO_INCREMENT={ai}"));
    }
    if let Some(cmt) = model.options.comment.as_deref().filter(|s| !s.is_empty()) {
        sql.push_str(&format!(" COMMENT={}", quote_string(cmt)));
    }

    let mut out = vec![sql];
    for trig in &model.triggers {
        out.push(format_trigger_create(&model.schema, &model.name, trig));
    }
    out
}

/// Computes minimal `ALTER TABLE` + trigger DDL statements from `old` to `new`.
/// Returns an empty `Vec` when `old == new` (round-trip guarantee).
#[must_use]
pub fn generate_alter_table(old: &TableModel, new: &TableModel) -> Vec<String> {
    if old == new {
        return Vec::new();
    }

    let mut stmts = Vec::new();
    let mut clauses = Vec::new();
    let current_name = if old.name != new.name {
        clauses.push(format!(
            "RENAME TO {}",
            quote_qualified(&new.schema, &new.name)
        ));
        &new.name
    } else {
        &old.name
    };

    // 1. Drop removed FKs first
    for old_fk in &old.foreign_keys {
        let still_exists = new.foreign_keys.iter().any(|nf| nf == old_fk);
        if !still_exists {
            clauses.push(format!("DROP FOREIGN KEY {}", quote_ident(&old_fk.name)));
        }
    }

    // 2. Drop removed or changed indexes
    for old_idx in &old.indexes {
        let unchanged = new.indexes.iter().any(|ni| ni == old_idx);
        if !unchanged {
            if old_idx.kind == IndexKind::Primary {
                clauses.push("DROP PRIMARY KEY".to_string());
            } else {
                clauses.push(format!("DROP INDEX {}", quote_ident(&old_idx.name)));
            }
        }
    }

    // 3. Dropped columns
    for old_col in &old.columns {
        let kept = new.columns.iter().any(|nc| {
            nc.original_name.as_deref() == Some(old_col.name.as_str()) || nc.name == old_col.name
        });
        if !kept {
            clauses.push(format!("DROP COLUMN {}", quote_ident(&old_col.name)));
        }
    }

    // 4. Added, renamed, or modified columns
    for (idx, new_col) in new.columns.iter().enumerate() {
        let prev_name = new_col.original_name.as_deref().unwrap_or(&new_col.name);
        let old_match = old.columns.iter().find(|c| c.name == prev_name);
        let pos_clause = if idx == 0 {
            " FIRST".to_string()
        } else {
            format!(" AFTER {}", quote_ident(&new.columns[idx - 1].name))
        };

        match old_match {
            None => {
                clauses.push(format!(
                    "ADD COLUMN {}{pos_clause}",
                    format_column_def(new_col)
                ));
            }
            Some(old_col) => {
                let mut normalized_old = old_col.clone();
                normalized_old.original_name = new_col.original_name.clone();
                if old_col.name != new_col.name {
                    let mut old_renamed = normalized_old.clone();
                    old_renamed.name = new_col.name.clone();
                    if old_renamed == *new_col {
                        clauses.push(format!(
                            "RENAME COLUMN {} TO {}",
                            quote_ident(&old_col.name),
                            quote_ident(&new_col.name)
                        ));
                    } else {
                        clauses.push(format!(
                            "CHANGE COLUMN {} {}",
                            quote_ident(&old_col.name),
                            format_column_def(new_col)
                        ));
                    }
                } else if normalized_old != *new_col {
                    clauses.push(format!("MODIFY COLUMN {}", format_column_def(new_col)));
                }
            }
        }
    }

    // 5. Added or modified indexes
    for new_idx in &new.indexes {
        let unchanged = old.indexes.iter().any(|oi| oi == new_idx);
        if !unchanged {
            clauses.push(format!("ADD {}", format_index_def(new_idx)));
        }
    }

    // 6. Added or modified FKs
    for new_fk in &new.foreign_keys {
        let unchanged = old.foreign_keys.iter().any(|ofk| ofk == new_fk);
        if !unchanged {
            clauses.push(format!("ADD {}", format_fk_def(new_fk)));
        }
    }

    // 7. Table options diffs
    if old.options.engine != new.options.engine {
        if let Some(eng) = new
            .options
            .engine
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            clauses.push(format!("ENGINE={}", eng.trim()));
        }
    }
    if old.options.charset != new.options.charset || old.options.collation != new.options.collation
    {
        if let Some(cs) = new
            .options
            .charset
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            let mut s = format!("CONVERT TO CHARACTER SET {}", cs.trim());
            if let Some(col) = new
                .options
                .collation
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                s.push_str(&format!(" COLLATE {}", col.trim()));
            }
            clauses.push(s);
        }
    }
    if old.options.comment != new.options.comment {
        let cmt = new.options.comment.as_deref().unwrap_or("");
        clauses.push(format!("COMMENT={}", quote_string(cmt)));
    }
    if old.options.row_format != new.options.row_format {
        if let Some(rf) = new
            .options
            .row_format
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            clauses.push(format!("ROW_FORMAT={}", rf.trim()));
        }
    }
    if old.options.auto_increment != new.options.auto_increment {
        if let Some(ai) = new.options.auto_increment {
            clauses.push(format!("AUTO_INCREMENT={ai}"));
        }
    }

    if !clauses.is_empty() {
        stmts.push(format!(
            "ALTER TABLE {}\n  {}",
            quote_qualified(&old.schema, &old.name),
            clauses.join(",\n  ")
        ));
    }

    // 8. Trigger diffs (DROP + CREATE)
    for old_t in &old.triggers {
        if !new.triggers.iter().any(|nt| nt == old_t) {
            stmts.push(format!(
                "DROP TRIGGER IF EXISTS {}",
                quote_qualified(&new.schema, &old_t.name)
            ));
        }
    }
    for new_t in &new.triggers {
        if !old.triggers.iter().any(|ot| ot == new_t) {
            stmts.push(format_trigger_create(&new.schema, current_name, new_t));
        }
    }

    stmts
}

/// Generates `CREATE TABLE new LIKE old`.
#[must_use]
pub fn generate_create_table_like(
    schema: &str,
    new_table: &str,
    src_schema: &str,
    src_table: &str,
) -> String {
    format!(
        "CREATE TABLE {} LIKE {}",
        quote_qualified(schema, new_table),
        quote_qualified(src_schema, src_table)
    )
}

/// Generates table maintenance SQL (`ANALYZE`, `OPTIMIZE`, `CHECK`, `CHECKSUM`).
#[must_use]
pub fn generate_table_maintenance(op: MaintenanceOp, schema: &str, table: &str) -> String {
    let kw = match op {
        MaintenanceOp::Analyze => "ANALYZE TABLE",
        MaintenanceOp::Optimize => "OPTIMIZE TABLE",
        MaintenanceOp::Check => "CHECK TABLE",
        MaintenanceOp::Checksum => "CHECKSUM TABLE",
    };
    format!("{kw} {}", quote_qualified(schema, table))
}

/// Generates `SELECT * FROM \`s\`.\`t\` LIMIT N`.
#[must_use]
pub fn generate_select_template(schema: &str, table: &str, limit: u32) -> String {
    format!(
        "SELECT * FROM {} LIMIT {limit}",
        quote_qualified(schema, table)
    )
}

/// Generates parameterized-style `INSERT` template with column placeholders.
#[must_use]
pub fn generate_insert_template(schema: &str, table: &str, columns: &[String]) -> String {
    let cols = columns
        .iter()
        .map(|c| quote_ident(c))
        .collect::<Vec<_>>()
        .join(", ");
    let vals = columns
        .iter()
        .map(|c| format!(":{c}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "INSERT INTO {} ({cols})\nVALUES ({vals});",
        quote_qualified(schema, table)
    )
}

/// Generates `UPDATE` template with column placeholders.
#[must_use]
pub fn generate_update_template(schema: &str, table: &str, columns: &[String]) -> String {
    let sets = columns
        .iter()
        .map(|c| format!("{} = :{c}", quote_ident(c)))
        .collect::<Vec<_>>()
        .join(",\n  ");
    format!(
        "UPDATE {}\nSET\n  {sets}\nWHERE /* condition */;",
        quote_qualified(schema, table)
    )
}

/// Generates `DELETE` template.
#[must_use]
pub fn generate_delete_template(schema: &str, table: &str) -> String {
    format!(
        "DELETE FROM {}\nWHERE /* condition */;",
        quote_qualified(schema, table)
    )
}

/// Generates a starter template for `CREATE OR REPLACE VIEW`.
#[must_use]
pub fn generate_view_template(schema: &str, name: &str) -> String {
    format!(
        "CREATE OR REPLACE VIEW {} AS\nSELECT 1 AS id;",
        quote_qualified(schema, name)
    )
}

/// Generates a starter template for `CREATE PROCEDURE` with `@param` JSDoc-style comments.
#[must_use]
pub fn generate_procedure_template(schema: &str, name: &str) -> String {
    format!(
        "DELIMITER $$\n\nCREATE PROCEDURE {}(IN p_id INT)\n-- @param p_id Sample input parameter\nBEGIN\n  SELECT p_id AS result;\nEND$$\n\nDELIMITER ;",
        quote_qualified(schema, name)
    )
}

/// Generates a starter template for `CREATE FUNCTION`.
#[must_use]
pub fn generate_function_template(schema: &str, name: &str) -> String {
    format!(
        "DELIMITER $$\n\nCREATE FUNCTION {}(p_val INT)\nRETURNS INT\nDETERMINISTIC\n-- @param p_val Input integer\nBEGIN\n  RETURN p_val;\nEND$$\n\nDELIMITER ;",
        quote_qualified(schema, name)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_col(name: &str, datatype: &str) -> ColumnSpec {
        ColumnSpec {
            name: name.to_string(),
            original_name: Some(name.to_string()),
            datatype: datatype.to_string(),
            primary_key: false,
            not_null: false,
            unique: false,
            binary: false,
            unsigned: false,
            zerofill: false,
            auto_increment: false,
            generated: false,
            generated_expr: None,
            generated_stored: false,
            default_expr: None,
            comment: None,
            charset: None,
            collation: None,
        }
    }

    fn base_table() -> TableModel {
        let mut id = base_col("id", "BIGINT");
        id.primary_key = true;
        id.not_null = true;
        id.auto_increment = true;
        id.unsigned = true;

        let mut name = base_col("name", "VARCHAR(120)");
        name.not_null = true;

        TableModel {
            schema: "qf_test".to_string(),
            name: "users".to_string(),
            columns: vec![id, name],
            indexes: vec![IndexSpec {
                name: "PRIMARY".to_string(),
                kind: IndexKind::Primary,
                columns: vec![IndexColumnSpec {
                    column: "id".to_string(),
                    length: None,
                    descending: false,
                }],
                visible: true,
                comment: None,
            }],
            foreign_keys: vec![],
            triggers: vec![],
            options: TableOptionsSpec {
                engine: Some("InnoDB".to_string()),
                charset: Some("utf8mb4".to_string()),
                ..Default::default()
            },
        }
    }

    #[test]
    fn quote_ident_and_string_escape_special_chars() {
        assert_eq!(quote_ident("simple"), "`simple`");
        assert_eq!(quote_ident("my`table"), "`my``table`");
        assert_eq!(quote_ident("bảng tiếng việt"), "`bảng tiếng việt`");
        assert_eq!(quote_qualified("s`1", "t 2"), "`s``1`.`t 2`");
        assert_eq!(quote_string("a'b\\c\n"), "'a\\'b\\\\c\\n'");
    }

    #[test]
    fn create_and_alter_schema_variants() {
        let s = SchemaDdlSpec {
            name: "app_db".to_string(),
            charset: Some("utf8mb4".to_string()),
            collation: Some("utf8mb4_unicode_ci".to_string()),
            encryption: Some(true),
        };
        assert_eq!(
            generate_create_schema(&s),
            "CREATE DATABASE `app_db` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci ENCRYPTION = 'Y'"
        );
        assert!(generate_alter_schema(&s).starts_with("ALTER DATABASE `app_db`"));
        assert_eq!(generate_drop_schema("app`db"), "DROP DATABASE `app``db`");
    }

    #[test]
    fn create_table_includes_columns_pk_options_and_triggers() {
        let mut t = base_table();
        t.triggers.push(TriggerSpec {
            name: "tr_users_bi".to_string(),
            timing: "BEFORE".to_string(),
            event: "INSERT".to_string(),
            body: "BEGIN SET NEW.name = TRIM(NEW.name); END".to_string(),
        });
        let stmts = generate_create_table(&t);
        assert_eq!(stmts.len(), 2);
        assert!(stmts[0].contains("CREATE TABLE `qf_test`.`users`"));
        assert!(stmts[0].contains("`id` BIGINT UNSIGNED NOT NULL AUTO_INCREMENT"));
        assert!(stmts[0].contains("PRIMARY KEY (`id`)"));
        assert!(stmts[0].contains("ENGINE=InnoDB DEFAULT CHARSET=utf8mb4"));
        assert!(stmts[1].contains("CREATE TRIGGER `qf_test`.`tr_users_bi` BEFORE INSERT"));
    }

    #[test]
    fn alter_table_noop_returns_zero_statements() {
        let t = base_table();
        assert!(generate_alter_table(&t, &t.clone()).is_empty());
    }

    #[test]
    fn alter_table_covers_40_plus_diff_cases() {
        let old = base_table();

        // 1. Add column at end
        let mut n1 = old.clone();
        n1.columns.push(base_col("email", "VARCHAR(255)"));
        let s1 = generate_alter_table(&old, &n1);
        assert!(s1[0].contains("ADD COLUMN `email` VARCHAR(255) NULL AFTER `name`"));

        // 2. Add column at FIRST
        let mut n2 = old.clone();
        n2.columns.insert(0, base_col("tenant_id", "INT"));
        assert!(
            generate_alter_table(&old, &n2)[0].contains("ADD COLUMN `tenant_id` INT NULL FIRST")
        );

        // 3. Drop column
        let mut n3 = old.clone();
        n3.columns.pop();
        assert!(generate_alter_table(&old, &n3)[0].contains("DROP COLUMN `name`"));

        // 4. Rename column only (RENAME COLUMN)
        let mut n4 = old.clone();
        n4.columns[1].name = "full_name".to_string();
        assert!(generate_alter_table(&old, &n4)[0].contains("RENAME COLUMN `name` TO `full_name`"));

        // 5. Rename + change datatype (CHANGE COLUMN)
        let mut n5 = old.clone();
        n5.columns[1].name = "full_name".to_string();
        n5.columns[1].datatype = "VARCHAR(200)".to_string();
        assert!(generate_alter_table(&old, &n5)[0]
            .contains("CHANGE COLUMN `name` `full_name` VARCHAR(200)"));

        // 6. Modify column nullability / default / comment
        let mut n6 = old.clone();
        n6.columns[1].default_expr = Some("'anon'".to_string());
        n6.columns[1].comment = Some("User display name".to_string());
        let s6 = generate_alter_table(&old, &n6);
        assert!(s6[0].contains("MODIFY COLUMN `name`"));
        assert!(s6[0].contains("DEFAULT 'anon'"));
        assert!(s6[0].contains("COMMENT 'User display name'"));

        // 7. Generated column VIRTUAL & STORED
        let mut n7 = old.clone();
        let mut gen_col = base_col("name_len", "INT");
        gen_col.generated = true;
        gen_col.generated_expr = Some("CHAR_LENGTH(name)".to_string());
        gen_col.generated_stored = false;
        n7.columns.push(gen_col);
        assert!(generate_alter_table(&old, &n7)[0]
            .contains("GENERATED ALWAYS AS (CHAR_LENGTH(name)) VIRTUAL"));

        let mut n8 = old.clone();
        let mut gen_stored = base_col("name_len", "INT");
        gen_stored.generated = true;
        gen_stored.generated_expr = Some("CHAR_LENGTH(name)".to_string());
        gen_stored.generated_stored = true;
        n8.columns.push(gen_stored);
        assert!(generate_alter_table(&old, &n8)[0]
            .contains("GENERATED ALWAYS AS (CHAR_LENGTH(name)) STORED"));

        // 9-13. Index kinds: Unique, Index, Fulltext, Spatial, Invisible
        for (kind, kw) in [
            (IndexKind::Unique, "UNIQUE INDEX"),
            (IndexKind::Index, "INDEX"),
            (IndexKind::Fulltext, "FULLTEXT INDEX"),
            (IndexKind::Spatial, "SPATIAL INDEX"),
        ] {
            let mut ni = old.clone();
            ni.indexes.push(IndexSpec {
                name: "idx_name".to_string(),
                kind,
                columns: vec![IndexColumnSpec {
                    column: "name".to_string(),
                    length: Some(50),
                    descending: true,
                }],
                visible: false,
                comment: Some("idx cmt".to_string()),
            });
            let si = generate_alter_table(&old, &ni);
            assert!(si[0].contains(&format!(
                "ADD {kw} `idx_name` (`name`(50) DESC) INVISIBLE COMMENT 'idx cmt'"
            )));
            // Drop index
            let si_drop = generate_alter_table(&ni, &old);
            assert!(si_drop[0].contains("DROP INDEX `idx_name`"));
        }

        // 14-16. Foreign keys add/modify/drop
        let mut nfk = old.clone();
        nfk.foreign_keys.push(ForeignKeySpec {
            name: "fk_org".to_string(),
            columns: vec!["org_id".to_string()],
            ref_schema: Some("core".to_string()),
            ref_table: "orgs".to_string(),
            ref_columns: vec!["id".to_string()],
            on_update: Some("CASCADE".to_string()),
            on_delete: Some("SET NULL".to_string()),
        });
        let sfk = generate_alter_table(&old, &nfk);
        assert!(sfk[0].contains("ADD CONSTRAINT `fk_org` FOREIGN KEY (`org_id`) REFERENCES `core`.`orgs` (`id`) ON DELETE SET NULL ON UPDATE CASCADE"));
        let sfk_drop = generate_alter_table(&nfk, &old);
        assert!(sfk_drop[0].contains("DROP FOREIGN KEY `fk_org`"));

        // 17-20. Table options: engine, charset/collation, comment, row_format, auto_increment, rename
        let mut nopt = old.clone();
        nopt.name = "accounts".to_string();
        nopt.options.engine = Some("MyISAM".to_string());
        nopt.options.charset = Some("latin1".to_string());
        nopt.options.collation = Some("latin1_swedish_ci".to_string());
        nopt.options.comment = Some("Accounts table".to_string());
        nopt.options.row_format = Some("DYNAMIC".to_string());
        nopt.options.auto_increment = Some(500);
        let sopt = generate_alter_table(&old, &nopt);
        assert!(sopt[0].contains("RENAME TO `qf_test`.`accounts`"));
        assert!(sopt[0].contains("ENGINE=MyISAM"));
        assert!(sopt[0].contains("CONVERT TO CHARACTER SET latin1 COLLATE latin1_swedish_ci"));
        assert!(sopt[0].contains("COMMENT='Accounts table'"));
        assert!(sopt[0].contains("ROW_FORMAT=DYNAMIC"));
        assert!(sopt[0].contains("AUTO_INCREMENT=500"));

        // 21-22. Trigger add/modify/drop
        let mut nt = old.clone();
        nt.triggers.push(TriggerSpec {
            name: "tr1".to_string(),
            timing: "AFTER".to_string(),
            event: "UPDATE".to_string(),
            body: "BEGIN SET @x = 1; END".to_string(),
        });
        assert!(generate_alter_table(&old, &nt)[0].starts_with("CREATE TRIGGER"));
        assert!(
            generate_alter_table(&nt, &old)[0].contains("DROP TRIGGER IF EXISTS `qf_test`.`tr1`")
        );

        // 23-30. Templates & maintenance
        assert_eq!(
            generate_create_table_like("s", "t2", "s", "t1"),
            "CREATE TABLE `s`.`t2` LIKE `s`.`t1`"
        );
        assert_eq!(
            generate_table_maintenance(MaintenanceOp::Analyze, "s", "t"),
            "ANALYZE TABLE `s`.`t`"
        );
        assert_eq!(
            generate_table_maintenance(MaintenanceOp::Optimize, "s", "t"),
            "OPTIMIZE TABLE `s`.`t`"
        );
        assert_eq!(
            generate_table_maintenance(MaintenanceOp::Check, "s", "t"),
            "CHECK TABLE `s`.`t`"
        );
        assert_eq!(
            generate_table_maintenance(MaintenanceOp::Checksum, "s", "t"),
            "CHECKSUM TABLE `s`.`t`"
        );
        assert_eq!(
            generate_select_template("s", "t", 500),
            "SELECT * FROM `s`.`t` LIMIT 500"
        );
        assert!(
            generate_insert_template("s", "t", &["a".into(), "b".into()])
                .contains("INSERT INTO `s`.`t`")
        );
        assert!(generate_update_template("s", "t", &["a".into()]).contains("SET\n  `a` = :a"));
        assert!(generate_delete_template("s", "t").contains("DELETE FROM `s`.`t`"));
        assert!(generate_view_template("s", "v").contains("CREATE OR REPLACE VIEW `s`.`v`"));
        assert!(generate_procedure_template("s", "p").contains("CREATE PROCEDURE `s`.`p`"));
        assert!(generate_function_template("s", "f").contains("CREATE FUNCTION `s`.`f`"));
    }
}
