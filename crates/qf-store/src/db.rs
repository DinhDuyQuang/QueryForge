//! SQLite store lifecycle, pragma configuration, pre-migration backup, and async wrapper.

use crate::migrations::{migrations, LATEST_SCHEMA_VERSION};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use rusqlite::{Connection, ErrorCode as SqliteErrorCode};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Maps a [`rusqlite::Error`] to a unified [`AppError`].
#[must_use]
pub fn map_rusqlite_error(err: rusqlite::Error) -> AppError {
    match &err {
        rusqlite::Error::QueryReturnedNoRows => {
            AppError::new(ErrorCode::StoreNotFound, SourceKind::Store).with_detail(err.to_string())
        }
        rusqlite::Error::SqliteFailure(sqlite_err, _) => match sqlite_err.code {
            SqliteErrorCode::DatabaseCorrupt | SqliteErrorCode::NotADatabase => {
                AppError::new(ErrorCode::StoreCorrupted, SourceKind::Store)
                    .with_detail(err.to_string())
            }
            SqliteErrorCode::ConstraintViolation => {
                AppError::new(ErrorCode::StoreConflict, SourceKind::Store)
                    .with_detail(err.to_string())
            }
            _ => AppError::new(ErrorCode::StoreFailed, SourceKind::Store)
                .with_detail(err.to_string()),
        },
        _ => AppError::new(ErrorCode::StoreFailed, SourceKind::Store).with_detail(err.to_string()),
    }
}

/// Thread-safe handle to the application's SQLite database.
#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    db_path: Option<PathBuf>,
}

impl Store {
    /// Opens (or creates) the SQLite store at `path`, verifies integrity, backs up
    /// older schema versions before migrating, and applies `WAL` + `foreign_keys`.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Store.Corrupted`, `Store.MigrationFailed`, or `Io.*`).
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
            set_dir_permissions_if_unix(parent)?;
        }

        let existed_non_empty =
            path.exists() && fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);

        let mut conn = Connection::open(&path).map_err(map_rusqlite_error)?;
        conn.pragma_update(None, "busy_timeout", 3000_i64)
            .map_err(map_rusqlite_error)?;

        if existed_non_empty {
            verify_integrity(&conn, &path)?;
            let current_ver: usize = conn
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(map_rusqlite_error)?;
            if current_ver > 0 && current_ver < LATEST_SCHEMA_VERSION {
                create_backup(&path, current_ver)?;
            }
        }

        configure_connection(&conn)?;
        run_migrations(&mut conn)?;
        set_file_permissions_if_unix(&path)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: Some(path),
        })
    }

    /// Opens an in-memory SQLite store with all migrations applied (for tests).
    ///
    /// # Errors
    /// Returns [`AppError`] if initialization or migration fails.
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory().map_err(map_rusqlite_error)?;
        conn.pragma_update(None, "busy_timeout", 3000_i64)
            .map_err(map_rusqlite_error)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(map_rusqlite_error)?;
        run_migrations(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
        })
    }

    /// Returns the on-disk database path if backed by a file.
    #[must_use]
    pub fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    /// Executes a synchronous closure against the underlying `Connection`
    /// on Tokio's blocking thread pool.
    ///
    /// # Errors
    /// Returns [`AppError`] if the lock is poisoned, the task panics, or `f` fails.
    pub async fn with_conn<F, T>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError> + Send + 'static,
        T: Send + 'static,
    {
        let conn_arc = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let guard = conn_arc
                .lock()
                .map_err(|_| AppError::internal("sqlite connection mutex poisoned"))?;
            f(&guard)
        })
        .await
        .map_err(|join_err| {
            AppError::internal(format!("sqlite blocking task failed: {join_err}"))
        })?
    }

    /// Executes a synchronous closure with a `&Connection` on the current thread.
    ///
    /// # Errors
    /// Returns [`AppError`] if the lock is poisoned or `f` fails.
    pub fn with_conn_sync<F, T>(&self, f: F) -> Result<T, AppError>
    where
        F: FnOnce(&Connection) -> Result<T, AppError>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("sqlite connection mutex poisoned"))?;
        f(&guard)
    }
}

fn configure_connection(conn: &Connection) -> Result<(), AppError> {
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(map_rusqlite_error)?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(map_rusqlite_error)?;
    Ok(())
}

fn run_migrations(conn: &mut Connection) -> Result<(), AppError> {
    migrations().to_latest(conn).map_err(|err| {
        AppError::new(ErrorCode::StoreMigrationFailed, SourceKind::Store)
            .with_detail(err.to_string())
    })
}

fn verify_integrity(conn: &Connection, path: &Path) -> Result<(), AppError> {
    let check: Result<String, rusqlite::Error> =
        conn.pragma_query_value(None, "quick_check", |row| row.get(0));
    match check {
        Ok(res) if res.eq_ignore_ascii_case("ok") => Ok(()),
        Ok(res) => Err(corrupted_error(path, format!("quick_check failed: {res}"))),
        Err(err) => Err(corrupted_error(path, err.to_string())),
    }
}

fn corrupted_error(path: &Path, detail: String) -> AppError {
    let mut err = AppError::new(ErrorCode::StoreCorrupted, SourceKind::Store).with_detail(detail);
    if let Some(backup) = find_latest_backup(path) {
        err = err.with_param("backup_path", backup.display().to_string());
    }
    err
}

fn create_backup(path: &Path, version: usize) -> Result<PathBuf, AppError> {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".bak-{version}"));
    let backup_path = PathBuf::from(name);
    fs::copy(path, &backup_path)?;
    set_file_permissions_if_unix(&backup_path)?;
    Ok(backup_path)
}

fn find_latest_backup(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let base_name = path.file_name()?.to_str()?;
    let prefix = format!("{base_name}.bak-");
    let mut candidates: Vec<PathBuf> = fs::read_dir(parent)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix))
        })
        .collect();
    candidates.sort();
    candidates.pop()
}

#[cfg(unix)]
fn set_dir_permissions_if_unix(dir: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_dir_permissions_if_unix(_dir: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(unix)]
fn set_file_permissions_if_unix(file: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    if file.exists() {
        fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_file_permissions_if_unix(_file: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_find_backup_and_attach_to_corrupted_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("queryforge.db");
        fs::write(&db_path, b"dummy").expect("write");

        let bak = create_backup(&db_path, 1).expect("backup");
        assert!(bak.exists());
        assert_eq!(find_latest_backup(&db_path), Some(bak.clone()));

        let err = corrupted_error(&db_path, "bad page".to_string());
        assert_eq!(err.code, ErrorCode::StoreCorrupted);
        assert_eq!(
            err.params.get("backup_path").map(String::as_str),
            Some(bak.display().to_string().as_str())
        );
    }
}
