//! Connection configuration models, non-serializable secrets container,
//! and strict validation rules (`P3-T01`).

use qf_core::error::{AppError, ErrorCode};
use qf_core::SecretString;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;
use std::path::Path;
use ts_rs::TS;

/// Connection transport method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConnectionMethod {
    #[default]
    Tcp,
    TcpOverSsh,
}

/// MySQL target endpoint & credentials metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MysqlConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub default_schema: Option<String>,
}

impl Default for MysqlConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 3306,
            username: "root".to_string(),
            default_schema: None,
        }
    }
}

/// SSH authentication method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum SshAuth {
    Password,
    KeyFile { path: String },
    KeyFileWithPassphrase { path: String },
}

/// SSH tunnel endpoint configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SshConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: SshAuth,
}

impl Default for SshConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            username: String::new(),
            auth: SshAuth::Password,
        }
    }
}

/// MySQL TLS verification mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TlsMode {
    Disabled,
    #[default]
    Preferred,
    Required,
    VerifyCa,
    VerifyIdentity,
}

/// TLS certificate paths.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TlsConfig {
    pub mode: TlsMode,
    pub ca_path: Option<String>,
    pub cert_path: Option<String>,
    pub key_path: Option<String>,
}

/// Password persistence policy for a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PasswordMode {
    #[default]
    Store,
    AskEveryTime,
}

/// Complete connection profile (never contains plaintext secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConnectionConfig {
    pub id: String,
    pub name: String,
    pub folder_id: Option<String>,
    pub method: ConnectionMethod,
    pub mysql: MysqlConfig,
    pub ssh: Option<SshConfig>,
    pub tls: TlsConfig,
    pub row_limit: u32,
    pub color_tag: Option<String>,
    pub password_mode: PasswordMode,
    pub sort_order: i64,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            folder_id: None,
            method: ConnectionMethod::Tcp,
            mysql: MysqlConfig::default(),
            ssh: None,
            tls: TlsConfig::default(),
            row_limit: 1000,
            color_tag: None,
            password_mode: PasswordMode::Store,
            sort_order: 0,
        }
    }
}

/// Ephemeral runtime secrets passed alongside [`ConnectionConfig`].
/// Never implements `Serialize` and redacts all fields in `Debug`.
#[derive(Clone, Default)]
pub struct ConnectionSecrets {
    pub mysql_password: Option<SecretString>,
    pub ssh_password: Option<SecretString>,
    pub ssh_key_passphrase: Option<SecretString>,
}

impl fmt::Debug for ConnectionSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectionSecrets")
            .field(
                "mysql_password",
                &self.mysql_password.as_ref().map(|_| "***"),
            )
            .field("ssh_password", &self.ssh_password.as_ref().map(|_| "***"))
            .field(
                "ssh_key_passphrase",
                &self.ssh_key_passphrase.as_ref().map(|_| "***"),
            )
            .finish()
    }
}

/// Validates that `host` is a valid IPv4, IPv6, or RFC-style hostname without whitespace.
#[must_use]
pub fn is_valid_host(raw: &str) -> bool {
    let host = raw.trim();
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    if host.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }
    // Hostname labels: alphanumeric + '-', non-empty labels separated by '.'
    if host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

fn validate_readable_file(field: &str, path: &str) -> Result<(), AppError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation(
            ErrorCode::ValidationRequired,
            field,
            format!("{field} cannot be empty"),
        ));
    }
    let p = Path::new(trimmed);
    if !p.is_file() {
        return Err(AppError::validation(
            ErrorCode::IoNotFound,
            field,
            format!("File not found: {trimmed}"),
        ));
    }
    std::fs::File::open(p).map_err(|_| {
        AppError::validation(
            ErrorCode::IoPermissionDenied,
            field,
            format!("File cannot be read: {trimmed}"),
        )
    })?;
    Ok(())
}

impl ConnectionConfig {
    /// Validates all fields of this connection configuration, checking uniqueness against
    /// `sibling_names` in the same folder (case-insensitive).
    ///
    /// # Errors
    /// Returns [`AppError`] (`Validation.*` or `Io.*`) on invalid input.
    pub fn validate(&self, sibling_names: &[String]) -> Result<(), AppError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(AppError::validation(
                ErrorCode::ValidationRequired,
                "name",
                "Connection name cannot be empty",
            ));
        }
        if sibling_names
            .iter()
            .any(|s| s.trim().eq_ignore_ascii_case(name))
        {
            return Err(AppError::validation(
                ErrorCode::StoreConflict,
                "name",
                format!("Connection name '{name}' already exists in this folder"),
            ));
        }

        if !is_valid_host(&self.mysql.host) {
            return Err(AppError::validation(
                ErrorCode::ValidationInvalidFormat,
                "mysql.host",
                "MySQL host must be a valid hostname, IPv4, or IPv6 address",
            ));
        }
        if self.mysql.port == 0 {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "mysql.port",
                "MySQL port must be between 1 and 65535",
            ));
        }
        if self.mysql.username.trim().is_empty() {
            return Err(AppError::validation(
                ErrorCode::ValidationRequired,
                "mysql.username",
                "MySQL username cannot be empty",
            ));
        }
        if !(1..=1_000_000).contains(&self.row_limit) {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "row_limit",
                "row_limit must be between 1 and 1,000,000",
            ));
        }

        if self.method == ConnectionMethod::TcpOverSsh {
            let ssh = self.ssh.as_ref().ok_or_else(|| {
                AppError::validation(
                    ErrorCode::ValidationRequired,
                    "ssh",
                    "SSH configuration is required when method is TcpOverSsh",
                )
            })?;
            if !is_valid_host(&ssh.host) {
                return Err(AppError::validation(
                    ErrorCode::ValidationInvalidFormat,
                    "ssh.host",
                    "SSH host must be a valid hostname, IPv4, or IPv6 address",
                ));
            }
            if ssh.port == 0 {
                return Err(AppError::validation(
                    ErrorCode::ValidationOutOfRange,
                    "ssh.port",
                    "SSH port must be between 1 and 65535",
                ));
            }
            if ssh.username.trim().is_empty() {
                return Err(AppError::validation(
                    ErrorCode::ValidationRequired,
                    "ssh.username",
                    "SSH username cannot be empty",
                ));
            }
            match &ssh.auth {
                SshAuth::Password => {}
                SshAuth::KeyFile { path } | SshAuth::KeyFileWithPassphrase { path } => {
                    validate_readable_file("ssh.auth.path", path)?;
                }
            }
        }

        if let Some(ca) = self.tls.ca_path.as_deref().filter(|s| !s.trim().is_empty()) {
            validate_readable_file("tls.ca_path", ca)?;
        }
        if let Some(cert) = self
            .tls
            .cert_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            validate_readable_file("tls.cert_path", cert)?;
        }
        if let Some(key) = self
            .tls
            .key_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            validate_readable_file("tls.key_path", key)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn sample_tcp() -> ConnectionConfig {
        ConnectionConfig {
            id: "conn-1".to_string(),
            name: "Local MySQL".to_string(),
            mysql: MysqlConfig {
                host: "127.0.0.1".to_string(),
                port: 3306,
                username: "root".to_string(),
                default_schema: Some("qf_test".to_string()),
            },
            ..Default::default()
        }
    }

    #[test]
    fn validates_valid_tcp_and_ipv6_hosts() {
        let mut cfg = sample_tcp();
        assert!(cfg.validate(&[]).is_ok());

        cfg.mysql.host = "::1".to_string();
        assert!(cfg.validate(&[]).is_ok());

        cfg.mysql.host = "db-prod-01.internal".to_string();
        assert!(cfg.validate(&[]).is_ok());
    }

    #[test]
    fn rejects_empty_or_duplicate_name_in_folder() {
        let mut cfg = sample_tcp();
        assert_eq!(
            cfg.validate(&["local mysql".to_string()])
                .expect_err("dup")
                .code,
            ErrorCode::StoreConflict
        );

        cfg.name = "   ".to_string();
        assert_eq!(
            cfg.validate(&[]).expect_err("empty").code,
            ErrorCode::ValidationRequired
        );
    }

    #[test]
    fn rejects_invalid_ports_hosts_and_row_limits() {
        let mut cfg = sample_tcp();
        cfg.mysql.port = 0;
        assert_eq!(
            cfg.validate(&[]).expect_err("port 0").code,
            ErrorCode::ValidationOutOfRange
        );

        cfg = sample_tcp();
        cfg.mysql.host = "bad host!".to_string();
        assert_eq!(
            cfg.validate(&[]).expect_err("bad host").code,
            ErrorCode::ValidationInvalidFormat
        );

        cfg = sample_tcp();
        cfg.row_limit = 0;
        assert_eq!(
            cfg.validate(&[]).expect_err("limit 0").code,
            ErrorCode::ValidationOutOfRange
        );

        cfg.row_limit = 1_000_001;
        assert_eq!(
            cfg.validate(&[]).expect_err("limit high").code,
            ErrorCode::ValidationOutOfRange
        );
    }

    #[test]
    fn validates_ssh_key_file_existence() {
        let mut cfg = sample_tcp();
        cfg.method = ConnectionMethod::TcpOverSsh;
        cfg.ssh = Some(SshConfig {
            host: "bastion.example.com".to_string(),
            port: 22,
            username: "ubuntu".to_string(),
            auth: SshAuth::KeyFile {
                path: "/nonexistent/id_ed25519".to_string(),
            },
        });
        assert_eq!(
            cfg.validate(&[]).expect_err("missing key").code,
            ErrorCode::IoNotFound
        );

        let mut tmp = NamedTempFile::new().expect("temp key");
        writeln!(tmp, "-----BEGIN OPENSSH PRIVATE KEY-----").expect("write");
        cfg.ssh = Some(SshConfig {
            host: "bastion.example.com".to_string(),
            port: 22,
            username: "ubuntu".to_string(),
            auth: SshAuth::KeyFile {
                path: tmp.path().to_string_lossy().to_string(),
            },
        });
        assert!(cfg.validate(&[]).is_ok());
    }

    #[test]
    fn secrets_debug_never_leaks_plaintext() {
        let secrets = ConnectionSecrets {
            mysql_password: Some(SecretString::new("super_secret_mysql")),
            ssh_password: Some(SecretString::new("super_secret_ssh")),
            ssh_key_passphrase: None,
        };
        let dbg = format!("{secrets:?}");
        assert!(!dbg.contains("super_secret"));
        assert!(dbg.contains("***"));
    }
}
