//! SQLite schema migrations for `queryforge.db` using `rusqlite_migration`.

use rusqlite_migration::{Migrations, M};

/// Latest schema version matching the number of migrations in [`migrations()`].
pub const LATEST_SCHEMA_VERSION: usize = 3;

const V1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS folders (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES folders(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_folders_parent_id ON folders(parent_id);

CREATE TABLE IF NOT EXISTS connections (
    id TEXT PRIMARY KEY,
    folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    method TEXT NOT NULL,
    host TEXT NOT NULL,
    port INTEGER NOT NULL,
    username TEXT NOT NULL,
    ssh_host TEXT,
    ssh_port INTEGER,
    ssh_user TEXT,
    ssh_auth TEXT,
    ssh_key_path TEXT,
    tls_mode TEXT NOT NULL DEFAULT 'preferred',
    tls_ca_path TEXT,
    tls_cert_path TEXT,
    tls_key_path TEXT,
    default_schema TEXT,
    row_limit INTEGER NOT NULL DEFAULT 1000,
    secret_ref TEXT,
    secret_mode TEXT NOT NULL DEFAULT 'store',
    color TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_connections_folder_id ON connections(folder_id);

CREATE TABLE IF NOT EXISTS editor_tabs (
    id TEXT PRIMARY KEY,
    connection_id TEXT REFERENCES connections(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    file_path TEXT,
    sql_text TEXT NOT NULL DEFAULT '',
    cursor_offset INTEGER NOT NULL DEFAULT 0,
    is_dirty INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS diagram_layouts (
    id TEXT PRIMARY KEY,
    connection_id TEXT NOT NULL REFERENCES connections(id) ON DELETE CASCADE,
    schema_name TEXT NOT NULL,
    layout_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(connection_id, schema_name)
);

CREATE TABLE IF NOT EXISTS known_hosts (
    host TEXT NOT NULL,
    port INTEGER NOT NULL,
    key_type TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY (host, port)
);
"#;

const V2_SQL: &str = r#"
ALTER TABLE editor_tabs ADD COLUMN scroll_top INTEGER NOT NULL DEFAULT 0;
ALTER TABLE editor_tabs ADD COLUMN current_schema TEXT;
ALTER TABLE editor_tabs ADD COLUMN cursor_json TEXT;

CREATE TABLE IF NOT EXISTS workspace_state (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

const V3_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS query_history (
    id TEXT PRIMARY KEY,
    connection_id TEXT,
    connection_name TEXT NOT NULL,
    schema_name TEXT,
    sql_text TEXT NOT NULL,
    row_count INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    error_message TEXT,
    executed_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_query_history_executed_at ON query_history(executed_at DESC);
CREATE INDEX IF NOT EXISTS idx_query_history_conn_name ON query_history(connection_name);
CREATE INDEX IF NOT EXISTS idx_query_history_schema_name ON query_history(schema_name);
"#;

/// Returns the ordered list of database migrations.
#[must_use]
pub fn migrations() -> Migrations<'static> {
    Migrations::new(vec![M::up(V1_SQL), M::up(V2_SQL), M::up(V3_SQL)])
}
