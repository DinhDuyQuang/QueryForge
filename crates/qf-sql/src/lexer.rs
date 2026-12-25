//! Hand-written, zero-allocation MySQL lexer preserving byte offsets.

use serde::{Deserialize, Serialize};

/// SQL dialect flags affecting lexing behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SqlMode {
    /// When `true`, double-quoted literals `"..."` are lexed as `QuotedIdent` instead of `String`.
    pub ansi_quotes: bool,
    /// When `true`, backslash `\` is treated as an ordinary character inside string literals.
    pub no_backslash_escapes: bool,
}

/// Half-open byte span `[start, end)` into the source SQL string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Lexical token category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenKind {
    Keyword,
    Ident,
    QuotedIdent,
    String,
    Number,
    LineComment,
    BlockComment,
    VersionComment,
    Operator,
    Delimiter,
    Whitespace,
    Variable,
    Punctuation,
    Unknown,
}

impl TokenKind {
    /// Returns `true` for whitespace and comment tokens.
    #[must_use]
    pub const fn is_trivia(self) -> bool {
        matches!(
            self,
            Self::Whitespace | Self::LineComment | Self::BlockComment | Self::VersionComment
        )
    }
}

/// Zero-allocation lexical token borrowing its slice from the input SQL text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: TokenKind,
    pub span: Span,
    pub text: &'a str,
}

/// Hand-written MySQL lexer over `&'a str`.
pub struct Lexer<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    delimiter: &'a str,
    mode: SqlMode,
}

impl<'a> Lexer<'a> {
    /// Creates a new lexer with default delimiter `";"`.
    #[must_use]
    pub fn new(input: &'a str, mode: SqlMode) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            delimiter: ";",
            mode,
        }
    }

    /// Creates a new lexer with an explicit active `delimiter`.
    #[must_use]
    pub fn with_delimiter(input: &'a str, delimiter: &'a str, mode: SqlMode) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
            delimiter: if delimiter.is_empty() { ";" } else { delimiter },
            mode,
        }
    }

    /// Updates the active delimiter mid-stream.
    pub fn set_delimiter(&mut self, delimiter: &'a str) {
        if !delimiter.is_empty() {
            self.delimiter = delimiter;
        }
    }

    /// Returns the current byte cursor position.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.pos
    }

    /// Sets the current byte cursor position (must lie on a UTF-8 char boundary).
    pub fn set_position(&mut self, pos: usize) {
        self.pos = pos.min(self.bytes.len());
    }

    /// Lexes the next token, or returns `None` at EOF.
    pub fn next_token(&mut self) -> Option<Token<'a>> {
        if self.pos >= self.bytes.len() {
            return None;
        }

        let start = self.pos;
        let b = self.bytes[self.pos];

        // 1. Whitespace
        if is_ascii_whitespace(b) {
            self.pos += 1;
            while self.pos < self.bytes.len() && is_ascii_whitespace(self.bytes[self.pos]) {
                self.pos += 1;
            }
            return Some(self.make_token(TokenKind::Whitespace, start));
        }

        // 2. Active delimiter (checked before operators/punctuation)
        if !self.delimiter.is_empty()
            && self.bytes[self.pos..].starts_with(self.delimiter.as_bytes())
        {
            self.pos += self.delimiter.len();
            return Some(self.make_token(TokenKind::Delimiter, start));
        }

        // 3. Comments: `#`, `-- `, `/* ... */`, `/*!...*/`
        if b == b'#' {
            self.scan_to_eol();
            return Some(self.make_token(TokenKind::LineComment, start));
        }

        if b == b'-' && self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1] == b'-' {
            let after_dashes = self.pos + 2;
            if after_dashes == self.bytes.len() || is_ascii_whitespace(self.bytes[after_dashes]) {
                self.scan_to_eol();
                return Some(self.make_token(TokenKind::LineComment, start));
            }
        }

        if b == b'/' && self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1] == b'*' {
            let is_version = self.pos + 2 < self.bytes.len() && self.bytes[self.pos + 2] == b'!';
            self.pos += 2;
            while self.pos + 1 < self.bytes.len() {
                if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                    self.pos += 2;
                    break;
                }
                self.pos += 1;
            }
            if self.pos + 1 == self.bytes.len() {
                self.pos = self.bytes.len();
            }
            let kind = if is_version {
                TokenKind::VersionComment
            } else {
                TokenKind::BlockComment
            };
            return Some(self.make_token(kind, start));
        }

        // 4. Quoted identifiers (`...`)
        if b == b'`' {
            self.scan_quoted(b'`', false);
            return Some(self.make_token(TokenKind::QuotedIdent, start));
        }

        // 5. Single-quoted string ('...')
        if b == b'\'' {
            self.scan_quoted(b'\'', !self.mode.no_backslash_escapes);
            return Some(self.make_token(TokenKind::String, start));
        }

        // 6. Double-quoted string or ANSI_QUOTES identifier ("...")
        if b == b'"' {
            if self.mode.ansi_quotes {
                self.scan_quoted(b'"', false);
                return Some(self.make_token(TokenKind::QuotedIdent, start));
            }
            self.scan_quoted(b'"', !self.mode.no_backslash_escapes);
            return Some(self.make_token(TokenKind::String, start));
        }

        // 7. Variables (@var, @@sys_var, @'quoted')
        if b == b'@' {
            self.scan_variable();
            return Some(self.make_token(TokenKind::Variable, start));
        }

        // 8. Hex/Bit prefixed literals: X'...', x'...', B'...', b'...'
        if matches!(b, b'x' | b'X' | b'b' | b'B')
            && self.pos + 1 < self.bytes.len()
            && self.bytes[self.pos + 1] == b'\''
        {
            self.pos += 1;
            self.scan_quoted(b'\'', false);
            return Some(self.make_token(TokenKind::Number, start));
        }

        // 9. Numeric literals
        if b.is_ascii_digit()
            || (b == b'.'
                && self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos + 1].is_ascii_digit())
        {
            self.scan_number();
            return Some(self.make_token(TokenKind::Number, start));
        }

        // 10. Identifiers & Keywords (ASCII + UTF-8)
        if is_ident_start(b) {
            self.scan_ident();
            let text = &self.input[start..self.pos];
            let kind = if is_mysql_keyword(text) {
                TokenKind::Keyword
            } else {
                TokenKind::Ident
            };
            return Some(Token {
                kind,
                span: Span {
                    start,
                    end: self.pos,
                },
                text,
            });
        }

        // 11. Multi-char operators
        if let Some(op_len) = self.match_multi_op() {
            self.pos += op_len;
            return Some(self.make_token(TokenKind::Operator, start));
        }

        // 12. Single-char operators & punctuation
        if matches!(
            b,
            b'=' | b'<'
                | b'>'
                | b'+'
                | b'-'
                | b'*'
                | b'/'
                | b'%'
                | b'!'
                | b'~'
                | b'^'
                | b'&'
                | b'|'
        ) {
            self.pos += 1;
            return Some(self.make_token(TokenKind::Operator, start));
        }

        if matches!(
            b,
            b'(' | b')' | b',' | b'.' | b';' | b':' | b'[' | b']' | b'{' | b'}'
        ) {
            self.pos += 1;
            return Some(self.make_token(TokenKind::Punctuation, start));
        }

        // 13. Fallback single char (UTF-8 safe)
        let ch_len = self.input[self.pos..]
            .chars()
            .next()
            .map_or(1, char::len_utf8);
        self.pos += ch_len;
        Some(self.make_token(TokenKind::Unknown, start))
    }

    #[inline]
    fn make_token(&self, kind: TokenKind, start: usize) -> Token<'a> {
        Token {
            kind,
            span: Span {
                start,
                end: self.pos,
            },
            text: &self.input[start..self.pos],
        }
    }

    #[inline]
    fn scan_to_eol(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
            self.pos += 1;
        }
    }

    fn scan_quoted(&mut self, quote: u8, allow_backslash: bool) {
        self.pos += 1; // opening quote
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if allow_backslash && b == b'\\' {
                self.pos += 1;
                if self.pos < self.bytes.len() {
                    let ch_len = if self.bytes[self.pos] < 0x80 {
                        1
                    } else {
                        self.input[self.pos..]
                            .chars()
                            .next()
                            .map_or(1, char::len_utf8)
                    };
                    self.pos += ch_len;
                }
                continue;
            }
            if b == quote {
                self.pos += 1;
                // Doubled quote escape: '' or "" or ``
                if self.pos < self.bytes.len() && self.bytes[self.pos] == quote {
                    self.pos += 1;
                    continue;
                }
                return;
            }
            if b < 0x80 {
                self.pos += 1;
            } else {
                let ch_len = self.input[self.pos..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                self.pos += ch_len;
            }
        }
    }

    fn scan_variable(&mut self) {
        self.pos += 1; // first '@'
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'@' {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            return;
        }
        match self.bytes[self.pos] {
            b'`' => self.scan_quoted(b'`', false),
            b'\'' => self.scan_quoted(b'\'', !self.mode.no_backslash_escapes),
            b'"' => self.scan_quoted(b'"', !self.mode.no_backslash_escapes),
            b if is_ident_start(b) => self.scan_ident(),
            _ => {}
        }
    }

    fn scan_number(&mut self) {
        // Hex / binary literals: 0x..., 0b...
        if self.bytes[self.pos] == b'0' && self.pos + 1 < self.bytes.len() {
            let next = self.bytes[self.pos + 1];
            if matches!(next, b'x' | b'X') {
                self.pos += 2;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_hexdigit() {
                    self.pos += 1;
                }
                return;
            }
            if matches!(next, b'b' | b'B') {
                self.pos += 2;
                while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'0' | b'1') {
                    self.pos += 1;
                }
                return;
            }
        }

        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let save = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let digit_start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == digit_start {
                self.pos = save;
            }
        }
    }

    fn scan_ident(&mut self) {
        while self.pos < self.bytes.len() {
            if !self.delimiter.is_empty()
                && self.bytes[self.pos..].starts_with(self.delimiter.as_bytes())
            {
                break;
            }
            let b = self.bytes[self.pos];
            if b < 0x80 {
                if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' {
                    self.pos += 1;
                } else {
                    break;
                }
            } else {
                let ch_len = self.input[self.pos..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
                self.pos += ch_len;
            }
        }
    }

    fn match_multi_op(&self) -> Option<usize> {
        let rest = &self.bytes[self.pos..];
        if rest.starts_with(b"<=>") || rest.starts_with(b"->>") {
            return Some(3);
        }
        if rest.starts_with(b"<=")
            || rest.starts_with(b">=")
            || rest.starts_with(b"<>")
            || rest.starts_with(b"!=")
            || rest.starts_with(b":=")
            || rest.starts_with(b"<<")
            || rest.starts_with(b">>")
            || rest.starts_with(b"||")
            || rest.starts_with(b"&&")
            || rest.starts_with(b"->")
        {
            return Some(2);
        }
        None
    }
}

#[inline]
const fn is_ascii_whitespace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c)
}

#[inline]
const fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b >= 0x80
}

/// Checks common MySQL keywords case-insensitively without allocation.
#[must_use]
pub fn is_mysql_keyword(word: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "ADD",
        "ALL",
        "ALTER",
        "AND",
        "AS",
        "ASC",
        "BEGIN",
        "BETWEEN",
        "BY",
        "CALL",
        "CASE",
        "CHECK",
        "COLUMN",
        "COMMIT",
        "CONSTRAINT",
        "CREATE",
        "DATABASE",
        "DEFAULT",
        "DEFINER",
        "DELETE",
        "DESC",
        "DESCRIBE",
        "DISTINCT",
        "DO",
        "DROP",
        "ELSE",
        "END",
        "ENGINE",
        "EVENT",
        "EXISTS",
        "EXPLAIN",
        "FALSE",
        "FOR",
        "FOREIGN",
        "FROM",
        "FULL",
        "FUNCTION",
        "GRANT",
        "GROUP",
        "HAVING",
        "IF",
        "IN",
        "INDEX",
        "INNER",
        "INSERT",
        "INTO",
        "IS",
        "JOIN",
        "KEY",
        "LEFT",
        "LIKE",
        "LIMIT",
        "NOT",
        "NULL",
        "ON",
        "OR",
        "ORDER",
        "OUTER",
        "PRIMARY",
        "PROCEDURE",
        "REFERENCES",
        "RENAME",
        "REPLACE",
        "RETURN",
        "RETURNS",
        "REVOKE",
        "RIGHT",
        "ROLLBACK",
        "SCHEMA",
        "SELECT",
        "SET",
        "SHOW",
        "START",
        "TABLE",
        "THEN",
        "TO",
        "TRANSACTION",
        "TRIGGER",
        "TRUE",
        "TRUNCATE",
        "UNION",
        "UNIQUE",
        "UPDATE",
        "USE",
        "USING",
        "VALUES",
        "VIEW",
        "WHEN",
        "WHERE",
        "WHILE",
        "WITH",
    ];
    KEYWORDS.iter().any(|kw| word.eq_ignore_ascii_case(kw))
}
