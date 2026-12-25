//! Cursor-aware SQL completion context analyzer (`P5-T09`).

use crate::lexer::{Lexer, SqlMode, Token, TokenKind};
use crate::splitter::statement_at;

/// A table or CTE reference discovered in the current SQL statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRef {
    pub schema: Option<String>,
    pub table: String,
    pub alias: Option<String>,
}

/// Semantic completion scope at the cursor position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionScope {
    /// Suggest table/view names (optionally filtered to `schema_prefix`).
    Table { schema_prefix: Option<String> },
    /// Suggest column names (optionally scoped to `qualifier` alias/table).
    Column {
        qualifier: Option<String>,
        tables_in_scope: Vec<TableRef>,
    },
    /// Suggest schema/database names (e.g. after `USE`).
    Schema,
    /// Suggest stored procedures/functions (e.g. after `CALL`).
    Routine,
    /// General SQL keywords, functions, snippets, and in-scope tables/columns.
    General { tables_in_scope: Vec<TableRef> },
}

/// Output of analyzing the SQL text around `cursor_offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlContext {
    pub scope: CompletionScope,
    pub prefix: String,
    pub replace_start: usize,
    pub replace_end: usize,
}

/// Analyzes `sql` at byte offset `cursor_offset` to determine what completions apply.
#[must_use]
pub fn analyze_context(sql: &str, cursor_offset: usize, mode: SqlMode) -> SqlContext {
    let cursor = cursor_offset.min(sql.len());
    let (stmt_text, stmt_start) = match statement_at(sql, cursor, mode) {
        Some(stmt) if cursor >= stmt.range.start => {
            (&sql[stmt.range.start..cursor], stmt.range.start)
        }
        _ => ("", cursor),
    };

    let before = stmt_text;
    let tokens_all = lex_non_trivia(&sql[stmt_start..], mode);
    let tables_in_scope = extract_table_refs(&tokens_all);

    let (prefix, replace_start_rel, dot_qualifier) = extract_prefix_and_dot(before);
    let replace_start = stmt_start + replace_start_rel;
    let replace_end = cursor;

    // 1. Explicit `qualifier.` completion
    if let Some(qual) = dot_qualifier {
        let matched = tables_in_scope
            .iter()
            .any(|t| matches_table_or_alias(t, &qual));
        let scope = if matched {
            CompletionScope::Column {
                qualifier: Some(qual),
                tables_in_scope,
            }
        } else {
            // Could be `schema.` before table name, or `table.` if table wasn't parsed in FROM yet
            let prev_kw = last_clause_keyword(before, mode);
            if matches!(
                prev_kw.as_deref(),
                Some(
                    "FROM"
                        | "JOIN"
                        | "INTO"
                        | "UPDATE"
                        | "TABLE"
                        | "DESCRIBE"
                        | "DESC"
                        | "TRUNCATE"
                )
            ) {
                CompletionScope::Table {
                    schema_prefix: Some(qual),
                }
            } else {
                CompletionScope::Column {
                    qualifier: Some(qual),
                    tables_in_scope,
                }
            }
        };
        return SqlContext {
            scope,
            prefix,
            replace_start,
            replace_end,
        };
    }

    // 2. Check `INSERT INTO tbl (` column list
    let tokens_before = lex_non_trivia(&before[..replace_start_rel], mode);
    if let Some(insert_tbl) = detect_insert_column_list(&tokens_before) {
        return SqlContext {
            scope: CompletionScope::Column {
                qualifier: None,
                tables_in_scope: vec![insert_tbl],
            },
            prefix,
            replace_start,
            replace_end,
        };
    }

    // 3. Clause keyword before cursor
    let clause = last_significant_clause(&tokens_before);
    let scope = match clause.as_deref() {
        Some("USE") => CompletionScope::Schema,
        Some("CALL") => CompletionScope::Routine,
        Some("FROM" | "JOIN" | "INTO" | "UPDATE" | "TABLE" | "TRUNCATE" | "DESCRIBE" | "DESC") => {
            CompletionScope::Table {
                schema_prefix: None,
            }
        }
        Some(
            "SELECT" | "WHERE" | "ON" | "SET" | "BY" | "HAVING" | "AND" | "OR" | "WHEN" | "THEN"
            | "ELSE" | "CASE" | "DISTINCT" | "RETURNING",
        ) => CompletionScope::Column {
            qualifier: None,
            tables_in_scope,
        },
        _ => CompletionScope::General { tables_in_scope },
    };

    SqlContext {
        scope,
        prefix,
        replace_start,
        replace_end,
    }
}

fn lex_non_trivia(sql: &str, mode: SqlMode) -> Vec<Token<'_>> {
    let mut lexer = Lexer::new(sql, mode);
    let mut out = Vec::new();
    while let Some(tok) = lexer.next_token() {
        if !tok.kind.is_trivia() {
            out.push(tok);
        }
    }
    out
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80
}

fn strip_backticks(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].replace("``", "`")
    } else {
        trimmed.trim_start_matches('`').to_string()
    }
}

fn extract_prefix_and_dot(before: &str) -> (String, usize, Option<String>) {
    let bytes = before.as_bytes();
    let mut i = bytes.len();

    // Scan backwards over current identifier (or open backtick)
    while i > 0 && is_word_byte(bytes[i - 1]) {
        i -= 1;
    }
    let mut replace_start = i;
    if replace_start > 0 && bytes[replace_start - 1] == b'`' {
        replace_start -= 1;
    }
    let prefix = strip_backticks(&before[replace_start..]);

    // Check for preceding `.`
    let mut j = replace_start;
    while j > 0 && bytes[j - 1].is_ascii_whitespace() {
        j -= 1;
    }
    if j > 0 && bytes[j - 1] == b'.' {
        let mut q_end = j - 1;
        while q_end > 0 && bytes[q_end - 1].is_ascii_whitespace() {
            q_end -= 1;
        }
        if q_end > 0 && bytes[q_end - 1] == b'`' {
            let mut q_start = q_end - 1;
            while q_start > 0 {
                q_start -= 1;
                if bytes[q_start] == b'`' {
                    let qual = strip_backticks(&before[q_start..q_end]);
                    return (prefix, replace_start, Some(qual));
                }
            }
        } else {
            let mut q_start = q_end;
            while q_start > 0 && is_word_byte(bytes[q_start - 1]) {
                q_start -= 1;
            }
            if q_start < q_end {
                let qual = before[q_start..q_end].to_string();
                return (prefix, replace_start, Some(qual));
            }
        }
    }

    (prefix, replace_start, None)
}

fn is_ident_like(tok: &Token<'_>) -> bool {
    matches!(tok.kind, TokenKind::Ident | TokenKind::QuotedIdent)
}

fn is_kw_eq(tok: &Token<'_>, kw: &str) -> bool {
    matches!(tok.kind, TokenKind::Keyword | TokenKind::Ident) && tok.text.eq_ignore_ascii_case(kw)
}

fn is_clause_boundary(tok: &Token<'_>) -> bool {
    if tok.kind == TokenKind::Punctuation && matches!(tok.text, "," | ";" | "(" | ")") {
        return true;
    }
    matches!(
        tok.text.to_ascii_uppercase().as_str(),
        "SELECT"
            | "FROM"
            | "WHERE"
            | "JOIN"
            | "INNER"
            | "LEFT"
            | "RIGHT"
            | "CROSS"
            | "FULL"
            | "OUTER"
            | "NATURAL"
            | "STRAIGHT_JOIN"
            | "ON"
            | "USING"
            | "GROUP"
            | "ORDER"
            | "HAVING"
            | "LIMIT"
            | "OFFSET"
            | "UNION"
            | "SET"
            | "VALUES"
            | "INTO"
            | "FOR"
            | "LOCK"
            | "WINDOW"
            | "AS"
    )
}

fn extract_table_refs(tokens: &[Token<'_>]) -> Vec<TableRef> {
    let mut refs = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        let tok = &tokens[i];
        // Handle CTE `WITH name AS (...)` or `, name AS (...)`
        if is_kw_eq(tok, "WITH") {
            let mut j = i + 1;
            if tokens.get(j).is_some_and(|t| is_kw_eq(t, "RECURSIVE")) {
                j += 1;
            }
            while j < tokens.len() {
                if let Some(name_tok) = tokens.get(j) {
                    if is_ident_like(name_tok)
                        && tokens.get(j + 1).is_some_and(|t| is_kw_eq(t, "AS"))
                    {
                        refs.push(TableRef {
                            schema: None,
                            table: strip_backticks(name_tok.text),
                            alias: None,
                        });
                        // Skip over `AS (...)`
                        j += 2;
                        if tokens.get(j).is_some_and(|t| t.text == "(") {
                            let mut d = 0usize;
                            while j < tokens.len() {
                                if tokens[j].text == "(" {
                                    d += 1;
                                } else if tokens[j].text == ")" {
                                    d = d.saturating_sub(1);
                                    if d == 0 {
                                        j += 1;
                                        break;
                                    }
                                }
                                j += 1;
                            }
                            if tokens.get(j).is_some_and(|t| t.text == ",") {
                                j += 1;
                                continue;
                            }
                        }
                    }
                }
                break;
            }
        }

        let is_table_kw = is_kw_eq(tok, "FROM")
            || is_kw_eq(tok, "JOIN")
            || is_kw_eq(tok, "UPDATE")
            || is_kw_eq(tok, "INTO");

        if is_table_kw {
            let mut j = i + 1;
            loop {
                if j >= tokens.len() {
                    break;
                }
                // Subquery `(SELECT ...)` [AS] alias
                if tokens[j].text == "(" {
                    let mut d = 0usize;
                    while j < tokens.len() {
                        if tokens[j].text == "(" {
                            d += 1;
                        } else if tokens[j].text == ")" {
                            d = d.saturating_sub(1);
                            if d == 0 {
                                j += 1;
                                break;
                            }
                        }
                        j += 1;
                    }
                    if tokens.get(j).is_some_and(|t| is_kw_eq(t, "AS")) {
                        j += 1;
                    }
                    if let Some(alias_tok) = tokens.get(j) {
                        if is_ident_like(alias_tok) && !is_clause_boundary(alias_tok) {
                            let alias = strip_backticks(alias_tok.text);
                            refs.push(TableRef {
                                schema: None,
                                table: alias.clone(),
                                alias: Some(alias),
                            });
                            j += 1;
                        }
                    }
                } else if is_ident_like(&tokens[j]) {
                    let first = strip_backticks(tokens[j].text);
                    j += 1;
                    let (schema, table) = if tokens.get(j).is_some_and(|t| t.text == ".") {
                        if tokens.get(j + 1).is_some_and(is_ident_like) {
                            let tbl = strip_backticks(tokens[j + 1].text);
                            j += 2;
                            (Some(first), tbl)
                        } else {
                            // Incomplete `schema.` at cursor — do not register schema as a table
                            j += 1;
                            continue;
                        }
                    } else {
                        (None, first)
                    };

                    if tokens.get(j).is_some_and(|t| is_kw_eq(t, "AS")) {
                        j += 1;
                    }
                    let alias = if let Some(cand) = tokens.get(j) {
                        if is_ident_like(cand) && !is_clause_boundary(cand) {
                            j += 1;
                            Some(strip_backticks(cand.text))
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    refs.push(TableRef {
                        schema,
                        table,
                        alias,
                    });
                } else {
                    break;
                }

                // Comma-separated join `FROM a, b`
                if tokens.get(j).is_some_and(|t| t.text == ",") {
                    j += 1;
                    continue;
                }
                break;
            }
        }

        i += 1;
    }

    refs
}

fn matches_table_or_alias(t: &TableRef, q: &str) -> bool {
    if let Some(alias) = &t.alias {
        if alias.eq_ignore_ascii_case(q) {
            return true;
        }
    }
    t.table.eq_ignore_ascii_case(q)
}

fn detect_insert_column_list(tokens_before: &[Token<'_>]) -> Option<TableRef> {
    // Pattern: INSERT [IGNORE] INTO [schema.]table ( ... (unclosed paren)
    let mut depth = 0i32;
    let mut open_idx: Option<usize> = None;
    for (idx, tok) in tokens_before.iter().enumerate() {
        if tok.text == "(" {
            depth += 1;
            open_idx = Some(idx);
        } else if tok.text == ")" {
            depth -= 1;
            if depth <= 0 {
                open_idx = None;
            }
        }
    }
    let lparen = open_idx?;
    if depth <= 0 || lparen < 2 {
        return None;
    }

    // Look back before lparen for `[schema.]table` preceded by `INTO`
    let table_tok = tokens_before.get(lparen - 1)?;
    if !is_ident_like(table_tok) {
        return None;
    }
    let table = strip_backticks(table_tok.text);

    if lparen >= 4
        && tokens_before.get(lparen - 2).is_some_and(|t| t.text == ".")
        && tokens_before.get(lparen - 3).is_some_and(is_ident_like)
        && tokens_before
            .get(lparen - 4)
            .is_some_and(|t| is_kw_eq(t, "INTO"))
    {
        let schema = strip_backticks(tokens_before[lparen - 3].text);
        return Some(TableRef {
            schema: Some(schema),
            table,
            alias: None,
        });
    }

    if tokens_before
        .get(lparen - 2)
        .is_some_and(|t| is_kw_eq(t, "INTO"))
    {
        return Some(TableRef {
            schema: None,
            table,
            alias: None,
        });
    }

    None
}

fn last_significant_clause(tokens: &[Token<'_>]) -> Option<String> {
    for tok in tokens.iter().rev() {
        if matches!(tok.kind, TokenKind::Keyword | TokenKind::Ident) {
            let up = tok.text.to_ascii_uppercase();
            if matches!(
                up.as_str(),
                "SELECT"
                    | "FROM"
                    | "JOIN"
                    | "INTO"
                    | "UPDATE"
                    | "TABLE"
                    | "TRUNCATE"
                    | "DESCRIBE"
                    | "DESC"
                    | "USE"
                    | "CALL"
                    | "WHERE"
                    | "ON"
                    | "SET"
                    | "BY"
                    | "HAVING"
                    | "AND"
                    | "OR"
                    | "WHEN"
                    | "THEN"
                    | "ELSE"
                    | "CASE"
                    | "DISTINCT"
                    | "RETURNING"
                    | "VALUES"
                    | "LIMIT"
            ) {
                return Some(up);
            }
        }
    }
    None
}

fn last_clause_keyword(before: &str, mode: SqlMode) -> Option<String> {
    let tokens = lex_non_trivia(before, mode);
    last_significant_clause(&tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze_at_marker(sql_with_marker: &str) -> SqlContext {
        let pos = sql_with_marker.find('|').expect("marker | required");
        let sql = format!("{}{}", &sql_with_marker[..pos], &sql_with_marker[pos + 1..]);
        analyze_context(&sql, pos, SqlMode::default())
    }

    #[test]
    fn c01_after_from_suggests_table() {
        let ctx = analyze_at_marker("SELECT * FROM |");
        assert!(matches!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: None
            }
        ));
    }

    #[test]
    fn c02_after_from_with_prefix() {
        let ctx = analyze_at_marker("SELECT * FROM ord|");
        assert!(matches!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: None
            }
        ));
        assert_eq!(ctx.prefix, "ord");
    }

    #[test]
    fn c03_after_from_schema_dot() {
        let ctx = analyze_at_marker("SELECT * FROM qf_test.|");
        assert_eq!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: Some("qf_test".into())
            }
        );
    }

    #[test]
    fn c04_after_from_schema_dot_prefix() {
        let ctx = analyze_at_marker("SELECT * FROM qf_test.ord|");
        assert_eq!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: Some("qf_test".into())
            }
        );
        assert_eq!(ctx.prefix, "ord");
    }

    #[test]
    fn c05_after_join_suggests_table() {
        let ctx = analyze_at_marker("SELECT * FROM users u LEFT JOIN |");
        assert!(matches!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: None
            }
        ));
    }

    #[test]
    fn c06_after_inner_join_schema_dot() {
        let ctx = analyze_at_marker("SELECT * FROM users INNER JOIN sales.o|");
        assert_eq!(
            ctx.scope,
            CompletionScope::Table {
                schema_prefix: Some("sales".into())
            }
        );
        assert_eq!(ctx.prefix, "o");
    }

    #[test]
    fn c07_after_update_suggests_table() {
        let ctx = analyze_at_marker("UPDATE us|");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
        assert_eq!(ctx.prefix, "us");
    }

    #[test]
    fn c08_after_into_suggests_table() {
        let ctx = analyze_at_marker("INSERT INTO us|");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c09_after_truncate_table_suggests_table() {
        let ctx = analyze_at_marker("TRUNCATE TABLE |");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c10_after_describe_suggests_table() {
        let ctx = analyze_at_marker("DESCRIBE ord|");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c11_after_use_suggests_schema() {
        let ctx = analyze_at_marker("USE qf_|");
        assert_eq!(ctx.scope, CompletionScope::Schema);
        assert_eq!(ctx.prefix, "qf_");
    }

    #[test]
    fn c12_after_call_suggests_routine() {
        let ctx = analyze_at_marker("CALL sp_|");
        assert_eq!(ctx.scope, CompletionScope::Routine);
        assert_eq!(ctx.prefix, "sp_");
    }

    #[test]
    fn c13_select_list_suggests_columns_from_from_table() {
        let ctx = analyze_at_marker("SELECT | FROM users");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert!(qualifier.is_none());
                assert_eq!(tables_in_scope.len(), 1);
                assert_eq!(tables_in_scope[0].table, "users");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c14_select_alias_dot_resolves_to_table() {
        let ctx = analyze_at_marker("SELECT u.| FROM users u");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("u"));
                assert_eq!(tables_in_scope[0].table, "users");
                assert_eq!(tables_in_scope[0].alias.as_deref(), Some("u"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c15_select_table_dot_resolves() {
        let ctx = analyze_at_marker("SELECT users.em| FROM users");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("users"));
                assert_eq!(ctx.prefix, "em");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c16_where_clause_columns() {
        let ctx = analyze_at_marker("SELECT * FROM orders o WHERE o.st|");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("o"));
                assert_eq!(tables_in_scope[0].table, "orders");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c17_where_and_columns() {
        let ctx = analyze_at_marker("SELECT * FROM orders WHERE id > 1 AND |");
        assert!(matches!(
            ctx.scope,
            CompletionScope::Column {
                qualifier: None,
                ..
            }
        ));
    }

    #[test]
    fn c18_where_or_columns() {
        let ctx = analyze_at_marker("SELECT * FROM orders WHERE id = 1 OR st|");
        assert!(matches!(
            ctx.scope,
            CompletionScope::Column {
                qualifier: None,
                ..
            }
        ));
        assert_eq!(ctx.prefix, "st");
    }

    #[test]
    fn c19_multi_join_tables_in_scope() {
        let ctx = analyze_at_marker(
            "SELECT * FROM users u JOIN orders o ON o.user_id = u.id JOIN items i ON i.|",
        );
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("i"));
                assert_eq!(tables_in_scope.len(), 3);
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c20_join_on_clause() {
        let ctx = analyze_at_marker("SELECT * FROM users u JOIN orders o ON |");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope.len(), 2);
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c21_order_by_clause() {
        let ctx = analyze_at_marker("SELECT id, name FROM users ORDER BY |");
        assert!(matches!(ctx.scope, CompletionScope::Column { .. }));
    }

    #[test]
    fn c22_group_by_clause() {
        let ctx = analyze_at_marker("SELECT status, COUNT(*) FROM orders GROUP BY st|");
        assert!(matches!(ctx.scope, CompletionScope::Column { .. }));
        assert_eq!(ctx.prefix, "st");
    }

    #[test]
    fn c23_having_clause() {
        let ctx =
            analyze_at_marker("SELECT status, COUNT(*) c FROM orders GROUP BY status HAVING |");
        assert!(matches!(ctx.scope, CompletionScope::Column { .. }));
    }

    #[test]
    fn c24_update_set_clause() {
        let ctx = analyze_at_marker("UPDATE users SET em|");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope[0].table, "users");
                assert_eq!(ctx.prefix, "em");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c25_insert_into_column_list() {
        let ctx = analyze_at_marker("INSERT INTO users (name, em|)");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope.len(), 1);
                assert_eq!(tables_in_scope[0].table, "users");
                assert_eq!(ctx.prefix, "em");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c26_insert_into_qualified_table_column_list() {
        let ctx = analyze_at_marker("INSERT INTO app.users (|)");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope[0].schema.as_deref(), Some("app"));
                assert_eq!(tables_in_scope[0].table, "users");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c27_backticked_table_and_alias() {
        let ctx = analyze_at_marker("SELECT b.| FROM `bảng đặc biệt` AS b");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("b"));
                assert_eq!(tables_in_scope[0].table, "bảng đặc biệt");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c28_backticked_alias_dot() {
        let ctx = analyze_at_marker("SELECT `my alias`.col| FROM users `my alias`");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("my alias"));
                assert_eq!(ctx.prefix, "col");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c29_backticked_column_prefix() {
        let ctx = analyze_at_marker("SELECT `user_| FROM users");
        assert_eq!(ctx.prefix, "user_");
    }

    #[test]
    fn c30_cte_in_scope() {
        let ctx = analyze_at_marker(
            "WITH active_users AS (SELECT id FROM users) SELECT * FROM active_users au WHERE au.|",
        );
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("au"));
                assert!(tables_in_scope.iter().any(|t| t.table == "active_users"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c31_multiple_ctes() {
        let ctx = analyze_at_marker(
            "WITH c1 AS (SELECT 1), c2 AS (SELECT 2) SELECT c1.| FROM c1 JOIN c2 ON 1=1",
        );
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("c1"));
                assert!(tables_in_scope.iter().any(|t| t.table == "c1"));
                assert!(tables_in_scope.iter().any(|t| t.table == "c2"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c32_subquery_alias_in_from() {
        let ctx = analyze_at_marker("SELECT sub.| FROM (SELECT id FROM users) sub");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("sub"));
                assert!(tables_in_scope
                    .iter()
                    .any(|t| t.alias.as_deref() == Some("sub")));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c33_multi_schema_table_ref() {
        let ctx = analyze_at_marker("SELECT o.| FROM sales.orders o JOIN hr.employees e ON 1=1");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("o"));
                assert_eq!(tables_in_scope[0].schema.as_deref(), Some("sales"));
                assert_eq!(tables_in_scope[0].table, "orders");
                assert_eq!(tables_in_scope[1].schema.as_deref(), Some("hr"));
                assert_eq!(tables_in_scope[1].table, "employees");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c34_comma_separated_from_tables() {
        let ctx = analyze_at_marker("SELECT | FROM users u, orders o");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope.len(), 2);
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c35_empty_editor_general_scope() {
        let ctx = analyze_at_marker("|");
        assert!(matches!(ctx.scope, CompletionScope::General { .. }));
    }

    #[test]
    fn c36_partial_keyword_general_scope() {
        let ctx = analyze_at_marker("sel|");
        assert!(matches!(ctx.scope, CompletionScope::General { .. }));
        assert_eq!(ctx.prefix, "sel");
    }

    #[test]
    fn c37_second_statement_uses_second_statement_tables() {
        let ctx = analyze_at_marker("SELECT * FROM users; SELECT | FROM orders");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope.len(), 1);
                assert_eq!(tables_in_scope[0].table, "orders");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c38_case_when_then_else_column() {
        for q in [
            "SELECT CASE WHEN | FROM users",
            "SELECT CASE WHEN active = 1 THEN | FROM users",
            "SELECT CASE WHEN active = 1 THEN 1 ELSE | FROM users",
        ] {
            let ctx = analyze_at_marker(q);
            assert!(
                matches!(ctx.scope, CompletionScope::Column { .. }),
                "failed for {q}"
            );
        }
    }

    #[test]
    fn c39_distinct_column() {
        let ctx = analyze_at_marker("SELECT DISTINCT em| FROM users");
        assert!(matches!(ctx.scope, CompletionScope::Column { .. }));
        assert_eq!(ctx.prefix, "em");
    }

    #[test]
    fn c40_delete_from_table() {
        let ctx = analyze_at_marker("DELETE FROM ord|");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
        assert_eq!(ctx.prefix, "ord");
    }

    #[test]
    fn c41_delete_from_where() {
        let ctx = analyze_at_marker("DELETE FROM orders WHERE st|");
        assert!(matches!(ctx.scope, CompletionScope::Column { .. }));
        assert_eq!(ctx.prefix, "st");
    }

    #[test]
    fn c42_right_join_and_cross_join() {
        for j in ["RIGHT JOIN", "CROSS JOIN", "STRAIGHT_JOIN", "NATURAL JOIN"] {
            let sql = format!("SELECT * FROM a {j} |");
            let ctx = analyze_at_marker(&sql);
            assert!(
                matches!(ctx.scope, CompletionScope::Table { .. }),
                "failed for {j}"
            );
        }
    }

    #[test]
    fn c43_as_keyword_before_alias() {
        let ctx = analyze_at_marker("SELECT u.| FROM users AS u");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("u"));
                assert_eq!(tables_in_scope[0].alias.as_deref(), Some("u"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c44_replace_span_offsets_are_byte_accurate() {
        let ctx = analyze_at_marker("SELECT us| FROM users");
        assert_eq!(ctx.replace_start, 7);
        assert_eq!(ctx.replace_end, 9);
        assert_eq!(ctx.prefix, "us");
    }

    #[test]
    fn c45_replace_span_in_second_statement() {
        let ctx = analyze_at_marker("SELECT 1;\nSELECT ab| FROM orders");
        assert_eq!(ctx.replace_start, 17);
        assert_eq!(ctx.replace_end, 19);
        assert_eq!(ctx.prefix, "ab");
    }

    #[test]
    fn c46_update_alias_set() {
        let ctx = analyze_at_marker("UPDATE orders o SET o.st|");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("o"));
                assert_eq!(ctx.prefix, "st");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c47_desc_table() {
        let ctx = analyze_at_marker("DESC usr|");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c48_show_tables_general() {
        let ctx = analyze_at_marker("SHOW TAB|");
        assert!(matches!(ctx.scope, CompletionScope::General { .. }));
        assert_eq!(ctx.prefix, "TAB");
    }

    #[test]
    fn c49_select_with_leading_comment() {
        let ctx = analyze_at_marker("-- test\nSELECT u.| FROM users u");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("u"))
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c50_unknown_qualifier_in_select_treated_as_column_qualifier() {
        let ctx = analyze_at_marker("SELECT x.|");
        assert_eq!(
            ctx.scope,
            CompletionScope::Column {
                qualifier: Some("x".into()),
                tables_in_scope: vec![],
            }
        );
    }

    #[test]
    fn c51_recursive_cte() {
        let ctx = analyze_at_marker("WITH RECURSIVE tree AS (SELECT 1) SELECT tree.| FROM tree");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("tree"));
                assert!(tables_in_scope.iter().any(|t| t.table == "tree"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c52_insert_values_switches_to_general() {
        let ctx = analyze_at_marker("INSERT INTO users (name) VALUES (|)");
        assert!(matches!(ctx.scope, CompletionScope::General { .. }));
    }

    #[test]
    fn c53_dot_with_spaces_around_dot() {
        let ctx = analyze_at_marker("SELECT u . em| FROM users u");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("u"));
                assert_eq!(ctx.prefix, "em");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c54_full_outer_join_table() {
        let ctx = analyze_at_marker("SELECT * FROM a FULL OUTER JOIN |");
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c55_limit_clause_general() {
        let ctx = analyze_at_marker("SELECT * FROM users LIMIT |");
        assert!(matches!(ctx.scope, CompletionScope::General { .. }));
    }

    #[test]
    fn c56_join_without_as_alias() {
        let ctx = analyze_at_marker("SELECT o.| FROM users u JOIN orders o ON o.uid = u.id");
        match ctx.scope {
            CompletionScope::Column {
                qualifier,
                tables_in_scope,
            } => {
                assert_eq!(qualifier.as_deref(), Some("o"));
                assert_eq!(tables_in_scope[1].alias.as_deref(), Some("o"));
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c57_from_with_newline_before_where_no_false_alias() {
        let ctx = analyze_at_marker("SELECT | FROM users\nWHERE id = 1");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope[0].table, "users");
                assert!(tables_in_scope[0].alias.is_none());
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c58_cursor_past_end_clamped() {
        let ctx = analyze_context("SELECT * FROM ", 999, SqlMode::default());
        assert!(matches!(ctx.scope, CompletionScope::Table { .. }));
    }

    #[test]
    fn c59_multiline_select_columns() {
        let ctx = analyze_at_marker("SELECT\n  u.id,\n  u.|\nFROM users u");
        match ctx.scope {
            CompletionScope::Column { qualifier, .. } => {
                assert_eq!(qualifier.as_deref(), Some("u"))
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }

    #[test]
    fn c60_unicode_table_name_in_from() {
        let ctx = analyze_at_marker("SELECT | FROM `bảng_dữ_liệu`");
        match ctx.scope {
            CompletionScope::Column {
                tables_in_scope, ..
            } => {
                assert_eq!(tables_in_scope[0].table, "bảng_dữ_liệu");
            }
            other => panic!("unexpected scope: {other:?}"),
        }
    }
}
