//! `DELIMITER`-aware SQL statement splitter, cursor statement finder,
//! and bounded-memory streaming splitter for large `.sql` files.

use crate::lexer::{Lexer, Span, SqlMode, TokenKind};
use serde::{Deserialize, Serialize};
use std::io::Read;

/// High-level SQL statement classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatementKind {
    Select,
    Insert,
    Update,
    Delete,
    Replace,
    Create,
    Alter,
    Drop,
    Truncate,
    Call,
    Show,
    Explain,
    Describe,
    Use,
    Set,
    Grant,
    Revoke,
    Transaction,
    Other,
}

/// Non-fatal diagnostics attached to a split statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatementWarning {
    /// A routine/trigger/event `BEGIN ... END` body was encountered while the
    /// active delimiter was still `;` (likely missing a `DELIMITER` directive).
    RoutineMissingDelimiter,
}

/// Borrowed SQL statement slice produced by [`split`] and [`statement_at`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement<'a> {
    pub range: Span,
    pub text: &'a str,
    pub kind: StatementKind,
    pub warnings: Vec<StatementWarning>,
}

/// Owned SQL statement produced by [`StreamingSplitter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedStatement {
    pub range: Span,
    pub text: String,
    pub kind: StatementKind,
    pub warnings: Vec<StatementWarning>,
}

/// Splits a SQL script into individual statements, honoring `DELIMITER` directives.
#[must_use]
pub fn split(input: &str, mode: SqlMode) -> Vec<Statement<'_>> {
    let mut out = Vec::new();
    let mut delimiter = ";";
    let mut lexer = Lexer::with_delimiter(input, delimiter, mode);

    let mut stmt_start: Option<usize> = None;
    let mut stmt_end: usize = 0;
    let mut first_word: Option<&str> = None;
    let mut is_create_routine = false;
    let mut has_begin = false;
    let mut token_index_in_stmt: usize = 0;

    while lexer.position() < input.len() {
        let pos = lexer.position();

        // Check for line-leading `DELIMITER <new_delim>` when not inside a statement.
        if stmt_start.is_none() && is_at_line_start(input, pos) {
            if let Some((new_delim, line_end)) = parse_delimiter_directive(input, pos) {
                delimiter = new_delim;
                lexer.set_delimiter(delimiter);
                lexer.set_position(line_end);
                continue;
            }
        }

        let Some(tok) = lexer.next_token() else {
            break;
        };

        if tok.kind == TokenKind::Delimiter {
            if let Some(start) = stmt_start.take() {
                let end = stmt_end.max(start);
                let warnings = if is_create_routine && has_begin && delimiter == ";" {
                    vec![StatementWarning::RoutineMissingDelimiter]
                } else {
                    Vec::new()
                };
                out.push(Statement {
                    range: Span { start, end },
                    text: &input[start..end],
                    kind: classify_statement(first_word),
                    warnings,
                });
            }
            first_word = None;
            is_create_routine = false;
            has_begin = false;
            token_index_in_stmt = 0;
            continue;
        }

        if tok.kind.is_trivia() && tok.kind != TokenKind::VersionComment {
            continue;
        }

        if stmt_start.is_none() {
            stmt_start = Some(tok.span.start);
        }
        stmt_end = tok.span.end;
        token_index_in_stmt += 1;

        if first_word.is_none() {
            first_word = Some(tok.text);
        } else if token_index_in_stmt <= 5
            && first_word.is_some_and(|w| w.eq_ignore_ascii_case("CREATE"))
            && (tok.text.eq_ignore_ascii_case("PROCEDURE")
                || tok.text.eq_ignore_ascii_case("FUNCTION")
                || tok.text.eq_ignore_ascii_case("TRIGGER")
                || tok.text.eq_ignore_ascii_case("EVENT"))
        {
            is_create_routine = true;
        } else if is_create_routine && tok.text.eq_ignore_ascii_case("BEGIN") {
            has_begin = true;
        }
    }

    if let Some(start) = stmt_start {
        let end = stmt_end.max(start);
        let warnings = if is_create_routine && has_begin && delimiter == ";" {
            vec![StatementWarning::RoutineMissingDelimiter]
        } else {
            Vec::new()
        };
        out.push(Statement {
            range: Span { start, end },
            text: &input[start..end],
            kind: classify_statement(first_word),
            warnings,
        });
    }

    out
}

/// Returns the statement containing `cursor_byte` (or immediately preceding it before a delimiter).
#[must_use]
pub fn statement_at(input: &str, cursor_byte: usize, mode: SqlMode) -> Option<Statement<'_>> {
    let cursor = cursor_byte.min(input.len());
    let stmts = split(input, mode);

    if let Some(found) = stmts
        .iter()
        .find(|s| s.range.start <= cursor && cursor <= s.range.end)
    {
        return Some(found.clone());
    }

    // If cursor is on whitespace/delimiter immediately after a statement, pick the preceding one
    // provided there is no subsequent statement starting before `cursor`.
    stmts.into_iter().rfind(|s| s.range.end < cursor)
}

/// Streaming, bounded-memory SQL statement splitter for `impl Read`.
pub struct StreamingSplitter<R: Read> {
    reader: R,
    buf: String,
    raw_tail: Vec<u8>,
    eof: bool,
    mode: SqlMode,
    delimiter: String,
    global_offset: usize,
    chunk_size: usize,
}

impl<R: Read> StreamingSplitter<R> {
    /// Creates a new `StreamingSplitter` with a 64 KiB read buffer.
    #[must_use]
    pub fn new(reader: R, mode: SqlMode) -> Self {
        Self::with_chunk_size(reader, mode, 64 * 1024)
    }

    /// Creates a new `StreamingSplitter` with a custom read chunk size (useful for testing).
    #[must_use]
    pub fn with_chunk_size(reader: R, mode: SqlMode, chunk_size: usize) -> Self {
        Self {
            reader,
            buf: String::new(),
            raw_tail: Vec::new(),
            eof: false,
            mode,
            delimiter: ";".to_string(),
            global_offset: 0,
            chunk_size: chunk_size.max(1),
        }
    }

    fn read_more(&mut self) -> Result<bool, std::io::Error> {
        if self.eof {
            return Ok(false);
        }
        let mut chunk = vec![0_u8; self.chunk_size];
        loop {
            let n = self.reader.read(&mut chunk)?;
            if n == 0 {
                self.eof = true;
                if !self.raw_tail.is_empty() {
                    let s = String::from_utf8_lossy(&self.raw_tail);
                    self.buf.push_str(&s);
                    self.raw_tail.clear();
                }
                return Ok(false);
            }
            self.raw_tail.extend_from_slice(&chunk[..n]);
            match std::str::from_utf8(&self.raw_tail) {
                Ok(valid) => {
                    self.buf.push_str(valid);
                    self.raw_tail.clear();
                    return Ok(true);
                }
                Err(err) => {
                    let valid_up_to = err.valid_up_to();
                    if valid_up_to > 0 {
                        if let Ok(valid) = std::str::from_utf8(&self.raw_tail[..valid_up_to]) {
                            self.buf.push_str(valid);
                        }
                        self.raw_tail.drain(..valid_up_to);
                        return Ok(true);
                    }
                    if err.error_len().is_some() {
                        // Invalid UTF-8 byte sequence: decode lossily and continue
                        let lossy = String::from_utf8_lossy(&self.raw_tail).into_owned();
                        self.buf.push_str(&lossy);
                        self.raw_tail.clear();
                        return Ok(true);
                    }
                    // Incomplete multi-byte UTF-8 character at chunk end: read more bytes
                }
            }
        }
    }

    /// Reads and returns the next complete statement from the stream.
    fn next_statement(&mut self) -> Option<Result<OwnedStatement, std::io::Error>> {
        loop {
            // Ensure we have at least some data unless EOF
            if self.buf.is_empty() && !self.eof {
                if let Err(err) = self.read_more() {
                    return Some(Err(err));
                }
            }

            if self.buf.is_empty() && self.eof {
                return None;
            }

            // Try to find a complete statement or delimiter directive in `self.buf`.
            enum Action {
                NeedMoreData,
                ConsumePrefix(usize, Option<String>),
                Emit {
                    start: usize,
                    end: usize,
                    consume_to: usize,
                    kind: StatementKind,
                    warnings: Vec<StatementWarning>,
                },
            }

            let action = {
                let input = self.buf.as_str();
                let mut lexer = Lexer::with_delimiter(input, &self.delimiter, self.mode);
                let mut stmt_start: Option<usize> = None;
                let mut stmt_end: usize = 0;
                let mut first_word: Option<&str> = None;
                let mut is_create_routine = false;
                let mut has_begin = false;
                let mut token_index: usize = 0;
                let mut result = Action::NeedMoreData;

                while lexer.position() < input.len() {
                    let pos = lexer.position();

                    if stmt_start.is_none() && is_at_line_start(input, pos) {
                        // If we haven't seen '\n' yet and not at EOF, a DELIMITER line could be incomplete
                        if !self.eof && !input[pos..].contains('\n') {
                            let rest_trim = input[pos..].trim_start_matches([' ', '\t']);
                            if rest_trim.len() <= 10
                                || rest_trim
                                    .as_bytes()
                                    .get(..9)
                                    .is_some_and(|p| p.eq_ignore_ascii_case(b"DELIMITER"))
                            {
                                result = Action::NeedMoreData;
                                break;
                            }
                        }
                        if let Some((new_delim, line_end)) = parse_delimiter_directive(input, pos) {
                            result = Action::ConsumePrefix(line_end, Some(new_delim.to_string()));
                            break;
                        }
                    }

                    let Some(tok) = lexer.next_token() else {
                        break;
                    };

                    if tok.kind == TokenKind::Delimiter {
                        if let Some(start) = stmt_start {
                            let end = stmt_end.max(start);
                            let warnings =
                                if is_create_routine && has_begin && self.delimiter == ";" {
                                    vec![StatementWarning::RoutineMissingDelimiter]
                                } else {
                                    Vec::new()
                                };
                            result = Action::Emit {
                                start,
                                end,
                                consume_to: tok.span.end,
                                kind: classify_statement(first_word),
                                warnings,
                            };
                        } else {
                            result = Action::ConsumePrefix(tok.span.end, None);
                        }
                        break;
                    }

                    if tok.kind.is_trivia() && tok.kind != TokenKind::VersionComment {
                        continue;
                    }

                    if stmt_start.is_none() {
                        stmt_start = Some(tok.span.start);
                    }
                    stmt_end = tok.span.end;
                    token_index += 1;

                    if first_word.is_none() {
                        first_word = Some(tok.text);
                    } else if token_index <= 5
                        && first_word.is_some_and(|w| w.eq_ignore_ascii_case("CREATE"))
                        && (tok.text.eq_ignore_ascii_case("PROCEDURE")
                            || tok.text.eq_ignore_ascii_case("FUNCTION")
                            || tok.text.eq_ignore_ascii_case("TRIGGER")
                            || tok.text.eq_ignore_ascii_case("EVENT"))
                    {
                        is_create_routine = true;
                    } else if is_create_routine && tok.text.eq_ignore_ascii_case("BEGIN") {
                        has_begin = true;
                    }
                }

                if matches!(result, Action::NeedMoreData) && self.eof {
                    if let Some(start) = stmt_start {
                        let end = stmt_end.max(start);
                        let warnings = if is_create_routine && has_begin && self.delimiter == ";" {
                            vec![StatementWarning::RoutineMissingDelimiter]
                        } else {
                            Vec::new()
                        };
                        result = Action::Emit {
                            start,
                            end,
                            consume_to: input.len(),
                            kind: classify_statement(first_word),
                            warnings,
                        };
                    } else {
                        result = Action::ConsumePrefix(input.len(), None);
                    }
                }

                result
            };

            match action {
                Action::NeedMoreData => {
                    if let Err(err) = self.read_more() {
                        return Some(Err(err));
                    }
                }
                Action::ConsumePrefix(consume_to, new_delim) => {
                    if let Some(d) = new_delim {
                        self.delimiter = d;
                    }
                    self.buf.drain(..consume_to);
                    self.global_offset += consume_to;
                }
                Action::Emit {
                    start,
                    end,
                    consume_to,
                    kind,
                    warnings,
                } => {
                    let text = self.buf[start..end].to_string();
                    let range = Span {
                        start: self.global_offset + start,
                        end: self.global_offset + end,
                    };
                    self.buf.drain(..consume_to);
                    self.global_offset += consume_to;
                    return Some(Ok(OwnedStatement {
                        range,
                        text,
                        kind,
                        warnings,
                    }));
                }
            }
        }
    }
}

impl<R: Read> Iterator for StreamingSplitter<R> {
    type Item = Result<OwnedStatement, std::io::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_statement()
    }
}

#[inline]
fn is_at_line_start(input: &str, mut pos: usize) -> bool {
    let bytes = input.as_bytes();
    while pos > 0 && matches!(bytes[pos - 1], b' ' | b'\t') {
        pos -= 1;
    }
    pos == 0 || bytes[pos - 1] == b'\n'
}

fn parse_delimiter_directive(input: &str, line_start: usize) -> Option<(&str, usize)> {
    let bytes = input.as_bytes();
    let mut p = line_start;
    while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
        p += 1;
    }

    let kw = b"DELIMITER";
    if p + kw.len() > bytes.len() {
        return None;
    }
    if !bytes[p..p + kw.len()].eq_ignore_ascii_case(kw) {
        return None;
    }
    p += kw.len();

    // Must be followed by space/tab
    if p >= bytes.len() || !matches!(bytes[p], b' ' | b'\t') {
        return None;
    }
    while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
        p += 1;
    }

    let delim_start = p;
    while p < bytes.len() && !matches!(bytes[p], b' ' | b'\t' | b'\r' | b'\n') {
        p += 1;
    }
    if p == delim_start {
        return None;
    }
    let delim = &input[delim_start..p];

    // Consume to end of line (including '\n')
    while p < bytes.len() && bytes[p] != b'\n' {
        p += 1;
    }
    if p < bytes.len() && bytes[p] == b'\n' {
        p += 1;
    }

    Some((delim, p))
}

fn classify_statement(first_word: Option<&str>) -> StatementKind {
    let Some(w) = first_word else {
        return StatementKind::Other;
    };
    if w.eq_ignore_ascii_case("SELECT") || w.eq_ignore_ascii_case("WITH") {
        StatementKind::Select
    } else if w.eq_ignore_ascii_case("INSERT") {
        StatementKind::Insert
    } else if w.eq_ignore_ascii_case("UPDATE") {
        StatementKind::Update
    } else if w.eq_ignore_ascii_case("DELETE") {
        StatementKind::Delete
    } else if w.eq_ignore_ascii_case("REPLACE") {
        StatementKind::Replace
    } else if w.eq_ignore_ascii_case("CREATE") {
        StatementKind::Create
    } else if w.eq_ignore_ascii_case("ALTER") {
        StatementKind::Alter
    } else if w.eq_ignore_ascii_case("DROP") {
        StatementKind::Drop
    } else if w.eq_ignore_ascii_case("TRUNCATE") {
        StatementKind::Truncate
    } else if w.eq_ignore_ascii_case("CALL") {
        StatementKind::Call
    } else if w.eq_ignore_ascii_case("SHOW") {
        StatementKind::Show
    } else if w.eq_ignore_ascii_case("EXPLAIN") {
        StatementKind::Explain
    } else if w.eq_ignore_ascii_case("DESCRIBE") || w.eq_ignore_ascii_case("DESC") {
        StatementKind::Describe
    } else if w.eq_ignore_ascii_case("USE") {
        StatementKind::Use
    } else if w.eq_ignore_ascii_case("SET") {
        StatementKind::Set
    } else if w.eq_ignore_ascii_case("GRANT") {
        StatementKind::Grant
    } else if w.eq_ignore_ascii_case("REVOKE") {
        StatementKind::Revoke
    } else if w.eq_ignore_ascii_case("BEGIN")
        || w.eq_ignore_ascii_case("START")
        || w.eq_ignore_ascii_case("COMMIT")
        || w.eq_ignore_ascii_case("ROLLBACK")
    {
        StatementKind::Transaction
    } else {
        StatementKind::Other
    }
}
