//! MySQL TCP & TLS connection setup, error mapping, and server metadata (`P3-T04`, `P3-T06`).

use crate::config::{ConnectionConfig, ConnectionSecrets, TlsMode};
use mysql_async::prelude::*;
use mysql_async::{ClientIdentity, Conn, Opts, OptsBuilder, SslOpts};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use ts_rs::TS;

/// Default MySQL TCP connect timeout (10 s).
pub const MYSQL_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Metadata captured immediately after establishing a MySQL session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServerInfo {
    pub version: String,
    pub version_comment: String,
    pub is_mariadb: bool,
    pub connection_id: u32,
    pub sql_mode: String,
    pub lower_case_table_names: i64,
    pub autocommit: bool,
    pub tls_cipher: Option<String>,
    pub tls_version: Option<String>,
    pub current_user: String,
}

/// Maps a [`mysql_async::Error`] into a structured [`AppError`].
#[must_use]
pub fn map_mysql_async_error(err: &mysql_async::Error) -> AppError {
    match err {
        mysql_async::Error::Server(server_err) => AppError::from_mysql_error(
            server_err.code,
            Some(&server_err.state),
            &server_err.message,
        ),
        mysql_async::Error::Io(io_err) => {
            let msg = io_err.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("certificate")
                || lower.contains("tls")
                || lower.contains("rustls")
                || lower.contains("handshake")
                || lower.contains("webpki")
            {
                return AppError::new(ErrorCode::TlsHandshakeFailed, SourceKind::Tls)
                    .with_detail(msg);
            }
            if let mysql_async::IoError::Io(raw_io) = io_err {
                match raw_io.kind() {
                    std::io::ErrorKind::ConnectionRefused => {
                        return AppError::new(ErrorCode::ConnRefused, SourceKind::Connection)
                            .with_detail(msg);
                    }
                    std::io::ErrorKind::TimedOut => {
                        return AppError::new(ErrorCode::ConnTimeout, SourceKind::Connection)
                            .with_detail(msg);
                    }
                    std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted
                    | std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::UnexpectedEof => {
                        return AppError::new(ErrorCode::ConnLost, SourceKind::Connection)
                            .with_detail(msg);
                    }
                    _ => {}
                }
            }
            if lower.contains("refused") {
                AppError::new(ErrorCode::ConnRefused, SourceKind::Connection).with_detail(msg)
            } else if lower.contains("timed out") || lower.contains("timeout") {
                AppError::new(ErrorCode::ConnTimeout, SourceKind::Connection).with_detail(msg)
            } else if lower.contains("failed to lookup")
                || lower.contains("no such host")
                || lower.contains("dns")
                || lower.contains("unreachable")
            {
                AppError::new(ErrorCode::ConnHostUnreachable, SourceKind::Connection)
                    .with_detail(msg)
            } else {
                AppError::new(ErrorCode::ConnLost, SourceKind::Connection).with_detail(msg)
            }
        }
        mysql_async::Error::Driver(drv) => {
            let msg = drv.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("auth") && lower.contains("plugin") {
                AppError::new(ErrorCode::AuthPluginUnsupported, SourceKind::Auth).with_detail(msg)
            } else if lower.contains("tls") || lower.contains("ssl") || lower.contains("cert") {
                AppError::new(ErrorCode::TlsHandshakeFailed, SourceKind::Tls).with_detail(msg)
            } else if lower.contains("timeout") {
                AppError::new(ErrorCode::ConnTimeout, SourceKind::Connection).with_detail(msg)
            } else {
                AppError::new(ErrorCode::ConnLost, SourceKind::Connection).with_detail(msg)
            }
        }
        other => {
            let msg = other.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("tls") || lower.contains("ssl") || lower.contains("cert") {
                AppError::new(ErrorCode::TlsHandshakeFailed, SourceKind::Tls).with_detail(msg)
            } else {
                AppError::new(ErrorCode::SqlExecutionFailed, SourceKind::Sql).with_detail(msg)
            }
        }
    }
}

fn build_ssl_opts(config: &ConnectionConfig, mode: TlsMode) -> Option<SslOpts> {
    if mode == TlsMode::Disabled {
        return None;
    }

    let mut ssl = SslOpts::default();
    match mode {
        TlsMode::Disabled => return None,
        TlsMode::Preferred | TlsMode::Required => {
            ssl = ssl.with_danger_accept_invalid_certs(true);
        }
        TlsMode::VerifyCa => {
            ssl = ssl.with_danger_skip_domain_validation(true);
        }
        TlsMode::VerifyIdentity => {}
    }

    if let Some(ca) = config
        .tls
        .ca_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        ssl = ssl.with_root_certs(vec![PathBuf::from(ca.trim()).into()]);
    }

    if let (Some(cert), Some(key)) = (
        config
            .tls
            .cert_path
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
        config
            .tls
            .key_path
            .as_deref()
            .filter(|s| !s.trim().is_empty()),
    ) {
        let identity = ClientIdentity::new(
            PathBuf::from(cert.trim()).into(),
            PathBuf::from(key.trim()).into(),
        );
        ssl = ssl.with_client_identity(Some(identity));
    }

    Some(ssl)
}

/// Builds `mysql_async::Opts` for a connection, optionally overriding `(host, port)`
/// when routing through a local SSH tunnel forwarder.
#[must_use]
pub fn build_mysql_opts(
    config: &ConnectionConfig,
    secrets: &ConnectionSecrets,
    override_endpoint: Option<(&str, u16)>,
    tls_mode: TlsMode,
    include_default_schema: bool,
) -> Opts {
    let (host, port) = override_endpoint.unwrap_or((&config.mysql.host, config.mysql.port));
    let mut builder = OptsBuilder::default()
        .ip_or_hostname(host)
        .tcp_port(port)
        .user(Some(config.mysql.username.clone()))
        .pass(
            secrets
                .mysql_password
                .as_ref()
                .map(|s| s.expose_secret().to_string()),
        )
        .tcp_keepalive(Some(60_000u32))
        .ssl_opts(build_ssl_opts(config, tls_mode));

    if include_default_schema {
        if let Some(schema) = config
            .mysql
            .default_schema
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            builder = builder.db_name(Some(schema.trim()));
        }
    }

    Opts::from(builder)
}

/// Opens a MySQL connection with 10s timeout, handles `Preferred` TLS fallback,
/// executes `SET NAMES utf8mb4`, and collects [`ServerInfo`].
///
/// # Errors
/// Returns [`AppError`] on connection, TLS, authentication, or initialization failure.
pub async fn connect_mysql(
    config: &ConnectionConfig,
    secrets: &ConnectionSecrets,
    override_endpoint: Option<(&str, u16)>,
    include_default_schema: bool,
) -> Result<(Conn, ServerInfo), AppError> {
    let mut conn = match try_connect_once(
        config,
        secrets,
        override_endpoint,
        config.tls.mode,
        include_default_schema,
    )
    .await
    {
        Ok(c) => c,
        Err(err)
            if config.tls.mode == TlsMode::Preferred
                && matches!(
                    err.code,
                    ErrorCode::TlsHandshakeFailed | ErrorCode::TlsCertInvalid
                ) =>
        {
            try_connect_once(
                config,
                secrets,
                override_endpoint,
                TlsMode::Disabled,
                include_default_schema,
            )
            .await?
        }
        Err(err) => return Err(err),
    };

    let info = init_session_and_fetch_info(&mut conn).await?;
    Ok((conn, info))
}

async fn try_connect_once(
    config: &ConnectionConfig,
    secrets: &ConnectionSecrets,
    override_endpoint: Option<(&str, u16)>,
    tls_mode: TlsMode,
    include_default_schema: bool,
) -> Result<Conn, AppError> {
    let opts = build_mysql_opts(
        config,
        secrets,
        override_endpoint,
        tls_mode,
        include_default_schema,
    );
    match tokio::time::timeout(MYSQL_CONNECT_TIMEOUT, Conn::new(opts)).await {
        Ok(Ok(conn)) => Ok(conn),
        Ok(Err(err)) => Err(map_mysql_async_error(&err)),
        Err(_) => Err(
            AppError::new(ErrorCode::ConnTimeout, SourceKind::Connection).with_detail(format!(
                "MySQL connect timed out after {}s",
                MYSQL_CONNECT_TIMEOUT.as_secs()
            )),
        ),
    }
}

/// Initializes `SET NAMES utf8mb4` (keeping server `time_zone`) and reads [`ServerInfo`].
///
/// # Errors
/// Returns [`AppError`] on query failure.
pub async fn init_session_and_fetch_info(conn: &mut Conn) -> Result<ServerInfo, AppError> {
    conn.query_drop("SET NAMES utf8mb4")
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let row: Option<(String, String, u32, String, i64, i64, String)> = conn
        .query_first(
            "SELECT VERSION(), @@version_comment, CONNECTION_ID(), @@sql_mode, \
             @@lower_case_table_names, @@autocommit, CURRENT_USER()",
        )
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let (
        version,
        version_comment,
        connection_id,
        sql_mode,
        lower_case_table_names,
        autocommit_raw,
        current_user,
    ) = row.unwrap_or_else(|| {
        (
            String::new(),
            String::new(),
            conn.id(),
            String::new(),
            0,
            1,
            String::new(),
        )
    });

    let is_mariadb = version.to_ascii_lowercase().contains("mariadb")
        || version_comment.to_ascii_lowercase().contains("mariadb");

    let tls_cipher = fetch_session_status(conn, "Ssl_cipher").await;
    let tls_version = fetch_session_status(conn, "Ssl_version").await;

    Ok(ServerInfo {
        version,
        version_comment,
        is_mariadb,
        connection_id,
        sql_mode,
        lower_case_table_names,
        autocommit: autocommit_raw != 0,
        tls_cipher,
        tls_version,
        current_user,
    })
}

async fn fetch_session_status(conn: &mut Conn, var: &str) -> Option<String> {
    let sql = format!("SHOW SESSION STATUS LIKE '{var}'");
    let res: Result<Option<(String, String)>, _> = conn.query_first(sql).await;
    res.ok()
        .flatten()
        .map(|(_, val)| val)
        .filter(|v| !v.is_empty())
}
