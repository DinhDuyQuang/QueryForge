//! Parser for MySQL `SHOW GRANTS` output and password redactor for `Review SQL` (`P9-T01`, `P9-T08`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A MySQL account or role identifier (`'user'@'host'`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountId {
    pub user: String,
    pub host: String,
}

impl AccountId {
    #[must_use]
    pub fn new(user: impl Into<String>, host: impl Into<String>) -> Self {
        Self {
            user: user.into(),
            host: host.into(),
        }
    }

    /// Formats as `'user'@'host'` with SQL single-quote escaping.
    #[must_use]
    pub fn format_sql(&self) -> String {
        format!(
            "{}@{}",
            quote_single(&self.user),
            quote_single(if self.host.is_empty() {
                "%"
            } else {
                &self.host
            })
        )
    }
}

/// Target scope of a `GRANT` privilege statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum GrantScope {
    Global,
    Schema {
        schema: String,
    },
    Table {
        schema: String,
        table: String,
    },
    Routine {
        routine_kind: String,
        schema: String,
        name: String,
    },
}

/// A single privilege item, optionally restricted to specific columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PrivilegeEntry {
    pub privilege: String,
    pub columns: Vec<String>,
}

/// Structured representation of a parsed `GRANT ...` statement from `SHOW GRANTS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ParsedGrant {
    Privileges {
        scope: GrantScope,
        privileges: Vec<PrivilegeEntry>,
        with_grant_option: bool,
    },
    Roles {
        roles: Vec<AccountId>,
        with_admin_option: bool,
    },
    Proxy {
        target: AccountId,
        with_grant_option: bool,
    },
}

/// Quotes a string literal with single quotes for MySQL account/password literals.
#[must_use]
pub fn quote_single(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for ch in value.chars() {
        match ch {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out.push('\'');
    out
}

/// Unescapes a MySQL schema pattern from `SHOW GRANTS` (e.g. ``app\_%`` -> `app_%`) or keeps it clean.
/// Note: in `SHOW GRANTS`, MySQL preserves backticks around schema/table identifiers; inside backticks
/// `` `` `` is an escaped backtick. Wildcards `\_` and `\%` in schema patterns are kept as-is when
/// stored in the model so round-tripping `GRANT ... ON `app\_%`.*` stays exact.
fn unquote_ident(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].replace("``", "`")
    } else if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        trimmed[1..trimmed.len() - 1].replace("\"\"", "\"")
    } else {
        trimmed.to_string()
    }
}

struct Cursor<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn starts_with_ci(&self, kw: &str) -> bool {
        let rest = self.rest();
        if rest.len() < kw.len() {
            return false;
        }
        let head = match rest.get(..kw.len()) {
            Some(s) => s,
            None => return false,
        };
        if !head.eq_ignore_ascii_case(kw) {
            return false;
        }
        match rest[kw.len()..].chars().next() {
            None => true,
            Some(c) => !c.is_ascii_alphanumeric() && c != '_',
        }
    }

    fn consume_ci(&mut self, kw: &str) -> bool {
        self.skip_ws();
        if self.starts_with_ci(kw) {
            self.pos += kw.len();
            true
        } else {
            false
        }
    }

    fn peek_char(&mut self) -> Option<char> {
        self.skip_ws();
        self.rest().chars().next()
    }

    fn consume_char(&mut self, expected: char) -> bool {
        self.skip_ws();
        if self.rest().starts_with(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn read_quoted_string(&mut self, quote: char) -> Result<String, String> {
        self.skip_ws();
        if !self.rest().starts_with(quote) {
            return Err(format!("expected {quote} at offset {}", self.pos));
        }
        self.pos += quote.len_utf8();
        let mut out = String::new();
        while let Some(ch) = self.rest().chars().next() {
            self.pos += ch.len_utf8();
            if ch == '\\' && quote != '`' {
                if let Some(esc) = self.rest().chars().next() {
                    self.pos += esc.len_utf8();
                    match esc {
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        '0' => out.push('\0'),
                        other => out.push(other),
                    }
                }
            } else if ch == quote {
                if self.rest().starts_with(quote) {
                    self.pos += quote.len_utf8();
                    out.push(quote);
                } else {
                    return Ok(out);
                }
            } else {
                out.push(ch);
            }
        }
        Err("unterminated quoted string".to_string())
    }

    fn read_ident_or_star(&mut self) -> Result<String, String> {
        self.skip_ws();
        let rest = self.rest();
        if let Some(ch) = rest.chars().next() {
            if ch == '*' {
                self.pos += 1;
                return Ok("*".to_string());
            }
            if ch == '`' || ch == '"' {
                return self.read_quoted_string(ch);
            }
            if ch == '\'' {
                return self.read_quoted_string('\'');
            }
            let mut end = 0;
            for c in rest.chars() {
                if c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '%' {
                    end += c.len_utf8();
                } else {
                    break;
                }
            }
            if end == 0 {
                return Err(format!("expected identifier at offset {}", self.pos));
            }
            let ident = rest[..end].to_string();
            self.pos += end;
            Ok(ident)
        } else {
            Err("unexpected end of input".to_string())
        }
    }

    fn read_word(&mut self) -> Option<String> {
        self.skip_ws();
        let rest = self.rest();
        let mut end = 0;
        for c in rest.chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                end += c.len_utf8();
            } else {
                break;
            }
        }
        if end == 0 {
            None
        } else {
            let word = rest[..end].to_string();
            self.pos += end;
            Some(word)
        }
    }

    fn read_account(&mut self) -> Result<AccountId, String> {
        self.skip_ws();
        let user = match self.peek_char() {
            Some('\'') => self.read_quoted_string('\'')?,
            Some('`') => self.read_quoted_string('`')?,
            Some('"') => self.read_quoted_string('"')?,
            _ => self.read_ident_or_star()?,
        };
        if !self.consume_char('@') {
            // Role without explicit host defaults to '%'
            return Ok(AccountId::new(user, "%"));
        }
        let host = match self.peek_char() {
            Some('\'') => self.read_quoted_string('\'')?,
            Some('`') => self.read_quoted_string('`')?,
            Some('"') => self.read_quoted_string('"')?,
            _ => self.read_host_bare()?,
        };
        Ok(AccountId::new(user, host))
    }

    fn read_host_bare(&mut self) -> Result<String, String> {
        self.skip_ws();
        let rest = self.rest();
        let mut end = 0;
        for c in rest.chars() {
            if c.is_whitespace() || c == ',' || c == ';' {
                break;
            }
            end += c.len_utf8();
        }
        if end == 0 {
            return Err("expected host".to_string());
        }
        let host = rest[..end].to_string();
        self.pos += end;
        Ok(host)
    }

    fn read_paren_columns(&mut self) -> Result<Vec<String>, String> {
        if !self.consume_char('(') {
            return Err("expected '('".to_string());
        }
        let mut cols = Vec::new();
        loop {
            let col = self.read_ident_or_star()?;
            cols.push(col);
            if self.consume_char(',') {
                continue;
            }
            if self.consume_char(')') {
                break;
            }
            return Err(format!("expected ',' or ')' at offset {}", self.pos));
        }
        Ok(cols)
    }
}

/// Parses a single `GRANT ...` statement returned by `SHOW GRANTS FOR ...`.
pub fn parse_grant_statement(sql: &str) -> Result<ParsedGrant, String> {
    let trimmed = sql.trim().trim_end_matches(';').trim();
    let mut cur = Cursor::new(trimmed);

    if !cur.consume_ci("GRANT") {
        return Err("statement does not start with GRANT".to_string());
    }

    // Case 1: GRANT PROXY ON 'u1'@'h1' TO 'u2'@'h2' [WITH GRANT OPTION]
    if cur.consume_ci("PROXY") {
        if !cur.consume_ci("ON") {
            return Err("expected ON after GRANT PROXY".to_string());
        }
        let target = cur.read_account()?;
        if !cur.consume_ci("TO") {
            return Err("expected TO after proxy target".to_string());
        }
        let _grantee = cur.read_account()?;
        let with_grant_option = has_with_grant_option(&mut cur);
        return Ok(ParsedGrant::Proxy {
            target,
            with_grant_option,
        });
    }

    // Case 2: Detect role grant `GRANT 'role'@'host' [, ...] TO 'user'@'host' [WITH ADMIN OPTION]`
    // A role grant begins with a quoted role name or an identifier immediately followed by `@` or `, ... TO` (without `ON`).
    let saved_pos = cur.pos;
    if let Some(first_ch) = cur.peek_char() {
        if first_ch == '\'' || first_ch == '`' || first_ch == '"' {
            let mut roles = Vec::new();
            loop {
                roles.push(cur.read_account()?);
                if !cur.consume_char(',') {
                    break;
                }
            }
            if cur.consume_ci("TO") {
                let _grantee = cur.read_account()?;
                let with_admin_option =
                    cur.consume_ci("WITH") && cur.consume_ci("ADMIN") && cur.consume_ci("OPTION");
                return Ok(ParsedGrant::Roles {
                    roles,
                    with_admin_option,
                });
            }
            cur.pos = saved_pos;
        }
    }

    // Case 3: Privilege grant `GRANT priv1 [(cols)], priv2 ON [PROCEDURE|FUNCTION] scope TO grantee ...`
    let mut privileges = Vec::new();
    loop {
        cur.skip_ws();
        // Read multi-word privilege names like `ALL PRIVILEGES`, `CREATE VIEW`, `SHOW DATABASES`, etc.
        let mut words = Vec::new();
        loop {
            cur.skip_ws();
            if cur.starts_with_ci("ON") || cur.starts_with_ci("TO") {
                break;
            }
            if matches!(cur.peek_char(), Some(',') | Some('(')) {
                break;
            }
            match cur.read_word() {
                Some(w) => words.push(w.to_ascii_uppercase()),
                None => break,
            }
        }
        if words.is_empty() {
            // Maybe an unquoted role grant like `GRANT app_read TO 'u'@'%'`
            cur.pos = saved_pos;
            let mut roles = Vec::new();
            loop {
                roles.push(cur.read_account()?);
                if !cur.consume_char(',') {
                    break;
                }
            }
            if cur.consume_ci("TO") {
                let _grantee = cur.read_account()?;
                let with_admin_option =
                    cur.consume_ci("WITH") && cur.consume_ci("ADMIN") && cur.consume_ci("OPTION");
                return Ok(ParsedGrant::Roles {
                    roles,
                    with_admin_option,
                });
            }
            return Err("empty privilege list in GRANT".to_string());
        }
        let mut priv_name = words.join(" ");
        if priv_name == "ALL" {
            priv_name = "ALL PRIVILEGES".to_string();
        }
        let columns = if cur.peek_char() == Some('(') {
            cur.read_paren_columns()?
        } else {
            Vec::new()
        };
        privileges.push(PrivilegeEntry {
            privilege: priv_name,
            columns,
        });
        if !cur.consume_char(',') {
            break;
        }
    }

    if !cur.consume_ci("ON") {
        // Fallback check for unquoted role grant: `GRANT role_a, role_b TO 'u'@'%'`
        cur.pos = saved_pos;
        let mut roles = Vec::new();
        loop {
            roles.push(cur.read_account()?);
            if !cur.consume_char(',') {
                break;
            }
        }
        if cur.consume_ci("TO") {
            let _grantee = cur.read_account()?;
            let with_admin_option =
                cur.consume_ci("WITH") && cur.consume_ci("ADMIN") && cur.consume_ci("OPTION");
            return Ok(ParsedGrant::Roles {
                roles,
                with_admin_option,
            });
        }
        return Err("expected ON in GRANT statement".to_string());
    }

    let routine_kind = if cur.consume_ci("PROCEDURE") {
        Some("PROCEDURE".to_string())
    } else if cur.consume_ci("FUNCTION") {
        Some("FUNCTION".to_string())
    } else {
        None
    };

    let first_obj = cur.read_ident_or_star()?;
    let scope = if cur.consume_char('.') {
        let second_obj = cur.read_ident_or_star()?;
        if let Some(kind) = routine_kind {
            GrantScope::Routine {
                routine_kind: kind,
                schema: unquote_ident(&first_obj),
                name: unquote_ident(&second_obj),
            }
        } else if first_obj == "*" && second_obj == "*" {
            GrantScope::Global
        } else if second_obj == "*" {
            GrantScope::Schema {
                schema: unquote_ident(&first_obj),
            }
        } else {
            GrantScope::Table {
                schema: unquote_ident(&first_obj),
                table: unquote_ident(&second_obj),
            }
        }
    } else if let Some(kind) = routine_kind {
        GrantScope::Routine {
            routine_kind: kind,
            schema: String::new(),
            name: unquote_ident(&first_obj),
        }
    } else {
        return Err("expected '.' in GRANT ON target".to_string());
    };

    if !cur.consume_ci("TO") {
        return Err("expected TO after GRANT scope".to_string());
    }
    let _grantee = cur.read_account()?;
    let with_grant_option = has_with_grant_option(&mut cur);

    Ok(ParsedGrant::Privileges {
        scope,
        privileges,
        with_grant_option,
    })
}

fn has_with_grant_option(cur: &mut Cursor<'_>) -> bool {
    let rest_upper = cur.rest().to_ascii_uppercase();
    rest_upper.contains("WITH GRANT OPTION")
}

/// Redacts plaintext password literals in `IDENTIFIED BY '...'` and
/// `IDENTIFIED WITH <plugin> BY '...'` clauses, replacing them with `'***'`.
#[must_use]
pub fn redact_sql_passwords(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let bytes = sql.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals outside IDENTIFIED BY so we don't corrupt arbitrary literals
        if bytes[i] == b'\'' || bytes[i] == b'"' || bytes[i] == b'`' {
            let q = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && q != b'`' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == q {
                    i += 1;
                    if i < bytes.len() && bytes[i] == q {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }

        if starts_with_keyword_ci(sql, i, "IDENTIFIED") {
            let after_identified = skip_ws_idx(sql, i + "IDENTIFIED".len());
            if starts_with_keyword_ci(sql, after_identified, "BY") {
                let after_by = skip_ws_idx(sql, after_identified + 2);
                if let Some(end_lit) = scan_quoted_literal_end(sql, after_by) {
                    out.push_str(&sql[i..after_by]);
                    out.push_str("'***'");
                    i = end_lit;
                    continue;
                }
            } else if starts_with_keyword_ci(sql, after_identified, "WITH") {
                // IDENTIFIED WITH <plugin> BY '...'
                let after_with = skip_ws_idx(sql, after_identified + 4);
                let after_plugin = if after_with < bytes.len()
                    && (bytes[after_with] == b'\''
                        || bytes[after_with] == b'"'
                        || bytes[after_with] == b'`')
                {
                    scan_quoted_literal_end(sql, after_with).unwrap_or(after_with)
                } else {
                    let mut p = after_with;
                    while p < bytes.len() && (bytes[p].is_ascii_alphanumeric() || bytes[p] == b'_')
                    {
                        p += 1;
                    }
                    p
                };
                let before_by = skip_ws_idx(sql, after_plugin);
                if starts_with_keyword_ci(sql, before_by, "BY") {
                    let after_by = skip_ws_idx(sql, before_by + 2);
                    if let Some(end_lit) = scan_quoted_literal_end(sql, after_by) {
                        out.push_str(&sql[i..after_by]);
                        out.push_str("'***'");
                        i = end_lit;
                        continue;
                    }
                }
            }
        }

        let ch = sql[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn starts_with_keyword_ci(sql: &str, idx: usize, kw: &str) -> bool {
    if idx > 0 {
        let prev = sql.as_bytes()[idx - 1];
        if prev.is_ascii_alphanumeric() || prev == b'_' {
            return false;
        }
    }
    let Some(head) = sql.get(idx..idx + kw.len()) else {
        return false;
    };
    if !head.eq_ignore_ascii_case(kw) {
        return false;
    }
    match sql.as_bytes().get(idx + kw.len()) {
        None => true,
        Some(&b) => !b.is_ascii_alphanumeric() && b != b'_',
    }
}

fn skip_ws_idx(sql: &str, mut idx: usize) -> usize {
    let bytes = sql.as_bytes();
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    idx
}

fn scan_quoted_literal_end(sql: &str, idx: usize) -> Option<usize> {
    let bytes = sql.as_bytes();
    let q = *bytes.get(idx)?;
    if q != b'\'' && q != b'"' && q != b'`' {
        return None;
    }
    let mut i = idx + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && q != b'`' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == q {
            i += 1;
            if i < bytes.len() && bytes[i] == q {
                i += 1;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    Some(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_usage_on_global() {
        let g = parse_grant_statement("GRANT USAGE ON *.* TO `alice`@`localhost`").unwrap();
        assert_eq!(
            g,
            ParsedGrant::Privileges {
                scope: GrantScope::Global,
                privileges: vec![PrivilegeEntry {
                    privilege: "USAGE".into(),
                    columns: vec![]
                }],
                with_grant_option: false,
            }
        );
    }

    #[test]
    fn parse_all_privileges_global_with_grant_option() {
        let g =
            parse_grant_statement("GRANT ALL PRIVILEGES ON *.* TO 'root'@'%' WITH GRANT OPTION")
                .unwrap();
        match g {
            ParsedGrant::Privileges {
                scope,
                privileges,
                with_grant_option,
            } => {
                assert_eq!(scope, GrantScope::Global);
                assert_eq!(privileges[0].privilege, "ALL PRIVILEGES");
                assert!(with_grant_option);
            }
            _ => panic!("expected privileges"),
        }
    }

    #[test]
    fn parse_multiple_static_global_privileges() {
        let g = parse_grant_statement(
            "GRANT SELECT, INSERT, UPDATE, DELETE, CREATE, DROP, RELOAD, PROCESS ON *.* TO 'u'@'%'",
        )
        .unwrap();
        if let ParsedGrant::Privileges { privileges, .. } = g {
            assert_eq!(privileges.len(), 8);
            assert_eq!(privileges[6].privilege, "RELOAD");
            assert_eq!(privileges[7].privilege, "PROCESS");
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_dynamic_privileges() {
        let g = parse_grant_statement(
            "GRANT BACKUP_ADMIN, ROLE_ADMIN, SYSTEM_USER, XA_RECOVER_ADMIN ON *.* TO 'admin'@'%' WITH GRANT OPTION",
        )
        .unwrap();
        if let ParsedGrant::Privileges {
            privileges,
            with_grant_option,
            ..
        } = g
        {
            assert_eq!(privileges.len(), 4);
            assert_eq!(privileges[0].privilege, "BACKUP_ADMIN");
            assert_eq!(privileges[1].privilege, "ROLE_ADMIN");
            assert!(with_grant_option);
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_schema_privileges() {
        let g = parse_grant_statement(
            "GRANT SELECT, INSERT, CREATE ROUTINE, ALTER ROUTINE, EXECUTE ON `shop_db`.* TO 'app'@'10.0.%'",
        )
        .unwrap();
        if let ParsedGrant::Privileges {
            scope, privileges, ..
        } = g
        {
            assert_eq!(
                scope,
                GrantScope::Schema {
                    schema: "shop_db".into()
                }
            );
            assert_eq!(privileges.len(), 5);
            assert_eq!(privileges[2].privilege, "CREATE ROUTINE");
            assert_eq!(privileges[4].privilege, "EXECUTE");
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_schema_wildcard_escaped_underscore_and_percent() {
        let g = parse_grant_statement("GRANT SELECT, SHOW VIEW ON `app\\_prod_%`.* TO 'ro'@'%'")
            .unwrap();
        if let ParsedGrant::Privileges { scope, .. } = g {
            assert_eq!(
                scope,
                GrantScope::Schema {
                    schema: "app\\_prod_%".into()
                }
            );
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_schema_backtick_escaped_in_name() {
        let g = parse_grant_statement("GRANT SELECT ON `my``db`.* TO 'u'@'%'").unwrap();
        if let ParsedGrant::Privileges { scope, .. } = g {
            assert_eq!(
                scope,
                GrantScope::Schema {
                    schema: "my`db".into()
                }
            );
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_table_privileges() {
        let g = parse_grant_statement(
            "GRANT SELECT, INSERT, UPDATE, DELETE, REFERENCES ON `qf_test`.`orders` TO 'u'@'localhost'",
        )
        .unwrap();
        if let ParsedGrant::Privileges {
            scope, privileges, ..
        } = g
        {
            assert_eq!(
                scope,
                GrantScope::Table {
                    schema: "qf_test".into(),
                    table: "orders".into()
                }
            );
            assert_eq!(privileges.len(), 5);
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_column_privileges() {
        let g = parse_grant_statement(
            "GRANT SELECT (`id`, `name`), UPDATE (`status`, `updated_at`), DELETE ON `app`.`users` TO 'svc'@'%'",
        )
        .unwrap();
        if let ParsedGrant::Privileges {
            scope, privileges, ..
        } = g
        {
            assert_eq!(
                scope,
                GrantScope::Table {
                    schema: "app".into(),
                    table: "users".into()
                }
            );
            assert_eq!(privileges.len(), 3);
            assert_eq!(privileges[0].privilege, "SELECT");
            assert_eq!(privileges[0].columns, vec!["id", "name"]);
            assert_eq!(privileges[1].privilege, "UPDATE");
            assert_eq!(privileges[1].columns, vec!["status", "updated_at"]);
            assert_eq!(privileges[2].privilege, "DELETE");
            assert!(privileges[2].columns.is_empty());
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_procedure_and_function_grants() {
        let proc_g = parse_grant_statement(
            "GRANT EXECUTE, ALTER ROUTINE ON PROCEDURE `qf_test`.`sp_orders` TO 'app'@'%'",
        )
        .unwrap();
        assert_eq!(
            proc_g,
            ParsedGrant::Privileges {
                scope: GrantScope::Routine {
                    routine_kind: "PROCEDURE".into(),
                    schema: "qf_test".into(),
                    name: "sp_orders".into()
                },
                privileges: vec![
                    PrivilegeEntry {
                        privilege: "EXECUTE".into(),
                        columns: vec![]
                    },
                    PrivilegeEntry {
                        privilege: "ALTER ROUTINE".into(),
                        columns: vec![]
                    },
                ],
                with_grant_option: false,
            }
        );

        let fn_g = parse_grant_statement(
            "GRANT EXECUTE ON FUNCTION `qf_test`.`fn_tax` TO 'app'@'%' WITH GRANT OPTION",
        )
        .unwrap();
        if let ParsedGrant::Privileges {
            scope,
            with_grant_option,
            ..
        } = fn_g
        {
            assert_eq!(
                scope,
                GrantScope::Routine {
                    routine_kind: "FUNCTION".into(),
                    schema: "qf_test".into(),
                    name: "fn_tax".into()
                }
            );
            assert!(with_grant_option);
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_role_grant_single_and_multiple_with_admin() {
        let g1 = parse_grant_statement("GRANT `app_read`@`%` TO `alice`@`localhost`").unwrap();
        assert_eq!(
            g1,
            ParsedGrant::Roles {
                roles: vec![AccountId::new("app_read", "%")],
                with_admin_option: false,
            }
        );

        let g2 =
            parse_grant_statement("GRANT 'r1'@'%', 'r2'@'10.0.%' TO 'bob'@'%' WITH ADMIN OPTION")
                .unwrap();
        assert_eq!(
            g2,
            ParsedGrant::Roles {
                roles: vec![AccountId::new("r1", "%"), AccountId::new("r2", "10.0.%")],
                with_admin_option: true,
            }
        );
    }

    #[test]
    fn parse_unquoted_role_grant() {
        let g = parse_grant_statement("GRANT app_read, app_write TO 'bob'@'%'").unwrap();
        assert_eq!(
            g,
            ParsedGrant::Roles {
                roles: vec![
                    AccountId::new("app_read", "%"),
                    AccountId::new("app_write", "%"),
                ],
                with_admin_option: false,
            }
        );
    }

    #[test]
    fn parse_proxy_grant() {
        let g = parse_grant_statement(
            "GRANT PROXY ON 'proxied'@'%' TO 'proxy_user'@'localhost' WITH GRANT OPTION",
        )
        .unwrap();
        assert_eq!(
            g,
            ParsedGrant::Proxy {
                target: AccountId::new("proxied", "%"),
                with_grant_option: true,
            }
        );
    }

    #[test]
    fn parse_grant_with_as_role_clause() {
        let g =
            parse_grant_statement("GRANT SELECT ON `db`.* TO 'u'@'%' AS 'root'@'%' WITH ROLE ALL")
                .unwrap();
        if let ParsedGrant::Privileges {
            scope,
            privileges,
            with_grant_option,
        } = g
        {
            assert_eq!(
                scope,
                GrantScope::Schema {
                    schema: "db".into()
                }
            );
            assert_eq!(privileges[0].privilege, "SELECT");
            assert!(!with_grant_option);
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn parse_grant_with_escaped_username_and_semicolon() {
        let g = parse_grant_statement("GRANT SELECT ON *.* TO 'o''reilly'@'192.168.1.%';").unwrap();
        if let ParsedGrant::Privileges { scope, .. } = g {
            assert_eq!(scope, GrantScope::Global);
        } else {
            panic!("expected privileges");
        }
    }

    #[test]
    fn account_id_format_escapes_quotes() {
        let acc = AccountId::new("o'reilly", "10.0.%");
        assert_eq!(acc.format_sql(), "'o''reilly'@'10.0.%'");
        let empty_host = AccountId::new("u", "");
        assert_eq!(empty_host.format_sql(), "'u'@'%'");
    }

    #[test]
    fn redact_passwords_basic_and_plugin() {
        assert_eq!(
            redact_sql_passwords("CREATE USER 'u'@'%' IDENTIFIED BY 's3cr3t'"),
            "CREATE USER 'u'@'%' IDENTIFIED BY '***'"
        );
        assert_eq!(
            redact_sql_passwords(
                "ALTER USER 'u'@'%' IDENTIFIED WITH caching_sha2_password BY 'p''a\\'ss'"
            ),
            "ALTER USER 'u'@'%' IDENTIFIED WITH caching_sha2_password BY '***'"
        );
        assert_eq!(
            redact_sql_passwords(
                "CREATE USER 'u'@'%' identified with 'mysql_native_password' by \"secret!\""
            ),
            "CREATE USER 'u'@'%' identified with 'mysql_native_password' by '***'"
        );
        let no_pwd = "GRANT SELECT ON `qf_test`.* TO 'u'@'%'";
        assert_eq!(redact_sql_passwords(no_pwd), no_pwd);
    }

    #[test]
    fn parse_grant_individual_clauses_matrix() {
        let cases = [
            "GRANT CREATE TEMPORARY TABLES ON `db`.* TO 'u'@'%'",
            "GRANT LOCK TABLES ON `db`.* TO 'u'@'%'",
            "GRANT CREATE VIEW ON `db`.* TO 'u'@'%'",
            "GRANT SHOW VIEW ON `db`.* TO 'u'@'%'",
            "GRANT TRIGGER ON `db`.* TO 'u'@'%'",
            "GRANT EVENT ON `db`.* TO 'u'@'%'",
            "GRANT INDEX ON `db`.* TO 'u'@'%'",
            "GRANT REFERENCES ON `db`.* TO 'u'@'%'",
            "GRANT ALTER ON `db`.* TO 'u'@'%'",
            "GRANT CREATE ON `db`.* TO 'u'@'%'",
            "GRANT DROP ON `db`.* TO 'u'@'%'",
            "GRANT SHOW DATABASES ON *.* TO 'u'@'%'",
            "GRANT CREATE USER ON *.* TO 'u'@'%'",
            "GRANT REPLICATION SLAVE ON *.* TO 'u'@'%'",
            "GRANT REPLICATION CLIENT ON *.* TO 'u'@'%'",
            "GRANT CREATE TABLESPACE ON *.* TO 'u'@'%'",
            "GRANT SHUTDOWN ON *.* TO 'u'@'%'",
            "GRANT SUPER ON *.* TO 'u'@'%'",
            "GRANT FILE ON *.* TO 'u'@'%'",
            "GRANT ALL ON `db`.* TO 'u'@'%'",
            "GRANT INSERT (a, b), REFERENCES (c) ON `db`.`t` TO 'u'@'%'",
            "GRANT SELECT ON `a%b`.* TO 'u'@'%'",
            "GRANT SELECT ON `a_b`.* TO 'u'@'%'",
            "GRANT PROXY ON 'a'@'localhost' TO 'b'@'localhost'",
            "GRANT 'r'@'%' TO 'u'@'%' WITH ADMIN OPTION",
            "GRANT CONNECTION_ADMIN, SESSION_VARIABLES_ADMIN ON *.* TO 'u'@'%'",
            "GRANT FLUSH_OPTIMIZER_COSTS, FLUSH_TABLES ON *.* TO 'u'@'%'",
            "GRANT BINLOG_ADMIN ON *.* TO 'u'@'%'",
            "GRANT EXECUTE ON PROCEDURE `s`.`p` TO 'u'@'%'",
            "GRANT EXECUTE ON FUNCTION `s`.`f` TO 'u'@'%'",
        ];
        for sql in cases {
            assert!(parse_grant_statement(sql).is_ok(), "failed to parse: {sql}");
        }
    }

    #[test]
    fn parse_grant_rejects_non_grant() {
        assert!(parse_grant_statement("REVOKE SELECT ON *.* FROM 'u'@'%'").is_err());
        assert!(parse_grant_statement("SELECT 1").is_err());
    }
}
