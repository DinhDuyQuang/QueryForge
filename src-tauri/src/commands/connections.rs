//! Connection, folder, secret lifecycle, diagnostics, and session IPC commands.

use crate::commands::tasks::TauriChannelSink;
use crate::state::AppState;
use qf_core::task::TaskKind;
use qf_core::{AppError, ErrorCode, SecretString, SourceKind};
use qf_db::{
    test_connection as db_test_connection, ConnectionConfig, ConnectionMethod, ConnectionSecrets,
    HostKeyDecision, HostKeyVerifier, MysqlConfig, PasswordMode, SessionSummary, SshAuth,
    SshConfig, TestReport, TlsConfig, TlsMode,
};
use qf_store::repo::{ConnectionRecord, FolderRecord, KnownHostRecord};
use qf_store::secrets::{account_key, SecretKind, SecretMode};
use serde::Deserialize;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;
use ts_rs::TS;

/// Ephemeral secrets payload sent from the UI when saving, testing, or connecting.
/// Never persisted to SQLite or logged.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[ts(export)]
pub struct ConnectionSecretsInput {
    pub mysql_password: Option<String>,
    pub ssh_password: Option<String>,
    pub ssh_key_passphrase: Option<String>,
}

/// Request payload for `save_connection`.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct SaveConnectionRequest {
    pub config: ConnectionConfig,
    pub secrets: Option<ConnectionSecretsInput>,
}

struct StoreHostKeyVerifier {
    known: Option<KnownHostRecord>,
}

impl HostKeyVerifier for StoreHostKeyVerifier {
    fn verify(
        &self,
        _host: &str,
        _port: u16,
        _key_type: &str,
        fingerprint: &str,
    ) -> HostKeyDecision {
        match &self.known {
            Some(rec) if rec.fingerprint == fingerprint => HostKeyDecision::Trusted,
            Some(rec) => HostKeyDecision::Mismatch {
                expected: rec.fingerprint.clone(),
            },
            None => HostKeyDecision::Unknown,
        }
    }
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

fn record_to_config(rec: &ConnectionRecord) -> ConnectionConfig {
    let method = if rec.method == "tcp_over_ssh" {
        ConnectionMethod::TcpOverSsh
    } else {
        ConnectionMethod::Tcp
    };
    let ssh = if method == ConnectionMethod::TcpOverSsh {
        let auth = match rec.ssh_auth.as_deref() {
            Some("key_file") => SshAuth::KeyFile {
                path: rec.ssh_key_path.clone().unwrap_or_default(),
            },
            Some("key_file_with_passphrase") => SshAuth::KeyFileWithPassphrase {
                path: rec.ssh_key_path.clone().unwrap_or_default(),
            },
            _ => SshAuth::Password,
        };
        Some(SshConfig {
            host: rec.ssh_host.clone().unwrap_or_default(),
            port: rec.ssh_port.unwrap_or(22),
            username: rec.ssh_user.clone().unwrap_or_default(),
            auth,
        })
    } else {
        None
    };

    let tls_mode = match rec.tls_mode.as_str() {
        "disabled" => TlsMode::Disabled,
        "required" => TlsMode::Required,
        "verify_ca" => TlsMode::VerifyCa,
        "verify_identity" => TlsMode::VerifyIdentity,
        _ => TlsMode::Preferred,
    };

    let password_mode = if rec.secret_mode == "always_ask" {
        PasswordMode::AskEveryTime
    } else {
        PasswordMode::Store
    };

    ConnectionConfig {
        id: rec.id.clone(),
        name: rec.name.clone(),
        folder_id: rec.folder_id.clone(),
        method,
        mysql: MysqlConfig {
            host: rec.host.clone(),
            port: rec.port,
            username: rec.username.clone(),
            default_schema: rec.default_schema.clone(),
        },
        ssh,
        tls: TlsConfig {
            mode: tls_mode,
            ca_path: rec.tls_ca_path.clone(),
            cert_path: rec.tls_cert_path.clone(),
            key_path: rec.tls_key_path.clone(),
        },
        row_limit: rec.row_limit,
        color_tag: rec.color.clone(),
        password_mode,
        sort_order: rec.sort_order,
    }
}

fn config_to_record(cfg: &ConnectionConfig, existing_created_at: Option<&str>) -> ConnectionRecord {
    let method = match cfg.method {
        ConnectionMethod::Tcp => "tcp",
        ConnectionMethod::TcpOverSsh => "tcp_over_ssh",
    };

    let (ssh_host, ssh_port, ssh_user, ssh_auth, ssh_key_path) = match &cfg.ssh {
        Some(ssh) if cfg.method == ConnectionMethod::TcpOverSsh => {
            let (auth_str, key_path) = match &ssh.auth {
                SshAuth::Password => ("password", None),
                SshAuth::KeyFile { path } => ("key_file", Some(path.clone())),
                SshAuth::KeyFileWithPassphrase { path } => {
                    ("key_file_with_passphrase", Some(path.clone()))
                }
            };
            (
                Some(ssh.host.clone()),
                Some(ssh.port),
                Some(ssh.username.clone()),
                Some(auth_str.to_string()),
                key_path,
            )
        }
        _ => (None, None, None, None, None),
    };

    let tls_mode = match cfg.tls.mode {
        TlsMode::Disabled => "disabled",
        TlsMode::Preferred => "preferred",
        TlsMode::Required => "required",
        TlsMode::VerifyCa => "verify_ca",
        TlsMode::VerifyIdentity => "verify_identity",
    };

    let secret_mode = match cfg.password_mode {
        PasswordMode::Store => "store",
        PasswordMode::AskEveryTime => "always_ask",
    };

    let now = now_iso();
    ConnectionRecord {
        id: cfg.id.clone(),
        folder_id: cfg.folder_id.clone(),
        name: cfg.name.trim().to_string(),
        method: method.to_string(),
        host: cfg.mysql.host.trim().to_string(),
        port: cfg.mysql.port,
        username: cfg.mysql.username.trim().to_string(),
        ssh_host,
        ssh_port,
        ssh_user,
        ssh_auth,
        ssh_key_path,
        tls_mode: tls_mode.to_string(),
        tls_ca_path: cfg.tls.ca_path.clone(),
        tls_cert_path: cfg.tls.cert_path.clone(),
        tls_key_path: cfg.tls.key_path.clone(),
        default_schema: cfg.mysql.default_schema.clone(),
        row_limit: cfg.row_limit,
        secret_ref: Some(account_key(&cfg.id, SecretKind::MysqlPassword)),
        secret_mode: secret_mode.to_string(),
        color: cfg.color_tag.clone(),
        sort_order: cfg.sort_order,
        created_at: existing_created_at.map_or_else(|| now.clone(), str::to_string),
        updated_at: now,
    }
}

fn resolve_secrets(
    state: &AppState,
    connection_id: &str,
    mode: PasswordMode,
    override_input: Option<&ConnectionSecretsInput>,
) -> Result<ConnectionSecrets, AppError> {
    let secret_mode = match mode {
        PasswordMode::Store => SecretMode::Store,
        PasswordMode::AskEveryTime => SecretMode::AlwaysAsk,
    };

    let load_one =
        |kind: SecretKind, explicit: Option<&String>| -> Result<Option<SecretString>, AppError> {
            if let Some(val) = explicit.filter(|s| !s.is_empty()) {
                return Ok(Some(SecretString::new(val.as_str())));
            }
            if connection_id.is_empty() || secret_mode == SecretMode::AlwaysAsk {
                return Ok(None);
            }
            state
                .secrets
                .get_connection_secret(connection_id, kind, secret_mode)
        };

    Ok(ConnectionSecrets {
        mysql_password: load_one(
            SecretKind::MysqlPassword,
            override_input.and_then(|s| s.mysql_password.as_ref()),
        )?,
        ssh_password: load_one(
            SecretKind::SshPassword,
            override_input.and_then(|s| s.ssh_password.as_ref()),
        )?,
        ssh_key_passphrase: load_one(
            SecretKind::SshKeyPassphrase,
            override_input.and_then(|s| s.ssh_key_passphrase.as_ref()),
        )?,
    })
}

fn persist_secrets(
    state: &AppState,
    connection_id: &str,
    mode: PasswordMode,
    input: Option<&ConnectionSecretsInput>,
) -> Result<(), AppError> {
    let secret_mode = match mode {
        PasswordMode::Store => SecretMode::Store,
        PasswordMode::AskEveryTime => SecretMode::AlwaysAsk,
    };

    if secret_mode == SecretMode::AlwaysAsk {
        state.secrets.delete_connection_secrets(connection_id)?;
        return Ok(());
    }

    if let Some(sec) = input {
        if let Some(pw) = sec.mysql_password.as_deref().filter(|s| !s.is_empty()) {
            state.secrets.set_connection_secret(
                connection_id,
                SecretKind::MysqlPassword,
                secret_mode,
                &SecretString::new(pw),
            )?;
        }
        if let Some(pw) = sec.ssh_password.as_deref().filter(|s| !s.is_empty()) {
            state.secrets.set_connection_secret(
                connection_id,
                SecretKind::SshPassword,
                secret_mode,
                &SecretString::new(pw),
            )?;
        }
        if let Some(pw) = sec.ssh_key_passphrase.as_deref().filter(|s| !s.is_empty()) {
            state.secrets.set_connection_secret(
                connection_id,
                SecretKind::SshKeyPassphrase,
                secret_mode,
                &SecretString::new(pw),
            )?;
        }
    }

    Ok(())
}

async fn load_verifier(
    state: &AppState,
    cfg: &ConnectionConfig,
) -> Result<Arc<dyn HostKeyVerifier>, AppError> {
    let known = match &cfg.ssh {
        Some(ssh) if cfg.method == ConnectionMethod::TcpOverSsh => {
            state
                .store
                .get_known_host(ssh.host.trim().to_string(), ssh.port)
                .await?
        }
        _ => None,
    };
    Ok(Arc::new(StoreHostKeyVerifier { known }))
}

/// Lists all connection folders.
#[tauri::command]
pub async fn list_folders(state: State<'_, AppState>) -> Result<Vec<FolderRecord>, AppError> {
    state.store.list_folders().await
}

/// Creates or updates a connection folder (enforcing max 5 nesting levels).
#[tauri::command]
pub async fn save_folder(
    state: State<'_, AppState>,
    mut folder: FolderRecord,
) -> Result<FolderRecord, AppError> {
    if folder.id.trim().is_empty() {
        folder.id = uuid::Uuid::new_v4().to_string();
    }
    state.store.save_folder(folder.clone()).await?;
    Ok(folder)
}

/// Deletes a folder and either promotes children to root or deletes them and their secrets.
#[tauri::command]
pub async fn delete_folder(
    state: State<'_, AppState>,
    folder_id: String,
    delete_connections: bool,
) -> Result<(), AppError> {
    let deleted_conn_ids = state
        .store
        .delete_folder_with_strategy(folder_id, delete_connections)
        .await?;
    for cid in deleted_conn_ids {
        state.secrets.delete_connection_secrets(&cid)?;
    }
    Ok(())
}

/// Moves a folder under a new parent and updates sort order.
#[tauri::command]
pub async fn move_folder(
    state: State<'_, AppState>,
    id: String,
    parent_id: Option<String>,
    sort_order: i64,
) -> Result<(), AppError> {
    state.store.move_folder(id, parent_id, sort_order).await
}

/// Lists all saved connection profiles.
#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionConfig>, AppError> {
    let records = state.store.list_connections().await?;
    Ok(records.iter().map(record_to_config).collect())
}

/// Validates and saves a connection profile along with any provided secrets.
#[tauri::command]
pub async fn save_connection(
    state: State<'_, AppState>,
    mut req: SaveConnectionRequest,
) -> Result<ConnectionConfig, AppError> {
    let is_new = req.config.id.trim().is_empty();
    if is_new {
        req.config.id = uuid::Uuid::new_v4().to_string();
    }

    let existing_list = state.store.list_connections().await?;
    let existing = existing_list.iter().find(|c| c.id == req.config.id);
    let sibling_names: Vec<String> = existing_list
        .iter()
        .filter(|c| c.id != req.config.id && c.folder_id == req.config.folder_id)
        .map(|c| c.name.clone())
        .collect();

    req.config.validate(&sibling_names)?;

    let record = config_to_record(&req.config, existing.map(|e| e.created_at.as_str()));
    state.store.upsert_connection(record).await?;
    persist_secrets(
        &state,
        &req.config.id,
        req.config.password_mode,
        req.secrets.as_ref(),
    )?;

    Ok(req.config)
}

/// Deletes a connection profile and purges all stored secrets for it.
#[tauri::command]
pub async fn delete_connection(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.delete_connection(id.clone()).await?;
    state.secrets.delete_connection_secrets(&id)?;
    Ok(())
}

/// Duplicates a connection profile (`"<name> (copy)"`), optionally copying secrets.
#[tauri::command]
pub async fn duplicate_connection(
    state: State<'_, AppState>,
    id: String,
    copy_secrets: bool,
) -> Result<ConnectionConfig, AppError> {
    let src_rec = state.store.get_connection(id.clone()).await?;
    let mut cfg = record_to_config(&src_rec);
    cfg.id = uuid::Uuid::new_v4().to_string();
    cfg.name = format!("{} (copy)", cfg.name);

    let new_rec = config_to_record(&cfg, None);
    state.store.upsert_connection(new_rec).await?;

    if copy_secrets && cfg.password_mode == PasswordMode::Store {
        for kind in [
            SecretKind::MysqlPassword,
            SecretKind::SshPassword,
            SecretKind::SshKeyPassphrase,
        ] {
            if let Some(sec) = state
                .secrets
                .get_connection_secret(&id, kind, SecretMode::Store)?
            {
                state
                    .secrets
                    .set_connection_secret(&cfg.id, kind, SecretMode::Store, &sec)?;
            }
        }
    }

    Ok(cfg)
}

/// Moves a connection into a folder (or root) and updates sort order.
#[tauri::command]
pub async fn move_connection(
    state: State<'_, AppState>,
    id: String,
    folder_id: Option<String>,
    sort_order: i64,
) -> Result<(), AppError> {
    state.store.move_connection(id, folder_id, sort_order).await
}

/// Clears all saved secrets for a connection from the keyring/vault.
#[tauri::command]
pub async fn clear_connection_secrets(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), AppError> {
    state.secrets.delete_connection_secrets(&id)
}

/// Records an SSH host key fingerprint as trusted in `known_hosts` (TOFU).
#[tauri::command]
pub async fn trust_ssh_host_key(
    state: State<'_, AppState>,
    host: String,
    port: u16,
    key_type: String,
    fingerprint: String,
) -> Result<(), AppError> {
    state
        .store
        .upsert_known_host(KnownHostRecord {
            host: host.trim().to_string(),
            port,
            key_type,
            fingerprint,
            added_at: now_iso(),
        })
        .await
}

/// Runs a cancellable step-by-step connection diagnostic test, reporting `%` progress via `on_event`.
#[tauri::command]
pub async fn test_connection(
    state: State<'_, AppState>,
    config: ConnectionConfig,
    secrets: Option<ConnectionSecretsInput>,
    on_event: Channel<qf_core::task::TaskEvent>,
) -> Result<TestReport, AppError> {
    config.validate(&[])?;
    let resolved = resolve_secrets(&state, &config.id, config.password_mode, secrets.as_ref())?;
    let verifier = load_verifier(&state, &config).await?;
    let sink = Arc::new(TauriChannelSink::new(on_event));

    let (tx, rx) = tokio::sync::oneshot::channel();
    state
        .tasks
        .spawn_task(TaskKind::Connect, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let mut cb = |pct: u8, step: &str| {
                ctx.report_progress(Some(f32::from(pct)), step, u64::from(pct), Some(100), step);
            };
            let report =
                db_test_connection(&config, &resolved, verifier, cancel, Some(&mut cb)).await;
            let _ = tx.send(report);
            Ok(())
        });

    rx.await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))
}

/// Opens a live database session (and SSH tunnel if configured) with `%` progress reporting.
#[tauri::command]
pub async fn connect_session(
    state: State<'_, AppState>,
    connection_id: String,
    secrets: Option<ConnectionSecretsInput>,
    on_event: Channel<qf_core::task::TaskEvent>,
) -> Result<SessionSummary, AppError> {
    let rec = state.store.get_connection(connection_id.clone()).await?;
    let config = record_to_config(&rec);
    let resolved = resolve_secrets(&state, &config.id, config.password_mode, secrets.as_ref())?;
    let verifier = load_verifier(&state, &config).await?;
    let sessions = state.sessions.clone();
    let sink = Arc::new(TauriChannelSink::new(on_event));

    let (tx, rx) = tokio::sync::oneshot::channel();
    state
        .tasks
        .spawn_task(TaskKind::Connect, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let mut cb = |pct: u8, step: &str| {
                ctx.report_progress(Some(f32::from(pct)), step, u64::from(pct), Some(100), step);
            };
            let res = sessions
                .connect_session(config, resolved, verifier, cancel, Some(&mut cb))
                .await;
            let _ = tx.send(res);
            Ok(())
        });

    rx.await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))?
}

/// Disconnects an active database session cleanly.
#[tauri::command]
pub async fn disconnect_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), AppError> {
    state.sessions.disconnect_session(&session_id).await
}

/// Lists all active database sessions.
#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> Result<Vec<SessionSummary>, AppError> {
    Ok(state.sessions.list_sessions().await)
}
