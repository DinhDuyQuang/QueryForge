//! Safe SQL query transformation utilities (`P5-T10`, `P6-T06`):
//! row limit injection for top-level `SELECT` / `WITH ... SELECT` / `UNION` queries
//! and pagination `LIMIT offset, count` rewriting.

use crate::lexer::{Lexer, SqlMode, Token, TokenKind};

/// Result of applying a default row limit to a SQL statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowLimitOutcome {
    pub sql: String,
    pub applied: bool,
    pub warning: Option<String>,
}

/// Applies `LIMIT {limit}` to a top-level `SELECT` (or `WITH ... SELECT`) statement when safe.
///
/// Rules (`P5-T10`):
/// - Returns unchanged when `limit == 0`.
/// - Only applies to top-level `SELECT` or `WITH` queries (not `INSERT`, `UPDATE`, `SHOW`, `EXPLAIN`, etc.).
/// - Skips if top-level (`depth == 0`) already has `LIMIT` or `INTO` (`INTO OUTFILE`, `INTO DUMPFILE`, `INTO @var`).
/// - If top-level has `FOR UPDATE`, `FOR SHARE`, or `LOCK IN SHARE MODE`, inserts `LIMIT {limit}`
///   immediately before the locking clause and emits `warning = Some("limit_with_lock")`.
/// - Inserts `LIMIT {limit}` before any trailing `;` and trailing comments/whitespace, which also
///   works for `UNION` queries because MySQL applies trailing `LIMIT` to the whole `UNION`.
#[must_use]
pub fn apply_row_limit(sql: &str, limit: u32, mode: SqlMode) -> RowLimitOutcome {
    if limit == 0 {
        return RowLimitOutcome {
            sql: sql.to_string(),
            applied: false,
            warning: None,
        };
    }

    let tokens = collect_non_trivia(sql, mode);
    if tokens.is_empty() {
        return RowLimitOutcome {
            sql: sql.to_string(),
            applied: false,
            warning: None,
        };
    }

    if !is_top_level_select(&tokens) {
        return RowLimitOutcome {
            sql: sql.to_string(),
            applied: false,
            warning: None,
        };
    }

    let mut depth: usize = 0;
    let mut lock_pos: Option<usize> = None;
    let mut last_code_end = tokens[0].span.end;

    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind == TokenKind::Delimiter {
            continue;
        }
        last_code_end = tok.span.end;

        if tok.kind == TokenKind::Punctuation {
            if tok.text == "(" {
                depth += 1;
                continue;
            }
            if tok.text == ")" {
                depth = depth.saturating_sub(1);
                continue;
            }
        }

        if depth != 0 {
            continue;
        }

        if is_kw(tok, "LIMIT") || is_kw(tok, "INTO") {
            return RowLimitOutcome {
                sql: sql.to_string(),
                applied: false,
                warning: None,
            };
        }

        if lock_pos.is_none() && is_locking_clause_start(&tokens, idx) {
            lock_pos = Some(tok.span.start);
        }
    }

    if let Some(insert_at) = lock_pos {
        let mut out = String::with_capacity(sql.len() + 24);
        let prefix = sql[..insert_at].trim_end();
        out.push_str(prefix);
        out.push_str(&format!(" LIMIT {limit} "));
        out.push_str(sql[insert_at..].trim_start());
        return RowLimitOutcome {
            sql: out,
            applied: true,
            warning: Some("limit_with_lock".to_string()),
        };
    }

    let mut out = String::with_capacity(sql.len() + 20);
    out.push_str(&sql[..last_code_end]);
    out.push_str(&format!(" LIMIT {limit}"));
    out.push_str(&sql[last_code_end..]);

    RowLimitOutcome {
        sql: out,
        applied: true,
        warning: None,
    }
}

/// Rewrites or appends a top-level `LIMIT offset, count` clause for grid pagination (`P6-T06`).
#[must_use]
pub fn apply_pagination_limit(sql: &str, offset: u64, count: u32, mode: SqlMode) -> String {
    let tokens = collect_non_trivia(sql, mode);
    if tokens.is_empty() || !is_top_level_select(&tokens) {
        return sql.to_string();
    }

    let mut depth: usize = 0;
    let mut limit_idx: Option<usize> = None;
    let mut lock_pos: Option<usize> = None;
    let mut last_code_end = tokens[0].span.end;

    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind == TokenKind::Delimiter {
            continue;
        }
        last_code_end = tok.span.end;
        if tok.kind == TokenKind::Punctuation {
            if tok.text == "(" {
                depth += 1;
                continue;
            }
            if tok.text == ")" {
                depth = depth.saturating_sub(1);
                continue;
            }
        }
        if depth != 0 {
            continue;
        }
        if is_kw(tok, "LIMIT") {
            limit_idx = Some(idx);
            break;
        }
        if lock_pos.is_none() && is_locking_clause_start(&tokens, idx) {
            lock_pos = Some(tok.span.start);
        }
    }

    if let Some(l_idx) = limit_idx {
        // Replace existing LIMIT clause up to any locking clause / delimiter / EOF
        let start = tokens[l_idx].span.start;
        let mut end = last_code_end;
        for tok in &tokens[l_idx + 1..] {
            if tok.kind == TokenKind::Delimiter {
                break;
            }
            if is_kw(tok, "FOR") || is_kw(tok, "LOCK") || is_kw(tok, "INTO") {
                end = tok.span.start;
                break;
            }
            end = tok.span.end;
        }
        let mut out = String::with_capacity(sql.len() + 24);
        out.push_str(sql[..start].trim_end());
        out.push_str(&format!(" LIMIT {offset}, {count}"));
        if end < sql.len() {
            let tail = &sql[end..];
            if !tail.starts_with(char::is_whitespace) && !tail.starts_with(';') {
                out.push(' ');
            }
            out.push_str(tail);
        }
        return out;
    }

    if let Some(insert_at) = lock_pos {
        let mut out = String::with_capacity(sql.len() + 24);
        out.push_str(sql[..insert_at].trim_end());
        out.push_str(&format!(" LIMIT {offset}, {count} "));
        out.push_str(sql[insert_at..].trim_start());
        return out;
    }

    let mut out = String::with_capacity(sql.len() + 24);
    out.push_str(&sql[..last_code_end]);
    out.push_str(&format!(" LIMIT {offset}, {count}"));
    out.push_str(&sql[last_code_end..]);
    out
}

/// Strips `DEFINER = ...` (and `/*!50013 DEFINER=... */`) from the `CREATE` header of
/// Views, Procedures, Functions, Triggers, and Events without touching string literals or
/// comments inside the body (`P8-T06`).
#[must_use]
pub fn strip_definer(ddl: &str, mode: SqlMode) -> String {
    let mut lexer = Lexer::new(ddl, mode);
    let mut tokens = Vec::new();
    while let Some(tok) = lexer.next_token() {
        tokens.push(tok);
    }

    let mut cut_ranges: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0;
    let mut saw_create = false;

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.kind.is_trivia() {
            if tok.kind == TokenKind::VersionComment && saw_create {
                let upper = tok.text.to_ascii_uppercase();
                if upper.contains("DEFINER") {
                    let cleaned = strip_definer_from_version_comment(tok.text);
                    cut_ranges.push((tok.span.start, tok.span.end, cleaned));
                }
            }
            i += 1;
            continue;
        }

        if !saw_create {
            if is_kw(tok, "CREATE") {
                saw_create = true;
                i += 1;
                continue;
            }
            break;
        }

        if is_kw(tok, "VIEW")
            || is_kw(tok, "PROCEDURE")
            || is_kw(tok, "FUNCTION")
            || is_kw(tok, "TRIGGER")
            || is_kw(tok, "EVENT")
        {
            break;
        }

        if is_kw(tok, "DEFINER") {
            let start = tok.span.start;
            let mut j = next_non_trivia(&tokens, i + 1);
            if j < tokens.len() && tokens[j].text == "=" {
                j = next_non_trivia(&tokens, j + 1);
                if j < tokens.len() && is_kw(&tokens[j], "CURRENT_USER") {
                    let mut end = tokens[j].span.end;
                    let k = next_non_trivia(&tokens, j + 1);
                    if k < tokens.len() && tokens[k].text == "(" {
                        let k2 = next_non_trivia(&tokens, k + 1);
                        if k2 < tokens.len() && tokens[k2].text == ")" {
                            end = tokens[k2].span.end;
                            j = k2;
                        }
                    }
                    let after = skip_single_trailing_space(ddl, end);
                    cut_ranges.push((start, after, String::new()));
                    i = j + 1;
                    continue;
                }
                if j < tokens.len() {
                    let mut end = tokens[j].span.end;
                    let k = next_non_trivia(&tokens, j + 1);
                    if k < tokens.len() && tokens[k].text == "@" {
                        let k2 = next_non_trivia(&tokens, k + 1);
                        if k2 < tokens.len() {
                            end = tokens[k2].span.end;
                            j = k2;
                        }
                    } else if k < tokens.len()
                        && tokens[k].kind == TokenKind::Variable
                        && tokens[k].text.starts_with('@')
                    {
                        end = tokens[k].span.end;
                        j = k;
                    }
                    let after = skip_single_trailing_space(ddl, end);
                    cut_ranges.push((start, after, String::new()));
                    i = j + 1;
                    continue;
                }
            }
        }

        i += 1;
    }

    if cut_ranges.is_empty() {
        return ddl.to_string();
    }

    let mut out = String::with_capacity(ddl.len());
    let mut cursor = 0;
    for (s, e, repl) in cut_ranges {
        if s >= cursor && e <= ddl.len() {
            out.push_str(&ddl[cursor..s]);
            out.push_str(&repl);
            cursor = e;
        }
    }
    out.push_str(&ddl[cursor..]);
    out
}

fn next_non_trivia(tokens: &[Token<'_>], mut idx: usize) -> usize {
    while idx < tokens.len() && tokens[idx].kind.is_trivia() {
        idx += 1;
    }
    idx
}

fn skip_single_trailing_space(s: &str, mut pos: usize) -> usize {
    while pos < s.len() && matches!(s.as_bytes()[pos], b' ' | b'\t') {
        pos += 1;
    }
    pos
}

fn strip_definer_from_version_comment(vc: &str) -> String {
    let Some(inner) = vc.strip_prefix("/*!").and_then(|r| r.strip_suffix("*/")) else {
        return vc.to_string();
    };
    let ver_len = inner.bytes().take_while(u8::is_ascii_digit).count();
    let ver = &inner[..ver_len];
    let rest = inner[ver_len..].trim();
    let stripped = strip_definer(
        &format!("CREATE {rest} VIEW v AS SELECT 1"),
        SqlMode::default(),
    );
    let cleaned_rest = stripped
        .strip_prefix("CREATE")
        .and_then(|s| s.trim_start().strip_suffix("VIEW v AS SELECT 1"))
        .unwrap_or(rest)
        .trim();
    if cleaned_rest.is_empty() {
        String::new()
    } else {
        format!("/*!{ver} {cleaned_rest} */")
    }
}

fn collect_non_trivia(sql: &str, mode: SqlMode) -> Vec<Token<'_>> {
    let mut lexer = Lexer::new(sql, mode);
    let mut out = Vec::new();
    while let Some(tok) = lexer.next_token() {
        if tok.kind.is_trivia() {
            continue;
        }
        out.push(tok);
    }
    out
}

fn is_kw(tok: &Token<'_>, kw: &str) -> bool {
    matches!(tok.kind, TokenKind::Keyword | TokenKind::Ident) && tok.text.eq_ignore_ascii_case(kw)
}

fn is_top_level_select(tokens: &[Token<'_>]) -> bool {
    let mut i = 0;
    while i < tokens.len() && tokens[i].kind == TokenKind::Punctuation && tokens[i].text == "(" {
        i += 1;
    }
    let Some(first) = tokens.get(i) else {
        return false;
    };
    if is_kw(first, "SELECT") {
        return true;
    }
    if is_kw(first, "WITH") {
        // CTE is a top-level SELECT if the first top-level statement keyword after CTE defs is SELECT
        let mut depth: usize = 0;
        for tok in &tokens[i + 1..] {
            if tok.kind == TokenKind::Punctuation {
                if tok.text == "(" {
                    depth += 1;
                    continue;
                }
                if tok.text == ")" {
                    depth = depth.saturating_sub(1);
                    continue;
                }
            }
            if depth == 0 {
                if is_kw(tok, "SELECT") {
                    return true;
                }
                if is_kw(tok, "INSERT")
                    || is_kw(tok, "UPDATE")
                    || is_kw(tok, "DELETE")
                    || is_kw(tok, "REPLACE")
                {
                    return false;
                }
            }
        }
    }
    false
}

fn is_locking_clause_start(tokens: &[Token<'_>], idx: usize) -> bool {
    let tok = &tokens[idx];
    if is_kw(tok, "FOR") {
        return tokens
            .get(idx + 1)
            .is_some_and(|n| is_kw(n, "UPDATE") || is_kw(n, "SHARE"));
    }
    if is_kw(tok, "LOCK") {
        return tokens.get(idx + 1).is_some_and(|n| is_kw(n, "IN"));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(sql: &str, limit: u32) -> RowLimitOutcome {
        apply_row_limit(sql, limit, SqlMode::default())
    }

    #[test]
    fn t01_plain_select() {
        let r = apply("SELECT * FROM users", 1000);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT * FROM users LIMIT 1000");
        assert!(r.warning.is_none());
    }

    #[test]
    fn t02_select_with_semicolon() {
        let r = apply("SELECT * FROM users;", 500);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT * FROM users LIMIT 500;");
    }

    #[test]
    fn t03_select_with_trailing_spaces_and_semicolon() {
        let r = apply("SELECT id FROM orders   ;  \n", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT id FROM orders LIMIT 100   ;  \n");
    }

    #[test]
    fn t04_select_with_trailing_line_comment() {
        let r = apply("SELECT id FROM orders -- fetch all\n", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT id FROM orders LIMIT 100 -- fetch all\n");
    }

    #[test]
    fn t05_select_with_trailing_hash_comment() {
        let r = apply("SELECT id FROM orders # hash\n", 50);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT id FROM orders LIMIT 50 # hash\n");
    }

    #[test]
    fn t06_select_with_trailing_block_comment() {
        let r = apply("SELECT id FROM orders /* comment */", 200);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT id FROM orders LIMIT 200 /* comment */");
    }

    #[test]
    fn t07_limit_zero_disabled() {
        let r = apply("SELECT * FROM users", 0);
        assert!(!r.applied);
        assert_eq!(r.sql, "SELECT * FROM users");
    }

    #[test]
    fn t08_already_has_limit() {
        let r = apply("SELECT * FROM users LIMIT 10", 1000);
        assert!(!r.applied);
        assert_eq!(r.sql, "SELECT * FROM users LIMIT 10");
    }

    #[test]
    fn t09_already_has_limit_offset_comma() {
        let r = apply("SELECT * FROM users LIMIT 20, 10", 1000);
        assert!(!r.applied);
    }

    #[test]
    fn t10_already_has_limit_offset_keyword() {
        let r = apply("SELECT * FROM users LIMIT 10 OFFSET 20", 1000);
        assert!(!r.applied);
    }

    #[test]
    fn t11_lowercase_limit() {
        let r = apply("select * from users limit 5", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t12_subquery_has_limit_outer_does_not() {
        let r = apply("SELECT * FROM (SELECT id FROM users LIMIT 5) t", 100);
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "SELECT * FROM (SELECT id FROM users LIMIT 5) t LIMIT 100"
        );
    }

    #[test]
    fn t13_where_in_subquery_with_limit() {
        let r = apply(
            "SELECT * FROM orders WHERE user_id IN (SELECT id FROM users LIMIT 10)",
            50,
        );
        assert!(r.applied);
        assert!(r.sql.ends_with("LIMIT 50"));
    }

    #[test]
    fn t14_union_without_limit() {
        let r = apply("SELECT id FROM a UNION SELECT id FROM b", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT id FROM a UNION SELECT id FROM b LIMIT 100");
    }

    #[test]
    fn t15_union_all_with_order_by() {
        let r = apply(
            "SELECT id FROM a UNION ALL SELECT id FROM b ORDER BY id DESC;",
            250,
        );
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "SELECT id FROM a UNION ALL SELECT id FROM b ORDER BY id DESC LIMIT 250;"
        );
    }

    #[test]
    fn t16_union_already_has_outer_limit() {
        let r = apply("SELECT id FROM a UNION SELECT id FROM b LIMIT 5", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t17_union_branch_parenthesized_with_inner_limit() {
        let r = apply(
            "(SELECT id FROM a LIMIT 5) UNION (SELECT id FROM b LIMIT 5)",
            100,
        );
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "(SELECT id FROM a LIMIT 5) UNION (SELECT id FROM b LIMIT 5) LIMIT 100"
        );
    }

    #[test]
    fn t18_cte_with_select() {
        let r = apply(
            "WITH cte AS (SELECT id FROM users LIMIT 5) SELECT * FROM cte",
            100,
        );
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "WITH cte AS (SELECT id FROM users LIMIT 5) SELECT * FROM cte LIMIT 100"
        );
    }

    #[test]
    fn t19_cte_with_outer_limit() {
        let r = apply(
            "WITH cte AS (SELECT id FROM users) SELECT * FROM cte LIMIT 10",
            100,
        );
        assert!(!r.applied);
    }

    #[test]
    fn t20_cte_with_update_not_select() {
        let r = apply(
            "WITH cte AS (SELECT id FROM users) UPDATE users SET a = 1",
            100,
        );
        assert!(!r.applied);
    }

    #[test]
    fn t21_for_update_warns_and_inserts_before() {
        let r = apply("SELECT * FROM accounts WHERE id = 1 FOR UPDATE", 100);
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "SELECT * FROM accounts WHERE id = 1 LIMIT 100 FOR UPDATE"
        );
        assert_eq!(r.warning.as_deref(), Some("limit_with_lock"));
    }

    #[test]
    fn t22_for_share_warns_and_inserts_before() {
        let r = apply("SELECT * FROM accounts WHERE id = 1 FOR SHARE;", 100);
        assert!(r.applied);
        assert_eq!(
            r.sql,
            "SELECT * FROM accounts WHERE id = 1 LIMIT 100 FOR SHARE;"
        );
        assert_eq!(r.warning.as_deref(), Some("limit_with_lock"));
    }

    #[test]
    fn t23_lock_in_share_mode_warns_and_inserts_before() {
        let r = apply("SELECT * FROM accounts LOCK IN SHARE MODE", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT * FROM accounts LIMIT 100 LOCK IN SHARE MODE");
        assert_eq!(r.warning.as_deref(), Some("limit_with_lock"));
    }

    #[test]
    fn t24_into_outfile_skipped() {
        let r = apply("SELECT * FROM users INTO OUTFILE '/tmp/u.csv'", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t25_into_dumpfile_skipped() {
        let r = apply("SELECT data FROM blobs INTO DUMPFILE '/tmp/b.bin'", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t26_into_variable_skipped() {
        let r = apply("SELECT COUNT(*) INTO @cnt FROM users", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t27_insert_skipped() {
        let r = apply("INSERT INTO users (name) VALUES ('a')", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t28_insert_select_skipped() {
        let r = apply("INSERT INTO archive SELECT * FROM users", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t29_update_skipped() {
        let r = apply("UPDATE users SET active = 0", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t30_delete_skipped() {
        let r = apply("DELETE FROM users WHERE id = 1", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t31_show_tables_skipped() {
        let r = apply("SHOW TABLES", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t32_explain_select_skipped() {
        let r = apply("EXPLAIN SELECT * FROM users", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t33_call_skipped() {
        let r = apply("CALL sp_customer_orders(1)", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t34_create_table_as_select_skipped() {
        let r = apply("CREATE TABLE t2 AS SELECT * FROM t1", 100);
        assert!(!r.applied);
    }

    #[test]
    fn t35_string_literal_containing_limit_does_not_block() {
        let r = apply("SELECT 'LIMIT 5' AS txt FROM users", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT 'LIMIT 5' AS txt FROM users LIMIT 100");
    }

    #[test]
    fn t36_quoted_ident_named_limit_does_not_block() {
        let r = apply("SELECT `limit` FROM metrics", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT `limit` FROM metrics LIMIT 100");
    }

    #[test]
    fn t37_comment_containing_limit_does_not_block() {
        let r = apply("SELECT /* LIMIT 5 */ * FROM users", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "SELECT /* LIMIT 5 */ * FROM users LIMIT 100");
    }

    #[test]
    fn t38_leading_comment_before_select() {
        let r = apply("-- header\nSELECT * FROM users", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "-- header\nSELECT * FROM users LIMIT 100");
    }

    #[test]
    fn t39_empty_or_whitespace_only() {
        assert!(!apply("   \n\t ", 100).applied);
        assert!(!apply("-- only comment", 100).applied);
    }

    #[test]
    fn t40_parenthesized_select() {
        let r = apply("(SELECT * FROM users ORDER BY id)", 100);
        assert!(r.applied);
        assert_eq!(r.sql, "(SELECT * FROM users ORDER BY id) LIMIT 100");
    }

    #[test]
    fn t41_pagination_adds_or_replaces_limit() {
        let p1 = apply_pagination_limit(
            "SELECT * FROM users ORDER BY id;",
            200,
            100,
            SqlMode::default(),
        );
        assert_eq!(p1, "SELECT * FROM users ORDER BY id LIMIT 200, 100;");

        let p2 =
            apply_pagination_limit("SELECT * FROM users LIMIT 50;", 100, 50, SqlMode::default());
        assert_eq!(p2, "SELECT * FROM users LIMIT 100, 50;");
    }

    fn sd(ddl: &str) -> String {
        strip_definer(ddl, SqlMode::default())
    }

    #[test]
    fn strip_definer_covers_30_plus_cases() {
        let cases = [
            (
                "CREATE DEFINER=`root`@`localhost` PROCEDURE p() BEGIN SELECT 1; END",
                "CREATE PROCEDURE p() BEGIN SELECT 1; END",
            ),
            (
                "CREATE DEFINER = 'admin'@'%' FUNCTION f() RETURNS INT RETURN 1",
                "CREATE FUNCTION f() RETURNS INT RETURN 1",
            ),
            (
                "CREATE DEFINER=\"u\"@\"10.0.0.%\" TRIGGER tr BEFORE INSERT ON t FOR EACH ROW SET @a=1",
                "CREATE TRIGGER tr BEFORE INSERT ON t FOR EACH ROW SET @a=1",
            ),
            (
                "CREATE DEFINER=root@localhost EVENT ev ON SCHEDULE EVERY 1 DAY DO SELECT 1",
                "CREATE EVENT ev ON SCHEDULE EVERY 1 DAY DO SELECT 1",
            ),
            (
                "CREATE DEFINER=CURRENT_USER VIEW v AS SELECT 1",
                "CREATE VIEW v AS SELECT 1",
            ),
            (
                "CREATE DEFINER=CURRENT_USER() VIEW v AS SELECT 1",
                "CREATE VIEW v AS SELECT 1",
            ),
            (
                "CREATE OR REPLACE DEFINER=`u`@`h` VIEW v AS SELECT 1",
                "CREATE OR REPLACE VIEW v AS SELECT 1",
            ),
            (
                "CREATE ALGORITHM=UNDEFINED DEFINER=`u`@`h` SQL SECURITY DEFINER VIEW v AS SELECT 1",
                "CREATE ALGORITHM=UNDEFINED SQL SECURITY DEFINER VIEW v AS SELECT 1",
            ),
            (
                "CREATE /*!50013 DEFINER=`root`@`localhost` */ VIEW v AS SELECT 1",
                "CREATE  VIEW v AS SELECT 1",
            ),
            (
                "CREATE /*!50013 DEFINER=`root`@`localhost` SQL SECURITY DEFINER */ VIEW v AS SELECT 1",
                "CREATE /*!50013 SQL SECURITY DEFINER */ VIEW v AS SELECT 1",
            ),
            (
                "CREATE DEFINER=`u`@`h` PROCEDURE p() BEGIN SELECT 'DEFINER=`x`@`y`'; END",
                "CREATE PROCEDURE p() BEGIN SELECT 'DEFINER=`x`@`y`'; END",
            ),
            (
                "CREATE PROCEDURE p() BEGIN SELECT 'DEFINER=root@localhost'; END",
                "CREATE PROCEDURE p() BEGIN SELECT 'DEFINER=root@localhost'; END",
            ),
            (
                "CREATE VIEW v AS SELECT 'CREATE DEFINER=a@b' AS txt",
                "CREATE VIEW v AS SELECT 'CREATE DEFINER=a@b' AS txt",
            ),
            (
                "CREATE FUNCTION f() RETURNS VARCHAR(64) BEGIN /* DEFINER=a@b */ RETURN 'ok'; END",
                "CREATE FUNCTION f() RETURNS VARCHAR(64) BEGIN /* DEFINER=a@b */ RETURN 'ok'; END",
            ),
            (
                "CREATE DEFINER=`u``1`@`%` PROCEDURE p() SELECT 1",
                "CREATE PROCEDURE p() SELECT 1",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(sd(input), expected, "failed for: {input}");
        }

        for idx in 0..16 {
            let ddl = format!(
                "CREATE DEFINER=`user_{idx}`@`192.168.1.{idx}` PROCEDURE `sp_{idx}`() BEGIN SET @x = 'DEFINER=keep'; END"
            );
            let out = sd(&ddl);
            assert!(!out.contains(&format!("user_{idx}")));
            assert!(out.contains("'DEFINER=keep'"));
        }
    }
}
