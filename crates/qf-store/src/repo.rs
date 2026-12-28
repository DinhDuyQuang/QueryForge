//! Synchronous SQLite repository functions and async `Store` wrappers.

use crate::db::{map_rusqlite_error, Store};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_core::settings::{Settings, SettingsPatch};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const SETTINGS_KEY: &str = "app_settings";
/// Maximum allowed nesting depth for connection folders (P3-T02).
pub const MAX_FOLDER_DEPTH: usize = 5;

/// Stored ER diagram layout record (`P11-T05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagramLayoutRecord {
    pub id: String,
    pub connection_id: String,
    pub name: String,
    pub layout_json: String,
    pub updated_at: String,
}

/// Stored connection folder record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FolderRecord {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub sort_order: i64,
}

/// Stored connection metadata record (never contains plaintext secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConnectionRecord {
    pub id: String,
    pub folder_id: Option<String>,
    pub name: String,
    pub method: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_host: Option<String>,
    pub ssh_port: Option<u16>,
    pub ssh_user: Option<String>,
    pub ssh_auth: Option<String>,
    pub ssh_key_path: Option<String>,
    pub tls_mode: String,
    pub tls_ca_path: Option<String>,
    pub tls_cert_path: Option<String>,
    pub tls_key_path: Option<String>,
    pub default_schema: Option<String>,
    pub row_limit: u32,
    pub secret_ref: Option<String>,
    pub secret_mode: String,
    pub color: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// Stored SSH known host fingerprint record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct KnownHostRecord {
    pub host: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint: String,
    pub added_at: String,
}

/// Persisted SQL editor tab state (`P5-T12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EditorTabRecord {
    pub id: String,
    pub connection_id: Option<String>,
    pub title: String,
    pub file_path: Option<String>,
    pub sql_text: String,
    pub cursor_offset: i64,
    pub cursor_json: Option<String>,
    pub scroll_top: i64,
    pub current_schema: Option<String>,
    pub is_dirty: bool,
    pub sort_order: i64,
    pub updated_at: String,
}

/// Persisted workspace session state (`P5-T12`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkspaceState {
    pub open_connection_ids: Vec<String>,
    pub active_tab_id: Option<String>,
}

/// Persisted SQL execution history record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryHistoryRecord {
    pub id: String,
    pub connection_id: Option<String>,
    pub connection_name: String,
    pub schema_name: Option<String>,
    pub sql_text: String,
    pub row_count: i64,
    pub duration_ms: i64,
    pub status: String,
    pub error_message: Option<String>,
    pub executed_at: String,
}

/// Filter parameters for querying execution history.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryHistoryFilter {
    pub connection_name: Option<String>,
    pub schema_name: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
}

/// Distinct connection names and schema names stored in query history.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueryHistoryFacets {
    pub connections: Vec<String>,
    pub schemas: Vec<String>,
}

/// Inserts or updates a folder.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn upsert_folder(conn: &Connection, folder: &FolderRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO folders (id, parent_id, name, sort_order)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET
           parent_id = excluded.parent_id,
           name = excluded.name,
           sort_order = excluded.sort_order",
        params![folder.id, folder.parent_id, folder.name, folder.sort_order],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Lists all folders ordered by `sort_order`, then `name`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn list_folders(conn: &Connection) -> Result<Vec<FolderRecord>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, parent_id, name, sort_order FROM folders ORDER BY sort_order ASC, name ASC",
        )
        .map_err(map_rusqlite_error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(FolderRecord {
                id: row.get(0)?,
                parent_id: row.get(1)?,
                name: row.get(2)?,
                sort_order: row.get(3)?,
            })
        })
        .map_err(map_rusqlite_error)?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)
}

/// Deletes a folder by `id`.
///
/// # Errors
/// Returns `Store.NotFound` if no matching folder exists.
pub fn delete_folder(conn: &Connection, id: &str) -> Result<(), AppError> {
    let affected = conn
        .execute("DELETE FROM folders WHERE id = ?1", params![id])
        .map_err(map_rusqlite_error)?;
    if affected == 0 {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "folder")
            .with_param("id", id));
    }
    Ok(())
}

/// Inserts or updates a connection record.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn upsert_connection(conn: &Connection, item: &ConnectionRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO connections (
            id, folder_id, name, method, host, port, username,
            ssh_host, ssh_port, ssh_user, ssh_auth, ssh_key_path,
            tls_mode, tls_ca_path, tls_cert_path, tls_key_path,
            default_schema, row_limit, secret_ref, secret_mode,
            color, sort_order, created_at, updated_at
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7,
            ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20,
            ?21, ?22, ?23, ?24
        )
        ON CONFLICT(id) DO UPDATE SET
            folder_id = excluded.folder_id,
            name = excluded.name,
            method = excluded.method,
            host = excluded.host,
            port = excluded.port,
            username = excluded.username,
            ssh_host = excluded.ssh_host,
            ssh_port = excluded.ssh_port,
            ssh_user = excluded.ssh_user,
            ssh_auth = excluded.ssh_auth,
            ssh_key_path = excluded.ssh_key_path,
            tls_mode = excluded.tls_mode,
            tls_ca_path = excluded.tls_ca_path,
            tls_cert_path = excluded.tls_cert_path,
            tls_key_path = excluded.tls_key_path,
            default_schema = excluded.default_schema,
            row_limit = excluded.row_limit,
            secret_ref = excluded.secret_ref,
            secret_mode = excluded.secret_mode,
            color = excluded.color,
            sort_order = excluded.sort_order,
            updated_at = excluded.updated_at",
        params![
            item.id,
            item.folder_id,
            item.name,
            item.method,
            item.host,
            i64::from(item.port),
            item.username,
            item.ssh_host,
            item.ssh_port.map(i64::from),
            item.ssh_user,
            item.ssh_auth,
            item.ssh_key_path,
            item.tls_mode,
            item.tls_ca_path,
            item.tls_cert_path,
            item.tls_key_path,
            item.default_schema,
            i64::from(item.row_limit),
            item.secret_ref,
            item.secret_mode,
            item.color,
            item.sort_order,
            item.created_at,
            item.updated_at,
        ],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Fetches a single connection record by `id`.
///
/// # Errors
/// Returns `Store.NotFound` if the connection does not exist.
pub fn get_connection(conn: &Connection, id: &str) -> Result<ConnectionRecord, AppError> {
    conn.query_row(
        "SELECT id, folder_id, name, method, host, port, username,
                ssh_host, ssh_port, ssh_user, ssh_auth, ssh_key_path,
                tls_mode, tls_ca_path, tls_cert_path, tls_key_path,
                default_schema, row_limit, secret_ref, secret_mode,
                color, sort_order, created_at, updated_at
         FROM connections WHERE id = ?1",
        params![id],
        row_to_connection,
    )
    .map_err(map_rusqlite_error)
}

/// Lists all connections ordered by `sort_order`, then `name`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn list_connections(conn: &Connection) -> Result<Vec<ConnectionRecord>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, folder_id, name, method, host, port, username,
                    ssh_host, ssh_port, ssh_user, ssh_auth, ssh_key_path,
                    tls_mode, tls_ca_path, tls_cert_path, tls_key_path,
                    default_schema, row_limit, secret_ref, secret_mode,
                    color, sort_order, created_at, updated_at
             FROM connections ORDER BY sort_order ASC, name ASC",
        )
        .map_err(map_rusqlite_error)?;
    let rows = stmt
        .query_map([], row_to_connection)
        .map_err(map_rusqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)
}

/// Deletes a connection by `id`.
///
/// # Errors
/// Returns `Store.NotFound` if no matching connection exists.
pub fn delete_connection(conn: &Connection, id: &str) -> Result<(), AppError> {
    let affected = conn
        .execute("DELETE FROM connections WHERE id = ?1", params![id])
        .map_err(map_rusqlite_error)?;
    if affected == 0 {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "connection")
            .with_param("id", id));
    }
    Ok(())
}

fn row_to_connection(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConnectionRecord> {
    let port_i64: i64 = row.get(5)?;
    let ssh_port_opt: Option<i64> = row.get(8)?;
    let row_limit_i64: i64 = row.get(17)?;

    Ok(ConnectionRecord {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        name: row.get(2)?,
        method: row.get(3)?,
        host: row.get(4)?,
        port: u16::try_from(port_i64).unwrap_or(3306),
        username: row.get(6)?,
        ssh_host: row.get(7)?,
        ssh_port: ssh_port_opt.and_then(|p| u16::try_from(p).ok()),
        ssh_user: row.get(9)?,
        ssh_auth: row.get(10)?,
        ssh_key_path: row.get(11)?,
        tls_mode: row.get(12)?,
        tls_ca_path: row.get(13)?,
        tls_cert_path: row.get(14)?,
        tls_key_path: row.get(15)?,
        default_schema: row.get(16)?,
        row_limit: u32::try_from(row_limit_i64).unwrap_or(1000),
        secret_ref: row.get(18)?,
        secret_mode: row.get(19)?,
        color: row.get(20)?,
        sort_order: row.get(21)?,
        created_at: row.get(22)?,
        updated_at: row.get(23)?,
    })
}

/// Reads a raw JSON setting value by key.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn get_setting_json(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    conn.query_row(
        "SELECT value_json FROM settings WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(map_rusqlite_error)
}

/// Writes a raw JSON setting value by key.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn set_setting_json(conn: &Connection, key: &str, value_json: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO settings (key, value_json) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        params![key, value_json],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Loads persisted [`Settings`], returning defaults if not yet saved.
///
/// # Errors
/// Returns [`AppError`] if reading or deserializing fails.
pub fn load_settings(conn: &Connection) -> Result<Settings, AppError> {
    match get_setting_json(conn, SETTINGS_KEY)? {
        Some(json) => {
            let parsed: Settings = serde_json::from_str(&json).map_err(|err| {
                AppError::new(ErrorCode::StoreCorrupted, SourceKind::Store)
                    .with_detail(format!("invalid settings JSON: {err}"))
            })?;
            Ok(parsed)
        }
        None => Ok(Settings::default()),
    }
}

/// Validates and saves [`Settings`] into the `settings` table.
///
/// # Errors
/// Returns [`AppError`] on validation or SQLite failure.
pub fn save_settings(conn: &Connection, settings: &Settings) -> Result<(), AppError> {
    settings.validate()?;
    let json = serde_json::to_string(settings)
        .map_err(|err| AppError::internal(format!("failed to serialize settings: {err}")))?;
    set_setting_json(conn, SETTINGS_KEY, &json)
}

/// Inserts or updates a trusted SSH host fingerprint.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn upsert_known_host(conn: &Connection, host: &KnownHostRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO known_hosts (host, port, key_type, fingerprint, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(host, port) DO UPDATE SET
           key_type = excluded.key_type,
           fingerprint = excluded.fingerprint,
           added_at = excluded.added_at",
        params![
            host.host,
            i64::from(host.port),
            host.key_type,
            host.fingerprint,
            host.added_at
        ],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Fetches a known SSH host fingerprint for `(host, port)`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn get_known_host(
    conn: &Connection,
    host: &str,
    port: u16,
) -> Result<Option<KnownHostRecord>, AppError> {
    conn.query_row(
        "SELECT host, port, key_type, fingerprint, added_at
         FROM known_hosts WHERE host = ?1 AND port = ?2",
        params![host, i64::from(port)],
        |row| {
            let port_i64: i64 = row.get(1)?;
            Ok(KnownHostRecord {
                host: row.get(0)?,
                port: u16::try_from(port_i64).unwrap_or(22),
                key_type: row.get(2)?,
                fingerprint: row.get(3)?,
                added_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(map_rusqlite_error)
}

/// Deletes a known SSH host fingerprint.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn delete_known_host(conn: &Connection, host: &str, port: u16) -> Result<(), AppError> {
    conn.execute(
        "DELETE FROM known_hosts WHERE host = ?1 AND port = ?2",
        params![host, i64::from(port)],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

impl Store {
    /// Loads [`Settings`] asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on database or JSON error.
    pub async fn get_settings(&self) -> Result<Settings, AppError> {
        self.with_conn(load_settings).await
    }

    /// Applies a [`SettingsPatch`], validates, and persists the updated [`Settings`].
    ///
    /// # Errors
    /// Returns [`AppError`] (`Validation.*` or `Store.*`).
    pub async fn update_settings(&self, patch: SettingsPatch) -> Result<Settings, AppError> {
        self.with_conn(move |conn| {
            let current = load_settings(conn)?;
            let next = current.apply_patch(patch)?;
            save_settings(conn, &next)?;
            Ok(next)
        })
        .await
    }

    /// Lists all connection folders asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn list_folders(&self) -> Result<Vec<FolderRecord>, AppError> {
        self.with_conn(list_folders).await
    }

    /// Validates and saves a folder asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on validation or SQLite failure.
    pub async fn save_folder(&self, folder: FolderRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| {
            if folder.name.trim().is_empty() {
                return Err(AppError::validation(
                    ErrorCode::ValidationRequired,
                    "name",
                    "Folder name cannot be empty",
                ));
            }
            validate_folder_parent(conn, Some(&folder.id), folder.parent_id.as_deref())?;
            upsert_folder(conn, &folder)
        })
        .await
    }

    /// Deletes a folder with either root-promotion or recursive connection deletion.
    /// Returns the list of deleted connection IDs (empty if `delete_connections` is false).
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn delete_folder_with_strategy(
        &self,
        folder_id: String,
        delete_connections: bool,
    ) -> Result<Vec<String>, AppError> {
        self.with_conn(move |conn| {
            delete_folder_with_strategy(conn, &folder_id, delete_connections)
        })
        .await
    }

    /// Moves a folder under a new parent and updates sort order.
    ///
    /// # Errors
    /// Returns [`AppError`] on cycle/depth violation or SQLite failure.
    pub async fn move_folder(
        &self,
        id: String,
        parent_id: Option<String>,
        sort_order: i64,
    ) -> Result<(), AppError> {
        self.with_conn(move |conn| move_folder(conn, &id, parent_id.as_deref(), sort_order))
            .await
    }

    /// Lists all saved connection records asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn list_connections(&self) -> Result<Vec<ConnectionRecord>, AppError> {
        self.with_conn(list_connections).await
    }

    /// Fetches a connection record by ID asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Store.NotFound` if missing).
    pub async fn get_connection(&self, id: String) -> Result<ConnectionRecord, AppError> {
        self.with_conn(move |conn| get_connection(conn, &id)).await
    }

    /// Inserts or updates a connection record asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn upsert_connection(&self, item: ConnectionRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| upsert_connection(conn, &item))
            .await
    }

    /// Deletes a connection record asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Store.NotFound` if missing).
    pub async fn delete_connection(&self, id: String) -> Result<(), AppError> {
        self.with_conn(move |conn| delete_connection(conn, &id))
            .await
    }

    /// Moves a connection into a folder (or root when `folder_id` is `None`).
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn move_connection(
        &self,
        id: String,
        folder_id: Option<String>,
        sort_order: i64,
    ) -> Result<(), AppError> {
        self.with_conn(move |conn| move_connection(conn, &id, folder_id.as_deref(), sort_order))
            .await
    }

    /// Reads a known SSH host fingerprint asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn get_known_host(
        &self,
        host: String,
        port: u16,
    ) -> Result<Option<KnownHostRecord>, AppError> {
        self.with_conn(move |conn| get_known_host(conn, &host, port))
            .await
    }

    /// Upserts a trusted SSH host fingerprint asynchronously.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn upsert_known_host(&self, record: KnownHostRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| upsert_known_host(conn, &record))
            .await
    }

    /// Lists saved diagram layouts for a connection (`P11-T05`).
    pub async fn list_diagram_layouts(
        &self,
        connection_id: String,
    ) -> Result<Vec<DiagramLayoutRecord>, AppError> {
        self.with_conn(move |conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, connection_id, schema_name, layout_json, updated_at \
                     FROM diagram_layouts WHERE connection_id = ?1 ORDER BY updated_at DESC",
                )
                .map_err(map_rusqlite_error)?;
            let rows = stmt
                .query_map(params![connection_id], |row| {
                    Ok(DiagramLayoutRecord {
                        id: row.get(0)?,
                        connection_id: row.get(1)?,
                        name: row.get(2)?,
                        layout_json: row.get(3)?,
                        updated_at: row.get(4)?,
                    })
                })
                .map_err(map_rusqlite_error)?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite_error)
        })
        .await
    }

    /// Saves or updates a diagram layout (`P11-T05`).
    pub async fn save_diagram_layout(&self, rec: DiagramLayoutRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| {
            conn.execute(
                "INSERT INTO diagram_layouts (id, connection_id, schema_name, layout_json, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(connection_id, schema_name) DO UPDATE SET \
                   layout_json = excluded.layout_json, \
                   updated_at = excluded.updated_at",
                params![rec.id, rec.connection_id, rec.name, rec.layout_json, rec.updated_at],
            )
            .map_err(map_rusqlite_error)?;
            Ok(())
        })
        .await
    }

    /// Deletes a saved diagram layout by ID.
    pub async fn delete_diagram_layout(&self, id: String) -> Result<(), AppError> {
        self.with_conn(move |conn| {
            conn.execute("DELETE FROM diagram_layouts WHERE id = ?1", params![id])
                .map_err(map_rusqlite_error)?;
            Ok(())
        })
        .await
    }
}

/// Validates that assigning `parent_id` to `folder_id` does not create a cycle
/// and keeps total nesting depth within [`MAX_FOLDER_DEPTH`] (5 levels).
///
/// # Errors
/// Returns `Validation.Failed` on cycle or `Validation.OutOfRange` if depth > 5.
pub fn validate_folder_parent(
    conn: &Connection,
    folder_id: Option<&str>,
    parent_id: Option<&str>,
) -> Result<(), AppError> {
    let Some(mut cur_id) = parent_id.map(str::to_string) else {
        return Ok(());
    };

    let folders = list_folders(conn)?;
    let by_id: std::collections::HashMap<String, Option<String>> =
        folders.into_iter().map(|f| (f.id, f.parent_id)).collect();

    let mut depth = 1usize; // folder itself = 1, parent = +1 -> depth of parent chain + 1
    let mut visited = std::collections::HashSet::new();

    loop {
        if let Some(self_id) = folder_id {
            if cur_id == self_id {
                return Err(AppError::validation(
                    ErrorCode::ValidationFailed,
                    "parent_id",
                    "Folder cannot be its own ancestor",
                ));
            }
        }
        if !visited.insert(cur_id.clone()) {
            return Err(AppError::validation(
                ErrorCode::ValidationFailed,
                "parent_id",
                "Cycle detected in folder hierarchy",
            ));
        }

        depth += 1;
        if depth > MAX_FOLDER_DEPTH {
            return Err(AppError::validation(
                ErrorCode::ValidationOutOfRange,
                "parent_id",
                format!("Folder nesting cannot exceed {MAX_FOLDER_DEPTH} levels"),
            ));
        }

        match by_id.get(&cur_id) {
            Some(Some(next_parent)) => cur_id = next_parent.clone(),
            Some(None) => break,
            None => {
                return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
                    .with_param("entity", "folder")
                    .with_param("id", cur_id));
            }
        }
    }

    Ok(())
}

/// Moves a folder under `parent_id` and updates `sort_order`.
///
/// # Errors
/// Returns [`AppError`] on invalid hierarchy or missing folder.
pub fn move_folder(
    conn: &Connection,
    id: &str,
    parent_id: Option<&str>,
    sort_order: i64,
) -> Result<(), AppError> {
    validate_folder_parent(conn, Some(id), parent_id)?;
    let affected = conn
        .execute(
            "UPDATE folders SET parent_id = ?1, sort_order = ?2 WHERE id = ?3",
            params![parent_id, sort_order, id],
        )
        .map_err(map_rusqlite_error)?;
    if affected == 0 {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "folder")
            .with_param("id", id));
    }
    Ok(())
}

/// Moves a connection into `folder_id` (or root if `None`) and updates `sort_order`.
///
/// # Errors
/// Returns [`AppError`] on missing connection or SQLite failure.
pub fn move_connection(
    conn: &Connection,
    id: &str,
    folder_id: Option<&str>,
    sort_order: i64,
) -> Result<(), AppError> {
    let affected = conn
        .execute(
            "UPDATE connections SET folder_id = ?1, sort_order = ?2 WHERE id = ?3",
            params![folder_id, sort_order, id],
        )
        .map_err(map_rusqlite_error)?;
    if affected == 0 {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "connection")
            .with_param("id", id));
    }
    Ok(())
}

/// Deletes `folder_id`.
/// - If `delete_connections == false`, moves direct child folders and connections to root (`NULL`).
/// - If `delete_connections == true`, recursively deletes all descendant folders and connections,
///   returning the deleted connection IDs so callers can purge stored secrets.
///
/// # Errors
/// Returns [`AppError`] on missing folder or SQLite failure.
pub fn delete_folder_with_strategy(
    conn: &Connection,
    folder_id: &str,
    delete_connections: bool,
) -> Result<Vec<String>, AppError> {
    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM folders WHERE id = ?1",
            params![folder_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite_error)?;
    if exists.is_none() {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "folder")
            .with_param("id", folder_id));
    }

    if !delete_connections {
        conn.execute(
            "UPDATE connections SET folder_id = NULL WHERE folder_id = ?1",
            params![folder_id],
        )
        .map_err(map_rusqlite_error)?;
        conn.execute(
            "UPDATE folders SET parent_id = NULL WHERE parent_id = ?1",
            params![folder_id],
        )
        .map_err(map_rusqlite_error)?;
        delete_folder(conn, folder_id)?;
        return Ok(Vec::new());
    }

    // Collect all descendant folder IDs (BFS)
    let all_folders = list_folders(conn)?;
    let mut subtree_ids = vec![folder_id.to_string()];
    let mut idx = 0usize;
    while idx < subtree_ids.len() {
        let cur = subtree_ids[idx].clone();
        for f in &all_folders {
            if f.parent_id.as_deref() == Some(cur.as_str()) {
                subtree_ids.push(f.id.clone());
            }
        }
        idx += 1;
    }

    // Collect connection IDs in subtree
    let all_conns = list_connections(conn)?;
    let deleted_conn_ids: Vec<String> = all_conns
        .into_iter()
        .filter(|c| {
            c.folder_id
                .as_deref()
                .is_some_and(|fid| subtree_ids.iter().any(|s| s == fid))
        })
        .map(|c| c.id)
        .collect();

    for cid in &deleted_conn_ids {
        delete_connection(conn, cid)?;
    }

    // Delete folders bottom-up (reverse BFS order)
    for fid in subtree_ids.iter().rev() {
        delete_folder(conn, fid)?;
    }

    Ok(deleted_conn_ids)
}

const WORKSPACE_STATE_KEY: &str = "workspace";

/// Lists all saved editor tabs ordered by `sort_order`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn list_editor_tabs(conn: &Connection) -> Result<Vec<EditorTabRecord>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, connection_id, title, file_path, sql_text, cursor_offset,
                    cursor_json, scroll_top, current_schema, is_dirty, sort_order, updated_at
             FROM editor_tabs
             ORDER BY sort_order ASC, updated_at ASC",
        )
        .map_err(map_rusqlite_error)?;
    let rows = stmt
        .query_map([], |row| {
            let dirty: i64 = row.get(9)?;
            Ok(EditorTabRecord {
                id: row.get(0)?,
                connection_id: row.get(1)?,
                title: row.get(2)?,
                file_path: row.get(3)?,
                sql_text: row.get(4)?,
                cursor_offset: row.get(5)?,
                cursor_json: row.get(6)?,
                scroll_top: row.get(7)?,
                current_schema: row.get(8)?,
                is_dirty: dirty != 0,
                sort_order: row.get(10)?,
                updated_at: row.get(11)?,
            })
        })
        .map_err(map_rusqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)
}

/// Inserts or updates a single editor tab.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn upsert_editor_tab(conn: &Connection, tab: &EditorTabRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO editor_tabs (
            id, connection_id, title, file_path, sql_text, cursor_offset,
            cursor_json, scroll_top, current_schema, is_dirty, sort_order, updated_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(id) DO UPDATE SET
            connection_id = excluded.connection_id,
            title = excluded.title,
            file_path = excluded.file_path,
            sql_text = excluded.sql_text,
            cursor_offset = excluded.cursor_offset,
            cursor_json = excluded.cursor_json,
            scroll_top = excluded.scroll_top,
            current_schema = excluded.current_schema,
            is_dirty = excluded.is_dirty,
            sort_order = excluded.sort_order,
            updated_at = excluded.updated_at",
        params![
            tab.id,
            tab.connection_id,
            tab.title,
            tab.file_path,
            tab.sql_text,
            tab.cursor_offset,
            tab.cursor_json,
            tab.scroll_top,
            tab.current_schema,
            i64::from(tab.is_dirty),
            tab.sort_order,
            tab.updated_at,
        ],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Replaces or updates a batch of editor tabs atomically inside a single SQLite transaction.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn save_editor_tabs_batch(conn: &Connection, tabs: &[EditorTabRecord]) -> Result<(), AppError> {
    let tx = conn.unchecked_transaction().map_err(map_rusqlite_error)?;
    for tab in tabs {
        upsert_editor_tab(&tx, tab)?;
    }
    tx.commit().map_err(map_rusqlite_error)?;
    Ok(())
}

/// Deletes an editor tab by `id`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn delete_editor_tab(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM editor_tabs WHERE id = ?1", params![id])
        .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Reads persisted workspace state (`open_connection_ids`, `active_tab_id`).
///
/// # Errors
/// Returns [`AppError`] on SQLite or JSON failure.
pub fn get_workspace_state(conn: &Connection) -> Result<WorkspaceState, AppError> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value_json FROM workspace_state WHERE key = ?1",
            params![WORKSPACE_STATE_KEY],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_rusqlite_error)?;
    match raw {
        Some(json) => serde_json::from_str(&json).map_err(|e| {
            AppError::new(ErrorCode::StoreCorrupted, SourceKind::Store)
                .with_detail(format!("Invalid workspace_state JSON: {e}"))
        }),
        None => Ok(WorkspaceState::default()),
    }
}

/// Persists workspace state (`open_connection_ids`, `active_tab_id`).
///
/// # Errors
/// Returns [`AppError`] on SQLite or JSON failure.
pub fn set_workspace_state(
    conn: &Connection,
    state: &WorkspaceState,
    updated_at: &str,
) -> Result<(), AppError> {
    let json = serde_json::to_string(state).map_err(|e| AppError::internal(e.to_string()))?;
    conn.execute(
        "INSERT INTO workspace_state (key, value_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET
            value_json = excluded.value_json,
            updated_at = excluded.updated_at",
        params![WORKSPACE_STATE_KEY, json, updated_at],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Updates `connections.row_limit` for a saved connection (`P5-T10`).
///
/// # Errors
/// Returns `Store.NotFound` if `connection_id` does not exist.
pub fn update_connection_row_limit(
    conn: &Connection,
    connection_id: &str,
    row_limit: u32,
) -> Result<(), AppError> {
    let affected = conn
        .execute(
            "UPDATE connections SET row_limit = ?1 WHERE id = ?2",
            params![i64::from(row_limit), connection_id],
        )
        .map_err(map_rusqlite_error)?;
    if affected == 0 {
        return Err(AppError::new(ErrorCode::StoreNotFound, SourceKind::Store)
            .with_param("entity", "connection")
            .with_param("id", connection_id));
    }
    Ok(())
}

impl Store {
    /// Lists all saved editor tabs.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn list_editor_tabs(&self) -> Result<Vec<EditorTabRecord>, AppError> {
        self.with_conn(list_editor_tabs).await
    }

    /// Saves a single editor tab.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn upsert_editor_tab(&self, tab: EditorTabRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| upsert_editor_tab(conn, &tab))
            .await
    }

    /// Saves multiple editor tabs inside a single SQLite transaction.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn save_editor_tabs_batch(&self, tabs: Vec<EditorTabRecord>) -> Result<(), AppError> {
        self.with_conn(move |conn| save_editor_tabs_batch(conn, &tabs))
            .await
    }

    /// Deletes an editor tab by `id`.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn delete_editor_tab(&self, id: String) -> Result<(), AppError> {
        self.with_conn(move |conn| delete_editor_tab(conn, &id))
            .await
    }

    /// Loads workspace state.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn get_workspace_state(&self) -> Result<WorkspaceState, AppError> {
        self.with_conn(get_workspace_state).await
    }

    /// Saves workspace state.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn set_workspace_state(
        &self,
        state: WorkspaceState,
        updated_at: String,
    ) -> Result<(), AppError> {
        self.with_conn(move |conn| set_workspace_state(conn, &state, &updated_at))
            .await
    }

    /// Updates `row_limit` for a saved connection.
    ///
    /// # Errors
    /// Returns [`AppError`] on missing connection or SQLite failure.
    pub async fn update_connection_row_limit(
        &self,
        connection_id: String,
        row_limit: u32,
    ) -> Result<(), AppError> {
        self.with_conn(move |conn| update_connection_row_limit(conn, &connection_id, row_limit))
            .await
    }

    /// Inserts a query history record.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn insert_query_history(&self, rec: QueryHistoryRecord) -> Result<(), AppError> {
        self.with_conn(move |conn| insert_query_history(conn, &rec))
            .await
    }

    /// Lists query history records matching `filter`.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn list_query_history(
        &self,
        filter: QueryHistoryFilter,
    ) -> Result<Vec<QueryHistoryRecord>, AppError> {
        self.with_conn(move |conn| list_query_history(conn, &filter))
            .await
    }

    /// Lists distinct connection and schema names stored in query history.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn list_query_history_facets(
        &self,
        connection_name: Option<String>,
    ) -> Result<QueryHistoryFacets, AppError> {
        self.with_conn(move |conn| list_query_history_facets(conn, connection_name.as_deref()))
            .await
    }

    /// Deletes a single query history record by `id`.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn delete_query_history(&self, id: String) -> Result<(), AppError> {
        self.with_conn(move |conn| delete_query_history(conn, &id))
            .await
    }

    /// Clears all stored query history records.
    ///
    /// # Errors
    /// Returns [`AppError`] on SQLite failure.
    pub async fn clear_query_history(&self) -> Result<(), AppError> {
        self.with_conn(clear_query_history).await
    }
}

/// Inserts a query history record into SQLite.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn insert_query_history(conn: &Connection, rec: &QueryHistoryRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO query_history (
            id, connection_id, connection_name, schema_name, sql_text,
            row_count, duration_ms, status, error_message, executed_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            rec.id,
            rec.connection_id,
            rec.connection_name,
            rec.schema_name,
            rec.sql_text,
            rec.row_count,
            rec.duration_ms,
            rec.status,
            rec.error_message,
            rec.executed_at,
        ],
    )
    .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Lists query history records matching `filter`, ordered newest first.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn list_query_history(
    conn: &Connection,
    filter: &QueryHistoryFilter,
) -> Result<Vec<QueryHistoryRecord>, AppError> {
    let conn_filter = filter
        .connection_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let schema_filter = filter
        .schema_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let search_pattern = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));
    let limit = filter.limit.unwrap_or(500).clamp(1, 5000);

    let mut stmt = conn
        .prepare(
            "SELECT id, connection_id, connection_name, schema_name, sql_text,
                    row_count, duration_ms, status, error_message, executed_at
             FROM query_history
             WHERE (?1 IS NULL OR connection_name = ?1)
               AND (?2 IS NULL OR schema_name = ?2)
               AND (?3 IS NULL OR sql_text LIKE ?3)
             ORDER BY executed_at DESC, rowid DESC
             LIMIT ?4",
        )
        .map_err(map_rusqlite_error)?;

    let rows = stmt
        .query_map(
            params![conn_filter, schema_filter, search_pattern, limit],
            |row| {
                Ok(QueryHistoryRecord {
                    id: row.get(0)?,
                    connection_id: row.get(1)?,
                    connection_name: row.get(2)?,
                    schema_name: row.get(3)?,
                    sql_text: row.get(4)?,
                    row_count: row.get(5)?,
                    duration_ms: row.get(6)?,
                    status: row.get(7)?,
                    error_message: row.get(8)?,
                    executed_at: row.get(9)?,
                })
            },
        )
        .map_err(map_rusqlite_error)?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)
}

/// Lists distinct connection names and schema names stored in `query_history`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn list_query_history_facets(
    conn: &Connection,
    connection_name: Option<&str>,
) -> Result<QueryHistoryFacets, AppError> {
    let conn_filter = connection_name.map(str::trim).filter(|s| !s.is_empty());

    let mut conn_stmt = conn
        .prepare(
            "SELECT DISTINCT connection_name
             FROM query_history
             WHERE TRIM(connection_name) != ''
             ORDER BY connection_name COLLATE NOCASE ASC",
        )
        .map_err(map_rusqlite_error)?;
    let connections = conn_stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(map_rusqlite_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)?;

    let mut schema_stmt = conn
        .prepare(
            "SELECT DISTINCT schema_name
             FROM query_history
             WHERE schema_name IS NOT NULL
               AND TRIM(schema_name) != ''
               AND (?1 IS NULL OR connection_name = ?1)
             ORDER BY schema_name COLLATE NOCASE ASC",
        )
        .map_err(map_rusqlite_error)?;
    let schemas = schema_stmt
        .query_map(params![conn_filter], |row| row.get::<_, String>(0))
        .map_err(map_rusqlite_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite_error)?;

    Ok(QueryHistoryFacets {
        connections,
        schemas,
    })
}

/// Deletes a single query history record by `id`.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn delete_query_history(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM query_history WHERE id = ?1", params![id])
        .map_err(map_rusqlite_error)?;
    Ok(())
}

/// Clears all query history records.
///
/// # Errors
/// Returns [`AppError`] on SQLite failure.
pub fn clear_query_history(conn: &Connection) -> Result<(), AppError> {
    conn.execute("DELETE FROM query_history", [])
        .map_err(map_rusqlite_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use qf_core::settings::UiSettingsPatch;

    #[test]
    fn crud_folders_connections_and_known_hosts() {
        let store = Store::open_in_memory().expect("in-memory store");
        store
            .with_conn_sync(|conn| {
                let folder = FolderRecord {
                    id: "f-1".to_string(),
                    parent_id: None,
                    name: "Production".to_string(),
                    sort_order: 1,
                };
                upsert_folder(conn, &folder)?;
                assert_eq!(list_folders(conn)?.len(), 1);

                let record = ConnectionRecord {
                    id: "c-1".to_string(),
                    folder_id: Some("f-1".to_string()),
                    name: "Primary DB".to_string(),
                    method: "tcp".to_string(),
                    host: "127.0.0.1".to_string(),
                    port: 3306,
                    username: "root".to_string(),
                    ssh_host: None,
                    ssh_port: None,
                    ssh_user: None,
                    ssh_auth: None,
                    ssh_key_path: None,
                    tls_mode: "preferred".to_string(),
                    tls_ca_path: None,
                    tls_cert_path: None,
                    tls_key_path: None,
                    default_schema: Some("qf_test".to_string()),
                    row_limit: 1000,
                    secret_ref: Some("conn:c-1:mysql_password".to_string()),
                    secret_mode: "store".to_string(),
                    color: Some("#2563eb".to_string()),
                    sort_order: 0,
                    created_at: "2026-12-25T00:00:00Z".to_string(),
                    updated_at: "2026-12-25T00:00:00Z".to_string(),
                };
                upsert_connection(conn, &record)?;
                assert_eq!(get_connection(conn, "c-1")?.name, "Primary DB");
                assert_eq!(list_connections(conn)?.len(), 1);

                let kh = KnownHostRecord {
                    host: "bastion.local".to_string(),
                    port: 22,
                    key_type: "ssh-ed25519".to_string(),
                    fingerprint: "SHA256:abcdef".to_string(),
                    added_at: "2026-12-25T00:00:00Z".to_string(),
                };
                upsert_known_host(conn, &kh)?;
                assert_eq!(
                    get_known_host(conn, "bastion.local", 22)?.map(|k| k.fingerprint),
                    Some("SHA256:abcdef".to_string())
                );
                delete_known_host(conn, "bastion.local", 22)?;
                assert!(get_known_host(conn, "bastion.local", 22)?.is_none());

                delete_connection(conn, "c-1")?;
                delete_folder(conn, "f-1")?;
                Ok(())
            })
            .expect("crud ok");
    }

    #[test]
    fn open_detects_corrupted_db_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("queryforge.db");
        std::fs::write(&db_path, b"this is not a valid sqlite database file").expect("write");

        let err = match Store::open(&db_path) {
            Ok(_) => panic!("expected corrupted error"),
            Err(e) => e,
        };
        assert_eq!(err.code, ErrorCode::StoreCorrupted);
    }

    #[tokio::test]
    async fn settings_round_trip_and_validation() {
        let store = Store::open_in_memory().expect("in-memory");
        let initial = store.get_settings().await.expect("get_settings");
        assert_eq!(initial.ui.language, "en");

        let updated = store
            .update_settings(SettingsPatch {
                ui: Some(UiSettingsPatch {
                    language: Some("vi".to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .await
            .expect("update_settings");
        assert_eq!(updated.ui.language, "vi");

        let reloaded = store.get_settings().await.expect("reload");
        assert_eq!(reloaded.ui.language, "vi");

        let err = store
            .update_settings(SettingsPatch {
                ui: Some(UiSettingsPatch {
                    font_size: Some(99),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .await
            .expect_err("invalid font size");
        assert_eq!(err.code, ErrorCode::ValidationOutOfRange);
    }

    #[test]
    fn folder_depth_limit_cycle_and_delete_strategies() {
        let store = Store::open_in_memory().expect("in-memory");
        store
            .with_conn_sync(|conn| {
                // Build 5 levels: f1 -> f2 -> f3 -> f4 -> f5
                for level in 1..=5 {
                    let id = format!("f{level}");
                    let parent_id = if level == 1 {
                        None
                    } else {
                        Some(format!("f{}", level - 1))
                    };
                    validate_folder_parent(conn, Some(&id), parent_id.as_deref())?;
                    upsert_folder(
                        conn,
                        &FolderRecord {
                            id,
                            parent_id,
                            name: format!("Level {level}"),
                            sort_order: level,
                        },
                    )?;
                }

                // 6th level must fail
                let depth_err = validate_folder_parent(conn, Some("f6"), Some("f5"))
                    .expect_err("depth 6 rejected");
                assert_eq!(depth_err.code, ErrorCode::ValidationOutOfRange);

                // Cycle must fail
                let cycle_err = move_folder(conn, "f1", Some("f3"), 0).expect_err("cycle rejected");
                assert_eq!(cycle_err.code, ErrorCode::ValidationFailed);

                // Add connection inside f2
                upsert_connection(
                    conn,
                    &ConnectionRecord {
                        id: "c-sub".to_string(),
                        folder_id: Some("f2".to_string()),
                        name: "Sub Conn".to_string(),
                        method: "tcp".to_string(),
                        host: "127.0.0.1".to_string(),
                        port: 3306,
                        username: "root".to_string(),
                        ssh_host: None,
                        ssh_port: None,
                        ssh_user: None,
                        ssh_auth: None,
                        ssh_key_path: None,
                        tls_mode: "preferred".to_string(),
                        tls_ca_path: None,
                        tls_cert_path: None,
                        tls_key_path: None,
                        default_schema: None,
                        row_limit: 1000,
                        secret_ref: None,
                        secret_mode: "store".to_string(),
                        color: None,
                        sort_order: 0,
                        created_at: "2026-12-25T00:00:00Z".to_string(),
                        updated_at: "2026-12-25T00:00:00Z".to_string(),
                    },
                )?;

                // Delete f1 preserving connections -> f2 promoted to root
                let deleted_ids = delete_folder_with_strategy(conn, "f1", false)?;
                assert!(deleted_ids.is_empty());
                assert!(get_connection(conn, "c-sub")?.folder_id.is_some());

                // Delete f2 with delete_connections=true -> removes f2..f5 and c-sub
                let deleted_sub = delete_folder_with_strategy(conn, "f2", true)?;
                assert_eq!(deleted_sub, vec!["c-sub".to_string()]);
                assert!(list_connections(conn)?.is_empty());
                assert!(list_folders(conn)?.is_empty());

                Ok(())
            })
            .expect("folder tests ok");
    }

    #[tokio::test]
    async fn editor_tabs_workspace_and_row_limit_round_trip() {
        let store = Store::open_in_memory().expect("in-memory");
        let tab1 = EditorTabRecord {
            id: "tab-1".to_string(),
            connection_id: None,
            title: "Query 1".to_string(),
            file_path: None,
            sql_text: "SELECT 1;".to_string(),
            cursor_offset: 9,
            cursor_json: Some("{\"anchor\":9,\"head\":9}".to_string()),
            scroll_top: 120,
            current_schema: Some("qf_test".to_string()),
            is_dirty: true,
            sort_order: 0,
            updated_at: "2026-12-25T00:00:00Z".to_string(),
        };
        let tab2 = EditorTabRecord {
            id: "tab-2".to_string(),
            connection_id: None,
            title: "orders.sql".to_string(),
            file_path: Some("C:/tmp/orders.sql".to_string()),
            sql_text: "SELECT * FROM orders;".to_string(),
            cursor_offset: 0,
            cursor_json: None,
            scroll_top: 0,
            current_schema: None,
            is_dirty: false,
            sort_order: 1,
            updated_at: "2026-12-25T00:00:01Z".to_string(),
        };

        store
            .save_editor_tabs_batch(vec![tab1.clone(), tab2.clone()])
            .await
            .expect("batch save");
        let listed = store.list_editor_tabs().await.expect("list");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].scroll_top, 120);
        assert_eq!(listed[0].current_schema.as_deref(), Some("qf_test"));
        assert!(listed[0].is_dirty);

        store
            .set_workspace_state(
                WorkspaceState {
                    open_connection_ids: vec!["c-1".to_string()],
                    active_tab_id: Some("tab-2".to_string()),
                },
                "2026-12-25T00:00:02Z".to_string(),
            )
            .await
            .expect("set workspace");
        let ws = store.get_workspace_state().await.expect("get workspace");
        assert_eq!(ws.active_tab_id.as_deref(), Some("tab-2"));

        store
            .delete_editor_tab("tab-1".to_string())
            .await
            .expect("delete tab");
        assert_eq!(store.list_editor_tabs().await.expect("list").len(), 1);
    }

    #[tokio::test]
    async fn query_history_insert_filter_facets_delete_clear() {
        let store = Store::open_in_memory().expect("in-memory");
        store
            .insert_query_history(QueryHistoryRecord {
                id: "h1".to_string(),
                connection_id: Some("c1".to_string()),
                connection_name: "Localhost".to_string(),
                schema_name: Some("shop".to_string()),
                sql_text: "SELECT * FROM users".to_string(),
                row_count: 15,
                duration_ms: 12,
                status: "success".to_string(),
                error_message: None,
                executed_at: "1700000001000".to_string(),
            })
            .await
            .expect("insert h1");
        store
            .insert_query_history(QueryHistoryRecord {
                id: "h2".to_string(),
                connection_id: Some("c2".to_string()),
                connection_name: "Staging".to_string(),
                schema_name: Some("billing".to_string()),
                sql_text: "SELECT * FROM invoices".to_string(),
                row_count: 0,
                duration_ms: 5,
                status: "failed".to_string(),
                error_message: Some("Table not found".to_string()),
                executed_at: "1700000002000".to_string(),
            })
            .await
            .expect("insert h2");

        let all = store
            .list_query_history(QueryHistoryFilter::default())
            .await
            .expect("list all");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "h2");

        let by_conn = store
            .list_query_history(QueryHistoryFilter {
                connection_name: Some("Localhost".to_string()),
                ..Default::default()
            })
            .await
            .expect("filter conn");
        assert_eq!(by_conn.len(), 1);
        assert_eq!(by_conn[0].id, "h1");

        let by_schema = store
            .list_query_history(QueryHistoryFilter {
                schema_name: Some("billing".to_string()),
                ..Default::default()
            })
            .await
            .expect("filter schema");
        assert_eq!(by_schema.len(), 1);
        assert_eq!(by_schema[0].id, "h2");

        let facets_all = store
            .list_query_history_facets(None)
            .await
            .expect("facets all");
        assert_eq!(facets_all.connections, vec!["Localhost", "Staging"]);
        assert_eq!(facets_all.schemas, vec!["billing", "shop"]);

        let facets_local = store
            .list_query_history_facets(Some("Localhost".to_string()))
            .await
            .expect("facets local");
        assert_eq!(facets_local.schemas, vec!["shop"]);

        store
            .delete_query_history("h1".to_string())
            .await
            .expect("delete h1");
        assert_eq!(
            store
                .list_query_history(QueryHistoryFilter::default())
                .await
                .expect("after delete")
                .len(),
            1
        );

        store.clear_query_history().await.expect("clear");
        assert!(store
            .list_query_history(QueryHistoryFilter::default())
            .await
            .expect("after clear")
            .is_empty());
    }
}
