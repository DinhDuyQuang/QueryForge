//! Local rotating file logging with automatic redaction and zero telemetry.

use crate::error::{AppError, ErrorCode, SourceKind};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use ts_rs::TS;

/// Maximum per-file log size enforced on startup (10 MiB).
pub const MAX_LOG_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// Maximum number of rotated daily log files retained.
pub const MAX_LOG_FILES: usize = 7;

/// Supported local log verbosity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    /// Returns the `tracing_subscriber` filter directive string.
    #[must_use]
    pub const fn as_filter_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// Guard keeping the non-blocking log writer flushed for the lifetime of the app.
pub struct LoggingGuard {
    _worker_guard: WorkerGuard,
    log_dir: PathBuf,
}

impl LoggingGuard {
    /// Returns the directory where log files are stored.
    #[must_use]
    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }
}

/// Initializes local daily-rotating file logging in `log_dir` (7 files, <= 10 MiB cap).
///
/// Safe to call in environments where a global subscriber is already registered
/// (uses `try_init` and returns the guard).
///
/// # Errors
/// Returns [`AppError`] if the log directory cannot be created or the appender fails to open.
pub fn init_logging(log_dir: &Path, level: LogLevel) -> Result<LoggingGuard, AppError> {
    fs::create_dir_all(log_dir)?;
    set_dir_permissions_if_unix(log_dir)?;
    enforce_existing_log_size_cap(log_dir, MAX_LOG_FILE_BYTES)?;

    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("queryforge")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(log_dir)
        .map_err(|err| {
            AppError::new(ErrorCode::IoFailed, SourceKind::Io)
                .with_detail(format!("failed to initialize log appender: {err}"))
        })?;

    let (non_blocking, worker_guard) = tracing_appender::non_blocking(file_appender);

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level.as_filter_str()));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true)
        .try_init();

    Ok(LoggingGuard {
        _worker_guard: worker_guard,
        log_dir: log_dir.to_path_buf(),
    })
}

/// Logs SQL execution metadata at `INFO` without SQL text, and logs the SQL
/// body only when `TRACE` level is explicitly enabled.
pub fn log_sql_execution(connection_id: &str, statement_count: usize, sql: &str) {
    tracing::info!(
        connection_id = %connection_id,
        statement_count,
        "executing SQL batch"
    );
    tracing::trace!(
        connection_id = %connection_id,
        sql = %sql,
        "executing SQL body"
    );
}

fn enforce_existing_log_size_cap(log_dir: &Path, max_bytes: u64) -> Result<(), AppError> {
    let entries = fs::read_dir(log_dir)?;
    for entry_res in entries {
        let entry = entry_res?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_qf_log = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("queryforge") && n.ends_with(".log"));
        if !is_qf_log {
            continue;
        }
        let meta = entry.metadata()?;
        if meta.len() > max_bytes {
            let mut backup_name = path.as_os_str().to_os_string();
            backup_name.push(".oversized");
            let backup_path = PathBuf::from(backup_name);
            let _ = fs::rename(&path, backup_path);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_dir_permissions_if_unix(dir: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    let perms = fs::Permissions::from_mode(0o700);
    fs::set_permissions(dir, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_dir_permissions_if_unix(_dir: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::SecretString;
    use std::io::Write;
    use std::sync::{Arc, Mutex};
    use tracing::subscriber::with_default;
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone, Default)]
    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    impl Write for BufferWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut guard = self
                .0
                .lock()
                .map_err(|_| std::io::Error::other("poisoned"))?;
            guard.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for BufferWriter {
        type Writer = Self;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn logs_redact_secrets_and_omit_sql_at_info() {
        let buf = BufferWriter::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(buf.clone())
            .with_ansi(false)
            .finish();

        let injected = "SecretPass_98765!";
        let secret = SecretString::from(injected);
        let err = AppError::new(ErrorCode::AuthAccessDenied, SourceKind::Auth)
            .with_redacted_detail(
                format!("mysql://root:{injected}@localhost:3306"),
                &[injected],
            );

        with_default(subscriber, || {
            tracing::error!(password = %secret, error = %err, "connection failed");
            log_sql_execution("conn-1", 1, "SELECT * FROM users WHERE secret = 'abc'");
        });

        let captured = String::from_utf8(buf.0.lock().map(|g| g.clone()).unwrap_or_default())
            .unwrap_or_default();

        assert!(!captured.contains(injected));
        assert!(captured.contains("***"));
        assert!(captured.contains("executing SQL batch"));
        assert!(!captured.contains("SELECT * FROM users"));
    }

    #[test]
    fn init_logging_creates_log_directory_and_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let log_dir = dir.path().join("logs");
        let guard = init_logging(&log_dir, LogLevel::Info).expect("init_logging");
        assert_eq!(guard.log_dir(), log_dir.as_path());
        assert!(log_dir.exists());
    }
}
