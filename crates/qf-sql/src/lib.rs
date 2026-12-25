//! Hand-written MySQL lexer, `DELIMITER`-aware statement splitter, classifier,
//! identifier/string quoting, and minimal DDL generators.

pub mod context;
pub mod ddl;
pub mod grants;
pub mod lexer;
pub mod splitter;
pub mod transform;

pub use context::{analyze_context, CompletionScope, SqlContext, TableRef};
pub use grants::{
    parse_grant_statement, redact_sql_passwords, AccountId, GrantScope, ParsedGrant, PrivilegeEntry,
};
pub use lexer::{Lexer, Span, SqlMode, Token, TokenKind};
pub use splitter::{
    split, statement_at, OwnedStatement, Statement, StatementKind, StatementWarning,
    StreamingSplitter,
};
pub use transform::{apply_pagination_limit, apply_row_limit, strip_definer, RowLimitOutcome};
