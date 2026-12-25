//! Unified application error model (`AppError`) with stable `ErrorCode`s,
//! i18n parameters, MySQL error mapping, and automatic secret redaction.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use ts_rs::TS;

/// High-level origin of an [`AppError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SourceKind {
    Connection,
    Ssh,
    Tls,
    Auth,
    Sql,
    Io,
    Store,
    Secret,
    Task,
    Validation,
    Internal,
}

/// Stable, machine-readable error codes mapped to EN/VI UI translations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ErrorCode {
    #[serde(rename = "Conn.Refused")]
    ConnRefused,
    #[serde(rename = "Conn.Timeout")]
    ConnTimeout,
    #[serde(rename = "Conn.HostUnreachable")]
    ConnHostUnreachable,
    #[serde(rename = "Conn.Lost")]
    ConnLost,
    #[serde(rename = "Conn.ServerGoneAway")]
    ConnServerGoneAway,
    #[serde(rename = "Conn.PoolExhausted")]
    ConnPoolExhausted,
    #[serde(rename = "Conn.AlreadyOpen")]
    ConnAlreadyOpen,
    #[serde(rename = "Conn.NotFound")]
    ConnNotFound,

    #[serde(rename = "Ssh.AuthFailed")]
    SshAuthFailed,
    #[serde(rename = "Ssh.HostKeyMismatch")]
    SshHostKeyMismatch,
    #[serde(rename = "Ssh.HostKeyUnknown")]
    SshHostKeyUnknown,
    #[serde(rename = "Ssh.ChannelFailed")]
    SshChannelFailed,
    #[serde(rename = "Ssh.KeyInvalid")]
    SshKeyInvalid,
    #[serde(rename = "Ssh.PassphraseRequired")]
    SshPassphraseRequired,
    #[serde(rename = "Ssh.TunnelClosed")]
    SshTunnelClosed,

    #[serde(rename = "Tls.HandshakeFailed")]
    TlsHandshakeFailed,
    #[serde(rename = "Tls.CertInvalid")]
    TlsCertInvalid,
    #[serde(rename = "Tls.CaNotFound")]
    TlsCaNotFound,

    #[serde(rename = "Auth.AccessDenied")]
    AuthAccessDenied,
    #[serde(rename = "Auth.PluginUnsupported")]
    AuthPluginUnsupported,
    #[serde(rename = "Auth.PasswordExpired")]
    AuthPasswordExpired,

    #[serde(rename = "Sql.Syntax")]
    SqlSyntax,
    #[serde(rename = "Sql.DuplicateEntry")]
    SqlDuplicateEntry,
    #[serde(rename = "Sql.TableNotFound")]
    SqlTableNotFound,
    #[serde(rename = "Sql.DatabaseNotFound")]
    SqlDatabaseNotFound,
    #[serde(rename = "Sql.PermissionDenied")]
    SqlPermissionDenied,
    #[serde(rename = "Sql.LockWaitTimeout")]
    SqlLockWaitTimeout,
    #[serde(rename = "Sql.Deadlock")]
    SqlDeadlock,
    #[serde(rename = "Sql.Interrupted")]
    SqlInterrupted,
    #[serde(rename = "Sql.DataTruncated")]
    SqlDataTruncated,
    #[serde(rename = "Sql.ForeignKeyParent")]
    SqlForeignKeyParent,
    #[serde(rename = "Sql.ForeignKeyChild")]
    SqlForeignKeyChild,
    #[serde(rename = "Sql.InvalidValue")]
    SqlInvalidValue,
    #[serde(rename = "Sql.UnknownColumn")]
    SqlUnknownColumn,
    #[serde(rename = "Sql.QueryTooLarge")]
    SqlQueryTooLarge,
    #[serde(rename = "Sql.ExecutionFailed")]
    SqlExecutionFailed,

    #[serde(rename = "Io.NotFound")]
    IoNotFound,
    #[serde(rename = "Io.PermissionDenied")]
    IoPermissionDenied,
    #[serde(rename = "Io.DiskFull")]
    IoDiskFull,
    #[serde(rename = "Io.Failed")]
    IoFailed,

    #[serde(rename = "Store.Corrupted")]
    StoreCorrupted,
    #[serde(rename = "Store.MigrationFailed")]
    StoreMigrationFailed,
    #[serde(rename = "Store.NotFound")]
    StoreNotFound,
    #[serde(rename = "Store.Conflict")]
    StoreConflict,
    #[serde(rename = "Store.Failed")]
    StoreFailed,

    #[serde(rename = "Secret.KeyringUnavailable")]
    SecretKeyringUnavailable,
    #[serde(rename = "Secret.VaultLocked")]
    SecretVaultLocked,
    #[serde(rename = "Secret.BadMasterPassword")]
    SecretBadMasterPassword,
    #[serde(rename = "Secret.VaultCorrupted")]
    SecretVaultCorrupted,
    #[serde(rename = "Secret.NotFound")]
    SecretNotFound,
    #[serde(rename = "Secret.Failed")]
    SecretFailed,

    #[serde(rename = "Task.Cancelled")]
    TaskCancelled,
    #[serde(rename = "Task.NotFound")]
    TaskNotFound,
    #[serde(rename = "Task.Panicked")]
    TaskPanicked,

    #[serde(rename = "Validation.OutOfRange")]
    ValidationOutOfRange,
    #[serde(rename = "Validation.InvalidFormat")]
    ValidationInvalidFormat,
    #[serde(rename = "Validation.Required")]
    ValidationRequired,
    #[serde(rename = "Validation.Failed")]
    ValidationFailed,

    #[serde(rename = "Internal")]
    Internal,
}

impl ErrorCode {
    /// Returns the canonical dot-separated string code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConnRefused => "Conn.Refused",
            Self::ConnTimeout => "Conn.Timeout",
            Self::ConnHostUnreachable => "Conn.HostUnreachable",
            Self::ConnLost => "Conn.Lost",
            Self::ConnServerGoneAway => "Conn.ServerGoneAway",
            Self::ConnPoolExhausted => "Conn.PoolExhausted",
            Self::ConnAlreadyOpen => "Conn.AlreadyOpen",
            Self::ConnNotFound => "Conn.NotFound",
            Self::SshAuthFailed => "Ssh.AuthFailed",
            Self::SshHostKeyMismatch => "Ssh.HostKeyMismatch",
            Self::SshHostKeyUnknown => "Ssh.HostKeyUnknown",
            Self::SshChannelFailed => "Ssh.ChannelFailed",
            Self::SshKeyInvalid => "Ssh.KeyInvalid",
            Self::SshPassphraseRequired => "Ssh.PassphraseRequired",
            Self::SshTunnelClosed => "Ssh.TunnelClosed",
            Self::TlsHandshakeFailed => "Tls.HandshakeFailed",
            Self::TlsCertInvalid => "Tls.CertInvalid",
            Self::TlsCaNotFound => "Tls.CaNotFound",
            Self::AuthAccessDenied => "Auth.AccessDenied",
            Self::AuthPluginUnsupported => "Auth.PluginUnsupported",
            Self::AuthPasswordExpired => "Auth.PasswordExpired",
            Self::SqlSyntax => "Sql.Syntax",
            Self::SqlDuplicateEntry => "Sql.DuplicateEntry",
            Self::SqlTableNotFound => "Sql.TableNotFound",
            Self::SqlDatabaseNotFound => "Sql.DatabaseNotFound",
            Self::SqlPermissionDenied => "Sql.PermissionDenied",
            Self::SqlLockWaitTimeout => "Sql.LockWaitTimeout",
            Self::SqlDeadlock => "Sql.Deadlock",
            Self::SqlInterrupted => "Sql.Interrupted",
            Self::SqlDataTruncated => "Sql.DataTruncated",
            Self::SqlForeignKeyParent => "Sql.ForeignKeyParent",
            Self::SqlForeignKeyChild => "Sql.ForeignKeyChild",
            Self::SqlInvalidValue => "Sql.InvalidValue",
            Self::SqlUnknownColumn => "Sql.UnknownColumn",
            Self::SqlQueryTooLarge => "Sql.QueryTooLarge",
            Self::SqlExecutionFailed => "Sql.ExecutionFailed",
            Self::IoNotFound => "Io.NotFound",
            Self::IoPermissionDenied => "Io.PermissionDenied",
            Self::IoDiskFull => "Io.DiskFull",
            Self::IoFailed => "Io.Failed",
            Self::StoreCorrupted => "Store.Corrupted",
            Self::StoreMigrationFailed => "Store.MigrationFailed",
            Self::StoreNotFound => "Store.NotFound",
            Self::StoreConflict => "Store.Conflict",
            Self::StoreFailed => "Store.Failed",
            Self::SecretKeyringUnavailable => "Secret.KeyringUnavailable",
            Self::SecretVaultLocked => "Secret.VaultLocked",
            Self::SecretBadMasterPassword => "Secret.BadMasterPassword",
            Self::SecretVaultCorrupted => "Secret.VaultCorrupted",
            Self::SecretNotFound => "Secret.NotFound",
            Self::SecretFailed => "Secret.Failed",
            Self::TaskCancelled => "Task.Cancelled",
            Self::TaskNotFound => "Task.NotFound",
            Self::TaskPanicked => "Task.Panicked",
            Self::ValidationOutOfRange => "Validation.OutOfRange",
            Self::ValidationInvalidFormat => "Validation.InvalidFormat",
            Self::ValidationRequired => "Validation.Required",
            Self::ValidationFailed => "Validation.Failed",
            Self::Internal => "Internal",
        }
    }
}

/// Unified error returned by all Tauri IPC commands and backend crates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppError {
    pub code: ErrorCode,
    pub params: BTreeMap<String, String>,
    pub detail: Option<String>,
    pub source_kind: SourceKind,
}

impl AppError {
    /// Creates a new `AppError` with empty `params` and no `detail`.
    #[must_use]
    pub fn new(code: ErrorCode, source_kind: SourceKind) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
            detail: None,
            source_kind,
        }
    }

    /// Inserts a translation parameter.
    #[must_use]
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }

    /// Attaches a technical detail string after running automatic secret redaction.
    #[must_use]
    pub fn with_detail(mut self, detail: impl AsRef<str>) -> Self {
        self.detail = Some(redact_detail(detail.as_ref(), &[]));
        self
    }

    /// Attaches a technical detail string while explicitly redacting `known_secrets`.
    #[must_use]
    pub fn with_redacted_detail(mut self, detail: impl AsRef<str>, known_secrets: &[&str]) -> Self {
        self.detail = Some(redact_detail(detail.as_ref(), known_secrets));
        self
    }

    /// Constructs an `Internal` error with redacted detail.
    #[must_use]
    pub fn internal(detail: impl AsRef<str>) -> Self {
        Self::new(ErrorCode::Internal, SourceKind::Internal).with_detail(detail)
    }

    /// Constructs a validation error targeting a specific field.
    #[must_use]
    pub fn validation(code: ErrorCode, field: impl Into<String>, detail: impl AsRef<str>) -> Self {
        Self::new(code, SourceKind::Validation)
            .with_param("field", field)
            .with_detail(detail)
    }

    /// Maps a MySQL server or client error code + optional SQLSTATE into `AppError`.
    #[must_use]
    pub fn from_mysql_error(mysql_code: u16, sql_state: Option<&str>, message: &str) -> Self {
        let (code, source_kind) = match mysql_code {
            1044 | 1142 | 1143 | 1227 => (ErrorCode::SqlPermissionDenied, SourceKind::Sql),
            1045 | 1698 => (ErrorCode::AuthAccessDenied, SourceKind::Auth),
            1049 => (ErrorCode::SqlDatabaseNotFound, SourceKind::Sql),
            1054 => (ErrorCode::SqlUnknownColumn, SourceKind::Sql),
            1062 => (ErrorCode::SqlDuplicateEntry, SourceKind::Sql),
            1064 | 1149 => (ErrorCode::SqlSyntax, SourceKind::Sql),
            1146 => (ErrorCode::SqlTableNotFound, SourceKind::Sql),
            1205 => (ErrorCode::SqlLockWaitTimeout, SourceKind::Sql),
            1213 => (ErrorCode::SqlDeadlock, SourceKind::Sql),
            1251 | 1524 => (ErrorCode::AuthPluginUnsupported, SourceKind::Auth),
            1264 | 1265 | 1406 => (ErrorCode::SqlDataTruncated, SourceKind::Sql),
            1317 => (ErrorCode::SqlInterrupted, SourceKind::Sql),
            1366 => (ErrorCode::SqlInvalidValue, SourceKind::Sql),
            1451 => (ErrorCode::SqlForeignKeyParent, SourceKind::Sql),
            1452 => (ErrorCode::SqlForeignKeyChild, SourceKind::Sql),
            1820 | 1862 => (ErrorCode::AuthPasswordExpired, SourceKind::Auth),
            1153 | 2020 => (ErrorCode::SqlQueryTooLarge, SourceKind::Sql),
            2002 | 2003 => (ErrorCode::ConnRefused, SourceKind::Connection),
            2006 => (ErrorCode::ConnServerGoneAway, SourceKind::Connection),
            2013 => (ErrorCode::ConnLost, SourceKind::Connection),
            _ => (ErrorCode::SqlExecutionFailed, SourceKind::Sql),
        };

        let mut err = Self::new(code, source_kind)
            .with_param("mysql_code", mysql_code.to_string())
            .with_detail(message);

        if let Some(state) = sql_state {
            err = err.with_param("sql_state", state);
        }

        err
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code.as_str())?;
        if let Some(detail) = &self.detail {
            write!(f, ": {detail}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        use std::io::ErrorKind;
        let (code, source_kind) = match err.kind() {
            ErrorKind::NotFound => (ErrorCode::IoNotFound, SourceKind::Io),
            ErrorKind::PermissionDenied => (ErrorCode::IoPermissionDenied, SourceKind::Io),
            ErrorKind::TimedOut => (ErrorCode::ConnTimeout, SourceKind::Connection),
            ErrorKind::ConnectionRefused => (ErrorCode::ConnRefused, SourceKind::Connection),
            ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted => {
                (ErrorCode::ConnLost, SourceKind::Connection)
            }
            _ => (ErrorCode::IoFailed, SourceKind::Io),
        };
        Self::new(code, source_kind).with_detail(err.to_string())
    }
}

/// Redacts `known_secrets`, URI credentials (`scheme://user:pass@host`), and
/// common `key=value` secret tokens from diagnostic strings.
#[must_use]
pub fn redact_detail(input: &str, known_secrets: &[&str]) -> String {
    let mut out = input.to_string();

    for secret in known_secrets {
        if !secret.is_empty() {
            out = out.replace(secret, "***");
        }
    }

    out = redact_uri_passwords(&out);
    out = redact_kv_secrets(&out);
    out
}

fn redact_uri_passwords(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(scheme_rel) = input[cursor..].find("://") {
        let authority_start = cursor + scheme_rel + 3;
        result.push_str(&input[cursor..authority_start]);

        let rest = &input[authority_start..];
        let authority_end_rel = rest
            .find(['/', '?', '#', ' ', '\t', '\r', '\n'])
            .unwrap_or(rest.len());
        let authority = &rest[..authority_end_rel];

        if let Some(at_pos) = authority.rfind('@') {
            let userinfo = &authority[..at_pos];
            if let Some(colon_pos) = userinfo.find(':') {
                result.push_str(&userinfo[..=colon_pos]);
                result.push_str("***");
                result.push_str(&authority[at_pos..]);
            } else {
                result.push_str(authority);
            }
        } else {
            result.push_str(authority);
        }

        cursor = authority_start + authority_end_rel;
    }

    result.push_str(&input[cursor..]);
    result
}

fn redact_kv_secrets(input: &str) -> String {
    const KEYS: [&str; 4] = ["password", "passphrase", "secret", "pwd"];
    let mut out = input.to_string();

    for key in KEYS {
        out = redact_single_kv_key(&out, key);
    }

    out
}

fn redact_single_kv_key(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut result = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_idx) = lower[cursor..].find(key) {
        let idx = cursor + rel_idx;
        let boundary_ok = idx == 0
            || !input[..idx]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let after_key = idx + key.len();
        let bytes = input.as_bytes();

        if boundary_ok && after_key < bytes.len() && bytes[after_key] == b'=' {
            let val_start = after_key + 1;
            result.push_str(&input[cursor..val_start]);

            let val_rest = &input[val_start..];
            let val_end_rel =
                if let Some(quote) = val_rest.chars().next().filter(|c| *c == '\'' || *c == '"') {
                    val_rest[1..]
                        .find(quote)
                        .map_or(val_rest.len(), |end| end + 2)
                } else {
                    val_rest
                        .find(|c: char| c.is_whitespace() || matches!(c, ';' | '&' | ',' | ')'))
                        .unwrap_or(val_rest.len())
                };

            result.push_str("***");
            cursor = val_start + val_end_rel;
        } else {
            result.push_str(&input[cursor..after_key]);
            cursor = after_key;
        }
    }

    result.push_str(&input[cursor..]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_mysql_error_codes() {
        let cases: &[(u16, Option<&str>, ErrorCode, SourceKind)] = &[
            (
                1044,
                Some("42000"),
                ErrorCode::SqlPermissionDenied,
                SourceKind::Sql,
            ),
            (
                1045,
                Some("28000"),
                ErrorCode::AuthAccessDenied,
                SourceKind::Auth,
            ),
            (
                1049,
                Some("42000"),
                ErrorCode::SqlDatabaseNotFound,
                SourceKind::Sql,
            ),
            (
                1054,
                Some("42S22"),
                ErrorCode::SqlUnknownColumn,
                SourceKind::Sql,
            ),
            (
                1062,
                Some("23000"),
                ErrorCode::SqlDuplicateEntry,
                SourceKind::Sql,
            ),
            (1064, Some("42000"), ErrorCode::SqlSyntax, SourceKind::Sql),
            (
                1142,
                Some("42000"),
                ErrorCode::SqlPermissionDenied,
                SourceKind::Sql,
            ),
            (
                1146,
                Some("42S02"),
                ErrorCode::SqlTableNotFound,
                SourceKind::Sql,
            ),
            (
                1205,
                Some("HY000"),
                ErrorCode::SqlLockWaitTimeout,
                SourceKind::Sql,
            ),
            (1213, Some("40001"), ErrorCode::SqlDeadlock, SourceKind::Sql),
            (
                1264,
                Some("22003"),
                ErrorCode::SqlDataTruncated,
                SourceKind::Sql,
            ),
            (
                1317,
                Some("70100"),
                ErrorCode::SqlInterrupted,
                SourceKind::Sql,
            ),
            (
                1366,
                Some("HY000"),
                ErrorCode::SqlInvalidValue,
                SourceKind::Sql,
            ),
            (
                1406,
                Some("22001"),
                ErrorCode::SqlDataTruncated,
                SourceKind::Sql,
            ),
            (
                1451,
                Some("23000"),
                ErrorCode::SqlForeignKeyParent,
                SourceKind::Sql,
            ),
            (
                1452,
                Some("23000"),
                ErrorCode::SqlForeignKeyChild,
                SourceKind::Sql,
            ),
            (
                1820,
                Some("HY000"),
                ErrorCode::AuthPasswordExpired,
                SourceKind::Auth,
            ),
            (2002, None, ErrorCode::ConnRefused, SourceKind::Connection),
            (2003, None, ErrorCode::ConnRefused, SourceKind::Connection),
            (
                2006,
                None,
                ErrorCode::ConnServerGoneAway,
                SourceKind::Connection,
            ),
            (2013, None, ErrorCode::ConnLost, SourceKind::Connection),
            (
                9999,
                Some("HY000"),
                ErrorCode::SqlExecutionFailed,
                SourceKind::Sql,
            ),
        ];

        assert!(cases.len() >= 15);

        for (mysql_code, sql_state, expected_code, expected_source) in cases {
            let err = AppError::from_mysql_error(*mysql_code, *sql_state, "sample error");
            assert_eq!(err.code, *expected_code);
            assert_eq!(err.source_kind, *expected_source);
            assert_eq!(
                err.params.get("mysql_code").map(String::as_str),
                Some(mysql_code.to_string().as_str())
            );
            assert_eq!(err.params.get("sql_state").map(String::as_str), *sql_state);
        }
    }

    #[test]
    fn maps_std_io_errors() {
        let not_found = AppError::from(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing file",
        ));
        assert_eq!(not_found.code, ErrorCode::IoNotFound);
        assert_eq!(not_found.source_kind, SourceKind::Io);

        let perm = AppError::from(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ));
        assert_eq!(perm.code, ErrorCode::IoPermissionDenied);

        let timeout = AppError::from(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "timed out",
        ));
        assert_eq!(timeout.code, ErrorCode::ConnTimeout);
        assert_eq!(timeout.source_kind, SourceKind::Connection);
    }

    #[test]
    fn redacts_injected_passwords_and_connection_strings() {
        let injected = "MyUltraSecret!99";
        let raw = format!(
            "connect failed for mysql://admin:{injected}@db.local:3306/app?password={injected}"
        );
        let err = AppError::new(ErrorCode::AuthAccessDenied, SourceKind::Auth)
            .with_redacted_detail(&raw, &[injected]);

        let detail = err.detail.as_deref().unwrap_or("");
        assert!(!detail.contains(injected));
        assert!(!format!("{err}").contains(injected));
        assert!(detail.contains("mysql://admin:***@db.local:3306/app?password=***"));
    }

    #[test]
    fn redacts_kv_passwords_even_without_known_list() {
        let err = AppError::new(ErrorCode::AuthAccessDenied, SourceKind::Auth)
            .with_detail("failed with PASSWORD='s3cr3t!' and pwd=abc123;host=local");

        let detail = err.detail.as_deref().unwrap_or("");
        assert!(!detail.contains("s3cr3t!"));
        assert!(!detail.contains("abc123"));
        assert!(detail.contains("PASSWORD=***"));
        assert!(detail.contains("pwd=***"));
    }
}
