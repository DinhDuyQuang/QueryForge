//! Runtime `SessionManager` managing active MySQL sessions, optional shared SSH tunnels,
//! lazy per-tab connections, transaction tracking, and safe reconnect rules (`P3-T11`).

use crate::analyze::{run_explain_analysis, ExplainRequest, QueryAnalysisReport};
use crate::config::{ConnectionConfig, ConnectionMethod, ConnectionSecrets};
use crate::diagnostics::ProgressCallback;
use crate::diagram::{query_diagram_graph, DiagramGraph};
use crate::exec::{
    column_to_meta, extract_error_line, row_to_cells, sql_preview, statement_kind_label, CellValue,
    ColumnMeta, ExecOptions, ExecutionReport, QueryProgressEvent, ResultSetData, StatementResult,
    StatementStatus, WarningItem,
};
use crate::meta::{
    query_columns, query_columns_bulk, query_events, query_foreign_keys, query_indexes,
    query_routines, query_schemas, query_show_create, query_tables, query_triggers, query_views,
    run_ddl_statements, BulkColumnEntry, ColumnInfo, DdlExecReport, EventInfo, ForeignKeyInfo,
    IndexInfo, ObjectKind, RoutineInfo, SchemaInfo, TableInfo, TriggerInfo, ViewInfo,
};
use crate::meta_cache::MetaCache;
use crate::mysql::{connect_mysql, map_mysql_async_error, ServerInfo};
use crate::result_store::SourceTableMeta;
use crate::routines::{
    build_routine_invocation_sql, query_routine_metadata, RoutineArgInput, RoutineMetadata,
};
use crate::ssh::{HostKeyVerifier, SshTunnel};
use crate::users::{
    build_quick_action_sql, build_user_change_sql, query_server_privileges, query_user_accounts,
    query_user_capabilities, query_user_detail, run_user_statements, CurrentUserCapabilities,
    ServerPrivilegeInfo, UserAccountDetail, UserAccountDraft, UserAccountSummary, UserApplyReport,
    UserQuickAction, UserSqlPlan,
};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_sql::ddl::quote_ident;
use qf_sql::{apply_pagination_limit, apply_row_limit, split, SqlMode, StatementKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Lifecycle state of an active database session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SessionState {
    Connecting,
    Connected,
    Disconnected,
}

/// Public summary of a live session exposed to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SessionSummary {
    pub session_id: String,
    pub connection_id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub default_schema: Option<String>,
    pub state: SessionState,
    pub server_info: Option<ServerInfo>,
    pub via_ssh: bool,
    pub open_tx_tabs: usize,
}

struct TabConnEntry {
    conn: Conn,
    in_transaction: bool,
    auto_commit: bool,
    current_schema: Option<String>,
}

struct TabSlot {
    entry: Mutex<TabConnEntry>,
    thread_id: AtomicU32,
}

struct LiveSession {
    session_id: String,
    config: ConnectionConfig,
    secrets: ConnectionSecrets,
    tunnel: Option<SshTunnel>,
    endpoint_override: Option<(String, u16)>,
    control_conn: Mutex<Option<Conn>>,
    tab_conns: Mutex<HashMap<String, Arc<TabSlot>>>,
    default_schema: RwLock<Option<String>>,
    server_info: ServerInfo,
    state: RwLock<SessionState>,
}

/// Manages multiple concurrent database sessions.
#[derive(Clone, Default)]
pub struct SessionManager {
    sessions: Arc<RwLock<HashMap<String, Arc<LiveSession>>>>,
    meta_cache: MetaCache,
}

impl SessionManager {
    /// Creates an empty [`SessionManager`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a new database session (establishing an SSH tunnel if configured and
    /// opening the control MySQL connection) with monotonic progress updates.
    ///
    /// # Errors
    /// Returns [`AppError`] on SSH, TLS, authentication, or cancellation failure.
    pub async fn connect_session(
        &self,
        config: ConnectionConfig,
        secrets: ConnectionSecrets,
        verifier: Arc<dyn HostKeyVerifier>,
        cancel: CancellationToken,
        mut on_progress: Option<ProgressCallback<'_>>,
    ) -> Result<SessionSummary, AppError> {
        let mut report = |pct: u8, step: &str| {
            if let Some(cb) = on_progress.as_deref_mut() {
                cb(pct, step);
            }
        };

        report(5, "preparing");
        let mut tunnel: Option<SshTunnel> = None;
        let mut endpoint_override: Option<(String, u16)> = None;

        if config.method == ConnectionMethod::TcpOverSsh {
            let ssh = config.ssh.as_ref().ok_or_else(|| {
                AppError::validation(ErrorCode::ValidationRequired, "ssh", "Missing SSH config")
            })?;
            report(20, "ssh_connect");
            let tun = SshTunnel::connect(
                ssh,
                &secrets,
                config.mysql.host.trim(),
                config.mysql.port,
                verifier,
                cancel.clone(),
            )
            .await?;
            let local = tun.local_addr();
            endpoint_override = Some((local.ip().to_string(), local.port()));
            tunnel = Some(tun);
            report(50, "ssh_ready");
        } else {
            report(30, "tcp_connect");
        }

        if cancel.is_cancelled() {
            if let Some(tun) = tunnel {
                tun.close().await;
            }
            return Err(AppError::new(ErrorCode::TaskCancelled, SourceKind::Task));
        }

        report(70, "mysql_auth");
        let ep_ref = endpoint_override.as_ref().map(|(h, p)| (h.as_str(), *p));
        let (control_conn, server_info) = match connect_mysql(&config, &secrets, ep_ref, true).await
        {
            Ok(pair) => pair,
            Err(err) => {
                if let Some(tun) = tunnel {
                    tun.close().await;
                }
                return Err(err);
            }
        };

        let session_id = uuid::Uuid::new_v4().to_string();
        let default_schema = config
            .mysql
            .default_schema
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let live = Arc::new(LiveSession {
            session_id: session_id.clone(),
            config,
            secrets,
            tunnel,
            endpoint_override,
            control_conn: Mutex::new(Some(control_conn)),
            tab_conns: Mutex::new(HashMap::new()),
            default_schema: RwLock::new(default_schema),
            server_info,
            state: RwLock::new(SessionState::Connected),
        });

        self.sessions
            .write()
            .await
            .insert(session_id, Arc::clone(&live));
        report(100, "connected");
        Ok(session_summary(&live).await)
    }

    /// Lists all active sessions.
    pub async fn list_sessions(&self) -> Vec<SessionSummary> {
        let items: Vec<Arc<LiveSession>> = self.sessions.read().await.values().cloned().collect();
        let mut out = Vec::with_capacity(items.len());
        for s in items {
            out.push(session_summary(&s).await);
        }
        out
    }

    /// Returns whether any tab in `session_id` currently has an open transaction.
    ///
    /// # Errors
    /// Returns `Conn.NotFound` if session does not exist.
    pub async fn has_open_transactions(&self, session_id: &str) -> Result<bool, AppError> {
        let sess = self.get_session(session_id).await?;
        let slots: Vec<Arc<TabSlot>> = sess.tab_conns.lock().await.values().cloned().collect();
        for slot in slots {
            if let Ok(guard) = slot.entry.try_lock() {
                if guard.in_transaction {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Pings the control connection of `session_id`, marking it `Disconnected` if lost.
    ///
    /// # Errors
    /// Returns `Conn.NotFound` or `Conn.Lost`.
    pub async fn ping_session(&self, session_id: &str) -> Result<(), AppError> {
        let sess = self.get_session(session_id).await?;
        let mut guard = sess.control_conn.lock().await;
        let Some(conn) = guard.as_mut() else {
            *sess.state.write().await = SessionState::Disconnected;
            return Err(AppError::new(ErrorCode::ConnLost, SourceKind::Connection));
        };
        if let Err(err) = conn.ping().await {
            *sess.state.write().await = SessionState::Disconnected;
            return Err(map_mysql_async_error(&err));
        }
        Ok(())
    }

    /// Executes a SQL statement on a lazy per-tab connection, returning collected `Row`s.
    ///
    /// Reconnect rule (`P3-T11`):
    /// - If the tab connection was lost (`2006`/`2013`/broken pipe) and `!in_transaction`,
    ///   reconnects **once** and retries the statement.
    /// - If `in_transaction` is true when connection is lost, returns an error immediately
    ///   without silently reconnecting (so the user never loses uncommitted transaction state).
    ///
    /// # Errors
    /// Returns [`AppError`] on connection loss or SQL execution error.
    pub async fn query_on_tab(
        &self,
        session_id: &str,
        tab_id: &str,
        sql: &str,
    ) -> Result<(Vec<Row>, bool), AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = self.get_or_open_tab_slot(&sess, tab_id).await?;
        let mut entry = slot.entry.lock().await;

        let was_in_tx = entry.in_transaction;
        match run_query_and_check_tx(&mut entry.conn, sql, was_in_tx).await {
            Ok((rows, in_tx)) => {
                entry.in_transaction = in_tx;
                let cur_schema = entry
                    .current_schema
                    .clone()
                    .or_else(|| sess.default_schema.try_read().ok().and_then(|g| g.clone()));
                self.meta_cache
                    .invalidate_for_sql(session_id, sql, cur_schema.as_deref())
                    .await;
                Ok((rows, in_tx))
            }
            Err(err) if is_lost_connection_error(&err) && !was_in_tx => {
                // Safe single reconnect when not inside an active transaction
                let fresh_conn =
                    open_tab_connection(&sess, entry.current_schema.as_deref()).await?;
                slot.thread_id.store(fresh_conn.id(), Ordering::Release);
                entry.conn = fresh_conn;
                if !entry.auto_commit {
                    let _ = entry.conn.query_drop("SET autocommit = 0").await;
                }
                let (rows, in_tx) = run_query_and_check_tx(&mut entry.conn, sql, was_in_tx).await?;
                entry.in_transaction = in_tx;
                let cur_schema = entry.current_schema.clone();
                self.meta_cache
                    .invalidate_for_sql(session_id, sql, cur_schema.as_deref())
                    .await;
                Ok((rows, in_tx))
            }
            Err(err) => {
                if is_lost_connection_error(&err) {
                    entry.in_transaction = false;
                }
                Err(err)
            }
        }
    }

    /// Executes a SQL script on a dedicated per-tab connection with streaming result collection,
    /// row-limit injection, `SHOW WARNINGS`, metadata invalidation, and cooperative cancellation
    /// (`P5-T04`, `P5-T11`).
    ///
    /// # Errors
    /// Returns [`AppError`] if the session does not exist or the tab connection cannot be opened.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub async fn execute_script<F>(
        &self,
        session_id: &str,
        tab_id: &str,
        sql_text: &str,
        options: ExecOptions,
        task_id: String,
        cancel: CancellationToken,
        mut on_progress: F,
    ) -> Result<ExecutionReport, AppError>
    where
        F: FnMut(QueryProgressEvent) + Send,
    {
        let sess = self.get_session(session_id).await?;
        let slot = self.get_or_open_tab_slot(&sess, tab_id).await?;
        let mut entry = slot.entry.lock().await;

        if let Some(ac) = options.auto_commit {
            if ac != entry.auto_commit {
                let sql_ac = if ac {
                    "SET autocommit = 1"
                } else {
                    "SET autocommit = 0"
                };
                if let Err(err) = entry.conn.query_drop(sql_ac).await {
                    let mapped = map_mysql_async_error(&err);
                    if is_lost_connection_error(&mapped) && !entry.in_transaction {
                        let fresh =
                            open_tab_connection(&sess, entry.current_schema.as_deref()).await?;
                        slot.thread_id.store(fresh.id(), Ordering::Release);
                        entry.conn = fresh;
                        entry
                            .conn
                            .query_drop(sql_ac)
                            .await
                            .map_err(|e| map_mysql_async_error(&e))?;
                    } else {
                        return Err(mapped);
                    }
                }
                entry.auto_commit = ac;
            }
        }

        let mode = SqlMode::default();
        let stmts: Vec<(String, StatementKind)> = split(sql_text, mode)
            .into_iter()
            .map(|s| (s.text.to_string(), s.kind))
            .collect();
        let total_statements = stmts.len();
        let batch_start = Instant::now();

        let mut results = Vec::with_capacity(total_statements);
        let mut completed_count = 0usize;
        let mut failed_count = 0usize;
        let mut batch_cancelled = false;
        let mut stop_remaining = false;

        for (index, (stmt_sql, kind)) in stmts.into_iter().enumerate() {
            if stop_remaining || cancel.is_cancelled() {
                batch_cancelled = batch_cancelled || cancel.is_cancelled();
                results.push(StatementResult {
                    index,
                    sql_preview: sql_preview(&stmt_sql),
                    kind: statement_kind_label(kind).to_string(),
                    status: StatementStatus::Skipped,
                    duration_ms: 0,
                    fetch_ms: 0,
                    rows_affected: 0,
                    last_insert_id: 0,
                    warnings_count: 0,
                    warnings: Vec::new(),
                    result_sets: Vec::new(),
                    error_message: None,
                    error_code: None,
                    error_line: None,
                    in_transaction: entry.in_transaction,
                    cancel_notice: None,
                });
                continue;
            }

            let pct = (index * 100)
                .checked_div(total_statements)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            on_progress(QueryProgressEvent {
                task_id: task_id.clone(),
                tab_id: tab_id.to_string(),
                current_index: index,
                total_statements,
                percent: pct,
                phase: "executing".to_string(),
                rows_fetched: 0,
                elapsed_ms: u64::try_from(batch_start.elapsed().as_millis()).unwrap_or(u64::MAX),
            });

            let limit_outcome = if kind == StatementKind::Select && options.row_limit > 0 {
                apply_row_limit(&stmt_sql, options.row_limit, mode)
            } else {
                qf_sql::RowLimitOutcome {
                    sql: stmt_sql.clone(),
                    applied: false,
                    warning: None,
                }
            };
            let effective_sql = limit_outcome.sql;
            let applied_limit = if limit_outcome.applied {
                Some(options.row_limit)
            } else {
                None
            };

            let stmt_start = Instant::now();
            let cur_in_tx = entry.in_transaction;
            let mut outcome = run_single_statement(
                &mut entry.conn,
                &effective_sql,
                kind,
                applied_limit,
                cur_in_tx,
                &cancel,
                &task_id,
                tab_id,
                index,
                total_statements,
                batch_start,
                &mut on_progress,
            )
            .await;

            // Safe single reconnect if connection dropped before any transaction was open
            if let Err(ref err) = outcome {
                if is_lost_connection_error(err) && !cur_in_tx && !cancel.is_cancelled() {
                    if let Ok(fresh) =
                        open_tab_connection(&sess, entry.current_schema.as_deref()).await
                    {
                        slot.thread_id.store(fresh.id(), Ordering::Release);
                        entry.conn = fresh;
                        if !entry.auto_commit {
                            let _ = entry.conn.query_drop("SET autocommit = 0").await;
                        }
                        outcome = run_single_statement(
                            &mut entry.conn,
                            &effective_sql,
                            kind,
                            applied_limit,
                            cur_in_tx,
                            &cancel,
                            &task_id,
                            tab_id,
                            index,
                            total_statements,
                            batch_start,
                            &mut on_progress,
                        )
                        .await;
                    }
                }
            }

            let duration_ms = u64::try_from(stmt_start.elapsed().as_millis()).unwrap_or(u64::MAX);

            match outcome {
                Ok(mut stmt_res) => {
                    stmt_res.index = index;
                    stmt_res.sql_preview = sql_preview(&stmt_sql);
                    stmt_res.duration_ms = duration_ms;

                    if stmt_res.status == StatementStatus::Cancelled {
                        batch_cancelled = true;
                        stop_remaining = true;
                        stmt_res.cancel_notice = build_cancel_notice(kind, entry.in_transaction);
                        // If the socket was aborted without a clean MySQL 1317 packet, reopen clean conn
                        if entry.conn.ping().await.is_err() {
                            if let Ok(fresh) =
                                open_tab_connection(&sess, entry.current_schema.as_deref()).await
                            {
                                slot.thread_id.store(fresh.id(), Ordering::Release);
                                entry.conn = fresh;
                                entry.in_transaction = false;
                            }
                        }
                    } else {
                        completed_count += 1;
                        entry.in_transaction = compute_tx_state(&stmt_sql, entry.in_transaction);
                        if !entry.auto_commit
                            && matches!(
                                kind,
                                StatementKind::Insert
                                    | StatementKind::Update
                                    | StatementKind::Delete
                                    | StatementKind::Replace
                            )
                        {
                            entry.in_transaction = true;
                        }
                        stmt_res.in_transaction = entry.in_transaction;

                        if kind == StatementKind::Use {
                            if let Some(new_schema) = parse_use_schema(&stmt_sql) {
                                entry.current_schema = Some(new_schema.clone());
                                *sess.default_schema.write().await = Some(new_schema);
                            }
                        }

                        let cur_schema = entry.current_schema.clone().or_else(|| {
                            sess.default_schema.try_read().ok().and_then(|g| g.clone())
                        });
                        self.meta_cache
                            .invalidate_for_sql(session_id, &stmt_sql, cur_schema.as_deref())
                            .await;
                    }
                    results.push(stmt_res);
                }
                Err(err) => {
                    let errno = app_error_mysql_code(&err);
                    let is_interrupted = err.code == ErrorCode::SqlInterrupted
                        || errno == Some(1317)
                        || (cancel.is_cancelled() && is_lost_connection_error(&err));
                    if is_interrupted {
                        batch_cancelled = true;
                        stop_remaining = true;
                        // Reopen clean connection if socket was dropped during cancel
                        if entry.conn.ping().await.is_err() {
                            if let Ok(fresh) =
                                open_tab_connection(&sess, entry.current_schema.as_deref()).await
                            {
                                slot.thread_id.store(fresh.id(), Ordering::Release);
                                entry.conn = fresh;
                                entry.in_transaction = false;
                            }
                        }
                        results.push(StatementResult {
                            index,
                            sql_preview: sql_preview(&stmt_sql),
                            kind: statement_kind_label(kind).to_string(),
                            status: StatementStatus::Cancelled,
                            duration_ms,
                            fetch_ms: 0,
                            rows_affected: 0,
                            last_insert_id: 0,
                            warnings_count: 0,
                            warnings: Vec::new(),
                            result_sets: Vec::new(),
                            error_message: Some(err.to_string()),
                            error_code: errno,
                            error_line: None,
                            in_transaction: entry.in_transaction,
                            cancel_notice: build_cancel_notice(kind, entry.in_transaction),
                        });
                    } else {
                        failed_count += 1;
                        if is_lost_connection_error(&err) {
                            entry.in_transaction = false;
                        }
                        let msg = err.detail.clone().unwrap_or_else(|| err.to_string());
                        let err_line = extract_error_line(&msg);
                        results.push(StatementResult {
                            index,
                            sql_preview: sql_preview(&stmt_sql),
                            kind: statement_kind_label(kind).to_string(),
                            status: StatementStatus::Failed,
                            duration_ms,
                            fetch_ms: 0,
                            rows_affected: 0,
                            last_insert_id: 0,
                            warnings_count: 0,
                            warnings: Vec::new(),
                            result_sets: Vec::new(),
                            error_message: Some(msg),
                            error_code: errno,
                            error_line: err_line,
                            in_transaction: entry.in_transaction,
                            cancel_notice: None,
                        });
                        if options.stop_on_error {
                            stop_remaining = true;
                        }
                    }
                }
            }
        }

        on_progress(QueryProgressEvent {
            task_id: task_id.clone(),
            tab_id: tab_id.to_string(),
            current_index: total_statements,
            total_statements,
            percent: 100,
            phase: if batch_cancelled {
                "cancelled".to_string()
            } else {
                "done".to_string()
            },
            rows_fetched: results
                .iter()
                .flat_map(|r| r.result_sets.iter())
                .map(|rs| rs.total_rows_fetched)
                .sum(),
            elapsed_ms: u64::try_from(batch_start.elapsed().as_millis()).unwrap_or(u64::MAX),
        });

        Ok(ExecutionReport {
            task_id,
            tab_id: tab_id.to_string(),
            statements: results,
            total_duration_ms: u64::try_from(batch_start.elapsed().as_millis()).unwrap_or(u64::MAX),
            completed_count,
            failed_count,
            cancelled: batch_cancelled,
            in_transaction: entry.in_transaction,
            active_schema: entry.current_schema.clone(),
        })
    }

    /// Sends `KILL QUERY <thread_id>` on the session's control connection (`P5-T11`).
    /// Never uses `KILL CONNECTION` so the tab connection stays alive when possible.
    ///
    /// # Errors
    /// Returns `Conn.NotFound` if session does not exist.
    pub async fn kill_tab_query(&self, session_id: &str, tab_id: &str) -> Result<bool, AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = sess.tab_conns.lock().await.get(tab_id).cloned();
        let Some(slot) = slot else {
            return Ok(false);
        };
        let thread_id = slot.thread_id.load(Ordering::Acquire);
        if thread_id == 0 {
            return Ok(false);
        }

        let mut ctrl = sess.control_conn.lock().await;
        let Some(conn) = ctrl.as_mut() else {
            return Ok(false);
        };
        let sql = format!("KILL QUERY {thread_id}");
        match conn.query_drop(sql.as_str()).await {
            Ok(()) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    /// Sets `autocommit` on a tab's connection.
    ///
    /// # Errors
    /// Returns [`AppError`] on session or MySQL error.
    pub async fn set_tab_autocommit(
        &self,
        session_id: &str,
        tab_id: &str,
        enabled: bool,
    ) -> Result<bool, AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = self.get_or_open_tab_slot(&sess, tab_id).await?;
        let mut entry = slot.entry.lock().await;
        let sql = if enabled {
            "SET autocommit = 1"
        } else {
            "SET autocommit = 0"
        };
        entry
            .conn
            .query_drop(sql)
            .await
            .map_err(|e| map_mysql_async_error(&e))?;
        entry.auto_commit = enabled;
        if enabled {
            entry.in_transaction = false;
        }
        Ok(entry.auto_commit)
    }

    /// Commits any open transaction on `tab_id`.
    ///
    /// # Errors
    /// Returns [`AppError`] on session or MySQL error.
    pub async fn commit_tab(&self, session_id: &str, tab_id: &str) -> Result<(), AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = sess.tab_conns.lock().await.get(tab_id).cloned();
        if let Some(slot) = slot {
            let mut entry = slot.entry.lock().await;
            entry
                .conn
                .query_drop("COMMIT")
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
            entry.in_transaction = false;
        }
        Ok(())
    }

    /// Rolls back any open transaction on `tab_id`.
    ///
    /// # Errors
    /// Returns [`AppError`] on session or MySQL error.
    pub async fn rollback_tab(&self, session_id: &str, tab_id: &str) -> Result<(), AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = sess.tab_conns.lock().await.get(tab_id).cloned();
        if let Some(slot) = slot {
            let mut entry = slot.entry.lock().await;
            entry
                .conn
                .query_drop("ROLLBACK")
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
            entry.in_transaction = false;
        }
        Ok(())
    }

    /// Returns `(in_transaction, auto_commit)` for `tab_id`.
    ///
    /// # Errors
    /// Returns `Conn.NotFound` if session does not exist.
    pub async fn tab_tx_status(
        &self,
        session_id: &str,
        tab_id: &str,
    ) -> Result<(bool, bool), AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = sess.tab_conns.lock().await.get(tab_id).cloned();
        let Some(slot) = slot else {
            return Ok((false, true));
        };
        let entry = slot.entry.lock().await;
        Ok((entry.in_transaction, entry.auto_commit))
    }

    async fn get_or_open_tab_slot(
        &self,
        sess: &Arc<LiveSession>,
        tab_id: &str,
    ) -> Result<Arc<TabSlot>, AppError> {
        if let Some(existing) = sess.tab_conns.lock().await.get(tab_id).cloned() {
            return Ok(existing);
        }
        let default_schema = sess.default_schema.read().await.clone();
        let conn = open_tab_connection(sess, default_schema.as_deref()).await?;
        let thread_id = conn.id();
        let slot = Arc::new(TabSlot {
            entry: Mutex::new(TabConnEntry {
                conn,
                in_transaction: false,
                auto_commit: true,
                current_schema: default_schema,
            }),
            thread_id: AtomicU32::new(thread_id),
        });
        let mut map = sess.tab_conns.lock().await;
        let entry = map
            .entry(tab_id.to_string())
            .or_insert_with(|| Arc::clone(&slot));
        Ok(Arc::clone(entry))
    }

    /// Closes a single tab connection (rolling back any open transaction first if possible).
    ///
    /// # Errors
    /// Returns `Conn.NotFound` if session does not exist.
    pub async fn close_tab(&self, session_id: &str, tab_id: &str) -> Result<(), AppError> {
        let sess = self.get_session(session_id).await?;
        let removed = sess.tab_conns.lock().await.remove(tab_id);
        if let Some(slot) = removed {
            {
                let mut entry = slot.entry.lock().await;
                if entry.in_transaction {
                    let _ = entry.conn.query_drop("ROLLBACK").await;
                }
            }
            if let Ok(slot) = Arc::try_unwrap(slot) {
                let _ = slot.entry.into_inner().conn.disconnect().await;
            }
        }
        Ok(())
    }

    /// Disconnects a session cleanly: rolls back open tab transactions, closes all tab connections,
    /// closes the control connection, and shuts down any SSH tunnel.
    ///
    /// # Errors
    /// Returns `Conn.NotFound` if `session_id` is unknown.
    pub async fn disconnect_session(&self, session_id: &str) -> Result<(), AppError> {
        let removed = self.sessions.write().await.remove(session_id);
        let Some(sess) = removed else {
            return Err(
                AppError::new(ErrorCode::ConnNotFound, SourceKind::Connection)
                    .with_param("session_id", session_id),
            );
        };

        *sess.state.write().await = SessionState::Disconnected;

        let drained: Vec<Arc<TabSlot>> = {
            let mut tabs = sess.tab_conns.lock().await;
            tabs.drain().map(|(_, v)| v).collect()
        };
        for slot in drained {
            {
                let mut entry = slot.entry.lock().await;
                if entry.in_transaction {
                    let _ = entry.conn.query_drop("ROLLBACK").await;
                }
            }
            if let Ok(slot) = Arc::try_unwrap(slot) {
                let _ = slot.entry.into_inner().conn.disconnect().await;
            }
        }

        if let Some(conn) = sess.control_conn.lock().await.take() {
            let _ = conn.disconnect().await;
        }

        self.meta_cache.invalidate_session(session_id).await;

        if let Ok(live) = Arc::try_unwrap(sess) {
            if let Some(tun) = live.tunnel {
                tun.close().await;
            }
        }

        Ok(())
    }

    /// Sets the session's default schema, executing `USE \`schema\`` on the control connection
    /// and all open tab connections (`P4-T05`).
    ///
    /// # Errors
    /// Returns [`AppError`] on missing session or invalid/nonexistent schema.
    pub async fn set_default_schema(&self, session_id: &str, schema: &str) -> Result<(), AppError> {
        let sess = self.get_session(session_id).await?;
        let use_sql = format!("USE {}", quote_ident(schema));

        {
            let mut ctrl = sess.control_conn.lock().await;
            let conn = ctrl
                .as_mut()
                .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
            conn.query_drop(use_sql.as_str())
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
        }

        let slots: Vec<Arc<TabSlot>> = sess.tab_conns.lock().await.values().cloned().collect();
        for slot in slots {
            if let Ok(mut entry) = slot.entry.try_lock() {
                entry
                    .conn
                    .query_drop(use_sql.as_str())
                    .await
                    .map_err(|e| map_mysql_async_error(&e))?;
                entry.current_schema = Some(schema.to_string());
            }
        }

        *sess.default_schema.write().await = Some(schema.to_string());
        Ok(())
    }

    /// Lists schemas (cached per session).
    pub async fn list_schemas(
        &self,
        session_id: &str,
        include_system: bool,
    ) -> Result<Vec<SchemaInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_schemas(session_id).await {
            return Ok(cached
                .into_iter()
                .filter(|s| include_system || !s.is_system)
                .collect());
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let all = query_schemas(conn, true).await?;
        self.meta_cache.set_schemas(session_id, all.clone()).await;
        Ok(all
            .into_iter()
            .filter(|s| include_system || !s.is_system)
            .collect())
    }

    /// Lists base tables in `schema` (cached).
    pub async fn list_tables(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<TableInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_tables(session_id, schema).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_tables(conn, schema).await?;
        self.meta_cache
            .set_tables(session_id, schema, data.clone())
            .await;
        Ok(data)
    }

    /// Lists views in `schema` (cached).
    pub async fn list_views(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<ViewInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_views(session_id, schema).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_views(conn, schema).await?;
        self.meta_cache
            .set_views(session_id, schema, data.clone())
            .await;
        Ok(data)
    }

    /// Lists stored procedures and functions in `schema` (cached).
    pub async fn list_routines(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<RoutineInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_routines(session_id, schema).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_routines(conn, schema).await?;
        self.meta_cache
            .set_routines(session_id, schema, data.clone())
            .await;
        Ok(data)
    }

    /// Lists triggers in `schema` (cached).
    pub async fn list_triggers(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<TriggerInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_triggers(session_id, schema).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_triggers(conn, schema, None).await?;
        self.meta_cache
            .set_triggers(session_id, schema, data.clone())
            .await;
        Ok(data)
    }

    /// Lists scheduled events in `schema` (cached).
    pub async fn list_events(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<EventInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_events(session_id, schema).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_events(conn, schema).await?;
        self.meta_cache
            .set_events(session_id, schema, data.clone())
            .await;
        Ok(data)
    }

    /// Lists columns of `schema.table` (cached).
    pub async fn list_columns(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Result<Vec<ColumnInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_columns(session_id, schema, table).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_columns(conn, schema, table).await?;
        self.meta_cache
            .set_columns(session_id, schema, table, data.clone())
            .await;
        Ok(data)
    }

    /// Lists indexes of `schema.table` (cached).
    pub async fn list_indexes(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Result<Vec<IndexInfo>, AppError> {
        if let Some(cached) = self.meta_cache.get_indexes(session_id, schema, table).await {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_indexes(conn, schema, table).await?;
        self.meta_cache
            .set_indexes(session_id, schema, table, data.clone())
            .await;
        Ok(data)
    }

    /// Lists foreign keys of `schema.table` (cached).
    pub async fn list_foreign_keys(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Result<Vec<ForeignKeyInfo>, AppError> {
        if let Some(cached) = self
            .meta_cache
            .get_foreign_keys(session_id, schema, table)
            .await
        {
            return Ok(cached);
        }
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let data = query_foreign_keys(conn, schema, table).await?;
        self.meta_cache
            .set_foreign_keys(session_id, schema, table, data.clone())
            .await;
        Ok(data)
    }

    /// Bulk-fetches all columns of `schema` for autocomplete.
    pub async fn list_columns_bulk(
        &self,
        session_id: &str,
        schema: &str,
    ) -> Result<Vec<BulkColumnEntry>, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_columns_bulk(conn, schema).await
    }

    /// Runs `SHOW CREATE` for the specified object.
    pub async fn get_create_ddl(
        &self,
        session_id: &str,
        kind: ObjectKind,
        schema: &str,
        name: &str,
    ) -> Result<String, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_show_create(conn, kind, schema, name).await
    }

    /// Invalidates cached metadata at session, schema, or table granularity.
    pub async fn refresh_meta(&self, session_id: &str, schema: Option<&str>, table: Option<&str>) {
        match (schema, table) {
            (Some(s), Some(t)) => self.meta_cache.invalidate_table(session_id, s, t).await,
            (Some(s), None) => self.meta_cache.invalidate_schema(session_id, s).await,
            _ => self.meta_cache.invalidate_session(session_id).await,
        }
    }

    /// Executes DDL statements sequentially on the control connection and invalidates
    /// affected metadata cache entries.
    ///
    /// # Errors
    /// Returns [`AppError`] if the session or control connection is unavailable.
    pub async fn execute_ddl_script(
        &self,
        session_id: &str,
        schema: Option<&str>,
        statements: &[String],
    ) -> Result<DdlExecReport, AppError> {
        let sess = self.get_session(session_id).await?;
        let report = {
            let mut ctrl = sess.control_conn.lock().await;
            let conn = ctrl
                .as_mut()
                .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
            run_ddl_statements(conn, statements).await
        };
        if let Some(s) = schema {
            self.meta_cache.invalidate_schema(session_id, s).await;
        } else {
            self.meta_cache.invalidate_session(session_id).await;
        }
        Ok(report)
    }

    /// Inspects `columns` and `sql` to determine if a result set comes from a single table with
    /// an included PRIMARY KEY or UNIQUE NOT NULL key (`P6-T09`).
    pub async fn detect_source_table(
        &self,
        session_id: &str,
        columns: &[ColumnMeta],
        sql: &str,
    ) -> Option<SourceTableMeta> {
        if columns.is_empty() {
            return None;
        }
        let first_schema = columns[0].schema.trim();
        let first_table = columns[0].org_table.trim();
        if first_schema.is_empty() || first_table.is_empty() {
            return Some(SourceTableMeta {
                schema: String::new(),
                table: String::new(),
                key_columns: Vec::new(),
                editable: false,
                read_only_reason: Some(
                    "Query contains computed expressions or no base table".into(),
                ),
            });
        }

        let single_table = columns
            .iter()
            .all(|c| c.schema.trim() == first_schema && c.org_table.trim() == first_table);
        if !single_table {
            return Some(SourceTableMeta {
                schema: first_schema.to_string(),
                table: first_table.to_string(),
                key_columns: Vec::new(),
                editable: false,
                read_only_reason: Some("Query joins multiple tables".into()),
            });
        }

        let upper = sql.to_ascii_uppercase();
        if upper.contains(" GROUP BY ") || upper.contains(" DISTINCT ") || upper.contains(" UNION ")
        {
            return Some(SourceTableMeta {
                schema: first_schema.to_string(),
                table: first_table.to_string(),
                key_columns: Vec::new(),
                editable: false,
                read_only_reason: Some("Query uses DISTINCT, GROUP BY, or UNION".into()),
            });
        }

        let indexes = self
            .list_indexes(session_id, first_schema, first_table)
            .await
            .ok()?;
        let col_meta_list = self
            .list_columns(session_id, first_schema, first_table)
            .await
            .ok()?;

        // Prefer PRIMARY KEY, otherwise first UNIQUE index where all columns are NOT NULL
        let pk_cols: Vec<String> = indexes
            .iter()
            .find(|idx| idx.name == "PRIMARY")
            .map(|idx| idx.columns.iter().map(|c| c.column.clone()).collect())
            .unwrap_or_default();

        let key_cols = if !pk_cols.is_empty() {
            pk_cols
        } else {
            indexes
                .iter()
                .filter(|idx| !idx.non_unique)
                .find_map(|idx| {
                    let cols: Vec<String> = idx.columns.iter().map(|c| c.column.clone()).collect();
                    let all_not_null = !cols.is_empty()
                        && cols.iter().all(|cname| {
                            col_meta_list
                                .iter()
                                .any(|cm| cm.name == *cname && !cm.nullable)
                        });
                    all_not_null.then_some(cols)
                })
                .unwrap_or_default()
        };

        if key_cols.is_empty() {
            return Some(SourceTableMeta {
                schema: first_schema.to_string(),
                table: first_table.to_string(),
                key_columns: Vec::new(),
                editable: false,
                read_only_reason: Some("Table has no PRIMARY KEY or UNIQUE NOT NULL key".into()),
            });
        }

        let all_keys_selected = key_cols
            .iter()
            .all(|k| columns.iter().any(|c| c.org_name == *k || c.name == *k));

        Some(SourceTableMeta {
            schema: first_schema.to_string(),
            table: first_table.to_string(),
            key_columns: key_cols,
            editable: all_keys_selected,
            read_only_reason: if all_keys_selected {
                None
            } else {
                Some("Key column(s) omitted from SELECT list".into())
            },
        })
    }

    /// Runs `SELECT COUNT(*) FROM (<sql_no_limit>) AS qf_c` on the control connection with
    /// `MAX_EXECUTION_TIME` timeout (`P6-T06`). Returns `Ok(None)` if timed out.
    ///
    /// # Errors
    /// Returns [`AppError`] on session loss or SQL failure other than timeout.
    pub async fn count_query_total(
        &self,
        session_id: &str,
        original_sql: &str,
        timeout_secs: u64,
    ) -> Result<Option<u64>, AppError> {
        let sess = self.get_session(session_id).await?;
        let trimmed = original_sql.trim().trim_end_matches(';').trim();
        let timeout_ms = timeout_secs.max(1).saturating_mul(1000);
        let hint = if sess.server_info.is_mariadb {
            String::new()
        } else {
            format!("/*+ MAX_EXECUTION_TIME({timeout_ms}) */ ")
        };
        let count_sql = format!("SELECT {hint}COUNT(*) FROM ({trimmed}) AS `qf_c`");

        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let fut = conn.query_first::<u64, _>(count_sql.as_str());
        match tokio::time::timeout(std::time::Duration::from_secs(timeout_secs.max(1)), fut).await {
            Ok(Ok(cnt)) => Ok(cnt),
            Ok(Err(err)) => {
                let mapped = map_mysql_async_error(&err);
                if app_error_mysql_code(&mapped) == Some(3024)
                    || mapped.code == ErrorCode::SqlInterrupted
                {
                    Ok(None)
                } else {
                    Err(mapped)
                }
            }
            Err(_) => Ok(None),
        }
    }

    /// Fetches a specific page of a `SELECT` query using `LIMIT offset, limit` (`P6-T06`).
    ///
    /// # Errors
    /// Returns [`AppError`] on execution failure.
    #[allow(clippy::too_many_arguments)]
    pub async fn fetch_result_page(
        &self,
        session_id: &str,
        tab_id: &str,
        original_sql: &str,
        offset: u64,
        limit: u32,
        task_id: String,
        cancel: CancellationToken,
    ) -> Result<ExecutionReport, AppError> {
        let paged_sql = apply_pagination_limit(original_sql, offset, limit, SqlMode::default());
        self.execute_script(
            session_id,
            tab_id,
            &paged_sql,
            ExecOptions {
                row_limit: 0,
                stop_on_error: true,
                auto_commit: None,
            },
            task_id,
            cancel,
            |_| {},
        )
        .await
    }

    /// Applies inline grid DML edits (`UPDATE`/`INSERT`/`DELETE`) inside a single transaction,
    /// rolling back on error or if any `UPDATE`/`DELETE` affects != 1 row (`P6-T09`).
    ///
    /// # Errors
    /// Returns [`AppError`] on SQL error or concurrency conflict.
    pub async fn apply_result_edits(
        &self,
        session_id: &str,
        tab_id: &str,
        statements: &[String],
    ) -> Result<usize, AppError> {
        if statements.is_empty() {
            return Ok(0);
        }
        let sess = self.get_session(session_id).await?;
        let slot = self.get_or_open_tab_slot(&sess, tab_id).await?;
        let mut entry = slot.entry.lock().await;

        let started_tx = !entry.in_transaction;
        if started_tx {
            entry
                .conn
                .query_drop("START TRANSACTION")
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
        }

        let mut applied = 0usize;
        for stmt in statements {
            if let Err(err) = entry.conn.query_drop(stmt.as_str()).await {
                if started_tx {
                    let _ = entry.conn.query_drop("ROLLBACK").await;
                }
                return Err(map_mysql_async_error(&err));
            }
            let is_update_or_del = stmt.starts_with("UPDATE ") || stmt.starts_with("DELETE ");
            if is_update_or_del && entry.conn.affected_rows() != 1 {
                if started_tx {
                    let _ = entry.conn.query_drop("ROLLBACK").await;
                }
                return Err(AppError::validation(
                    ErrorCode::ValidationFailed,
                    "rows_affected",
                    format!(
                        "Row conflict: expected 1 affected row, got {}",
                        entry.conn.affected_rows()
                    ),
                ));
            }
            applied += 1;
        }

        if started_tx {
            entry
                .conn
                .query_drop("COMMIT")
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
        }
        Ok(applied)
    }

    /// Reads stored procedure / function parameter metadata (`P7-T01`, `P7-T02`).
    ///
    /// # Errors
    /// Returns [`AppError`] on session or metadata query failure.
    pub async fn get_routine_metadata(
        &self,
        session_id: &str,
        schema: &str,
        name: &str,
        routine_type: &str,
    ) -> Result<RoutineMetadata, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_routine_metadata(conn, schema, name, routine_type).await
    }

    /// Executes a stored procedure or function with typed arguments (`P7-T04`).
    ///
    /// # Errors
    /// Returns [`AppError`] on execution failure.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_routine<F>(
        &self,
        session_id: &str,
        tab_id: &str,
        schema: &str,
        name: &str,
        routine_type: &str,
        args: &[RoutineArgInput],
        task_id: String,
        cancel: CancellationToken,
        on_progress: F,
    ) -> Result<ExecutionReport, AppError>
    where
        F: FnMut(QueryProgressEvent) + Send,
    {
        let script = build_routine_invocation_sql(schema, name, routine_type, args);
        self.execute_script(
            session_id,
            tab_id,
            &script,
            ExecOptions {
                row_limit: 0,
                stop_on_error: true,
                auto_commit: None,
            },
            task_id,
            cancel,
            on_progress,
        )
        .await
    }

    /// Runs `EXPLAIN` / `EXPLAIN ANALYZE` + offline bottleneck rule engine + stats (`P10-T01`..`P10-T05`).
    pub async fn explain_query(
        &self,
        session_id: &str,
        req: &ExplainRequest,
    ) -> Result<QueryAnalysisReport, AppError> {
        let sess = self.get_session(session_id).await?;
        let slot = self.get_or_open_tab_slot(&sess, &req.tab_id).await?;
        let mut entry = slot.entry.lock().await;
        let cur_schema = entry.current_schema.clone();
        run_explain_analysis(
            &mut entry.conn,
            &sess.server_info,
            cur_schema.as_deref(),
            req,
        )
        .await
    }

    /// Reverse-engineers tables, columns & FKs for Database Diagram (`P11-T01`).
    pub async fn diagram_load_graph(
        &self,
        session_id: &str,
        schemas: &[String],
    ) -> Result<DiagramGraph, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_diagram_graph(conn, schemas).await
    }

    /// Opens a dedicated standalone MySQL connection for background import/export jobs,
    /// reusing the session's active SSH tunnel and TLS configuration (`P8-T01`).
    ///
    /// # Errors
    /// Returns [`AppError`] on missing session or connection failure.
    pub async fn open_job_connection(
        &self,
        session_id: &str,
        schema: Option<&str>,
    ) -> Result<Conn, AppError> {
        let sess = self.get_session(session_id).await?;
        open_tab_connection(&sess, schema).await
    }

    /// Detects current user's account-management capabilities (`P9-T01`).
    pub async fn users_get_capabilities(
        &self,
        session_id: &str,
    ) -> Result<CurrentUserCapabilities, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_user_capabilities(conn, &sess.server_info).await
    }

    /// Lists static and dynamic privileges supported by the server (`P9-T05`).
    pub async fn users_list_privileges(
        &self,
        session_id: &str,
    ) -> Result<Vec<ServerPrivilegeInfo>, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_server_privileges(conn).await
    }

    /// Lists accounts & roles from `mysql.user` (`P9-T01`, `P9-T02`).
    pub async fn users_list_accounts(
        &self,
        session_id: &str,
    ) -> Result<Vec<UserAccountSummary>, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_user_accounts(conn, &sess.server_info).await
    }

    /// Loads full account details and parsed `SHOW GRANTS` (`P9-T01`..`P9-T07`).
    pub async fn users_get_detail(
        &self,
        session_id: &str,
        user: &str,
        host: &str,
    ) -> Result<UserAccountDetail, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        query_user_detail(conn, &sess.server_info, user, host).await
    }

    /// Generates redacted SQL preview for user/privilege changes (`P9-T08`).
    pub async fn users_preview_changes(
        &self,
        session_id: &str,
        draft: &UserAccountDraft,
    ) -> Result<UserSqlPlan, AppError> {
        let sess = self.get_session(session_id).await?;
        let caps = {
            let mut ctrl = sess.control_conn.lock().await;
            let conn = ctrl
                .as_mut()
                .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
            query_user_capabilities(conn, &sess.server_info).await?
        };
        let original = if !draft.is_new {
            let u = draft.original_user.as_deref().unwrap_or(&draft.user);
            let h = draft.original_host.as_deref().unwrap_or(&draft.host);
            let mut ctrl = sess.control_conn.lock().await;
            let conn = ctrl
                .as_mut()
                .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
            Some(query_user_detail(conn, &sess.server_info, u, h).await?)
        } else {
            None
        };
        let (_, redacted, warnings) =
            build_user_change_sql(original.as_ref(), draft, caps.supports_roles);
        Ok(UserSqlPlan {
            statements: redacted,
            warnings,
        })
    }

    /// Applies user/privilege changes sequentially with password redaction (`P9-T08`).
    pub async fn users_apply_changes(
        &self,
        session_id: &str,
        draft: &UserAccountDraft,
    ) -> Result<UserApplyReport, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let caps = query_user_capabilities(conn, &sess.server_info).await?;
        let original = if !draft.is_new {
            let u = draft.original_user.as_deref().unwrap_or(&draft.user);
            let h = draft.original_host.as_deref().unwrap_or(&draft.host);
            Some(query_user_detail(conn, &sess.server_info, u, h).await?)
        } else {
            None
        };
        let (exec_stmts, _, _) =
            build_user_change_sql(original.as_ref(), draft, caps.supports_roles);
        Ok(run_user_statements(conn, &exec_stmts).await)
    }

    /// Previews or executes a quick account action (`Drop`, `RevokeAll`, `Lock`, `Unlock`, `ExpirePassword`).
    pub async fn users_quick_action(
        &self,
        session_id: &str,
        action: &UserQuickAction,
    ) -> Result<UserApplyReport, AppError> {
        let sess = self.get_session(session_id).await?;
        let mut ctrl = sess.control_conn.lock().await;
        let conn = ctrl
            .as_mut()
            .ok_or_else(|| AppError::new(ErrorCode::ConnLost, SourceKind::Connection))?;
        let stmts = build_quick_action_sql(action);
        Ok(run_user_statements(conn, &stmts).await)
    }

    async fn get_session(&self, session_id: &str) -> Result<Arc<LiveSession>, AppError> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(ErrorCode::ConnNotFound, SourceKind::Connection)
                    .with_param("session_id", session_id)
            })
    }
}

async fn open_tab_connection(
    sess: &LiveSession,
    schema_override: Option<&str>,
) -> Result<Conn, AppError> {
    let ep_ref = sess
        .endpoint_override
        .as_ref()
        .map(|(h, p)| (h.as_str(), *p));
    let (mut conn, _) = connect_mysql(&sess.config, &sess.secrets, ep_ref, false).await?;
    let default_schema = sess.default_schema.read().await.clone();
    let target_schema = schema_override.or(default_schema.as_deref());
    if let Some(schema) = target_schema {
        let escaped = schema.replace('`', "``");
        conn.query_drop(format!("USE `{escaped}`"))
            .await
            .map_err(|e| map_mysql_async_error(&e))?;
    }
    Ok(conn)
}

#[allow(clippy::too_many_arguments)]
async fn run_single_statement<F>(
    conn: &mut Conn,
    effective_sql: &str,
    kind: StatementKind,
    applied_limit: Option<u32>,
    in_transaction: bool,
    cancel: &CancellationToken,
    task_id: &str,
    tab_id: &str,
    stmt_index: usize,
    total_statements: usize,
    batch_start: Instant,
    on_progress: &mut F,
) -> Result<StatementResult, AppError>
where
    F: FnMut(QueryProgressEvent) + Send,
{
    let mut query_res = tokio::select! {
        res = conn.query_iter(effective_sql) => {
            res.map_err(|e| map_mysql_async_error(&e))?
        }
        () = cancel.cancelled() => {
            return Ok(StatementResult {
                index: stmt_index,
                sql_preview: String::new(),
                kind: statement_kind_label(kind).to_string(),
                status: StatementStatus::Cancelled,
                duration_ms: 0,
                fetch_ms: 0,
                rows_affected: 0,
                last_insert_id: 0,
                warnings_count: 0,
                warnings: Vec::new(),
                result_sets: Vec::new(),
                error_message: Some("Query cancelled".to_string()),
                error_code: Some(1317),
                error_line: None,
                in_transaction,
                cancel_notice: None,
            });
        }
    };

    let fetch_start = Instant::now();
    let mut result_sets = Vec::new();
    let mut total_rows_affected = 0u64;
    let mut last_insert_id = 0u64;
    let mut total_warnings = 0u16;
    let mut was_cancelled = false;
    let mut total_fetched = 0usize;

    while !query_res.is_empty() {
        let cols: Vec<ColumnMeta> = query_res.columns_ref().iter().map(column_to_meta).collect();
        let col_count = cols.len();
        let mut rows_out: Vec<Vec<CellValue>> = Vec::new();

        if col_count > 0 {
            let mut last_report = Instant::now();
            loop {
                if cancel.is_cancelled() {
                    was_cancelled = true;
                    break;
                }
                let next_row = tokio::select! {
                    r = query_res.next() => r,
                    () = cancel.cancelled() => {
                        was_cancelled = true;
                        break;
                    }
                };
                match next_row {
                    Ok(Some(row)) => {
                        rows_out.push(row_to_cells(&row, &cols));
                        total_fetched += 1;
                        if last_report.elapsed().as_millis() >= 100 {
                            last_report = Instant::now();
                            let pct = (stmt_index * 100)
                                .checked_div(total_statements)
                                .and_then(|v| u8::try_from(v).ok())
                                .unwrap_or(100);
                            on_progress(QueryProgressEvent {
                                task_id: task_id.to_string(),
                                tab_id: tab_id.to_string(),
                                current_index: stmt_index,
                                total_statements,
                                percent: pct,
                                phase: "fetching".to_string(),
                                rows_fetched: total_fetched,
                                elapsed_ms: u64::try_from(batch_start.elapsed().as_millis())
                                    .unwrap_or(u64::MAX),
                            });
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let mapped = map_mysql_async_error(&err);
                        if mapped.code == ErrorCode::SqlInterrupted
                            || app_error_errno(&mapped) == Some(1317)
                        {
                            was_cancelled = true;
                            break;
                        }
                        return Err(mapped);
                    }
                }
            }

            let fetched_len = rows_out.len();
            let truncated = applied_limit.is_some_and(|lim| fetched_len >= lim as usize);
            result_sets.push(ResultSetData {
                result_id: uuid::Uuid::new_v4().to_string(),
                columns: cols,
                rows: rows_out,
                total_rows_fetched: fetched_len,
                truncated,
                applied_limit,
            });
        } else {
            total_rows_affected = total_rows_affected.saturating_add(query_res.affected_rows());
            if let Some(lid) = query_res.last_insert_id() {
                if lid > 0 {
                    last_insert_id = lid;
                }
            }
            total_warnings = total_warnings.saturating_add(query_res.warnings());
            query_res
                .drop_result()
                .await
                .map_err(|e| map_mysql_async_error(&e))?;
            break;
        }

        total_rows_affected = total_rows_affected.saturating_add(query_res.affected_rows());
        if let Some(lid) = query_res.last_insert_id() {
            if lid > 0 {
                last_insert_id = lid;
            }
        }
        total_warnings = total_warnings.saturating_add(query_res.warnings());

        if was_cancelled {
            break;
        }
    }

    let fetch_ms = u64::try_from(fetch_start.elapsed().as_millis()).unwrap_or(u64::MAX);

    let warnings = if !was_cancelled && total_warnings > 0 {
        fetch_warnings(conn).await
    } else {
        Vec::new()
    };

    Ok(StatementResult {
        index: stmt_index,
        sql_preview: String::new(),
        kind: statement_kind_label(kind).to_string(),
        status: if was_cancelled {
            StatementStatus::Cancelled
        } else {
            StatementStatus::Success
        },
        duration_ms: 0,
        fetch_ms,
        rows_affected: total_rows_affected,
        last_insert_id,
        warnings_count: total_warnings,
        warnings,
        result_sets,
        error_message: if was_cancelled {
            Some("Query cancelled".to_string())
        } else {
            None
        },
        error_code: if was_cancelled { Some(1317) } else { None },
        error_line: None,
        in_transaction,
        cancel_notice: None,
    })
}

async fn fetch_warnings(conn: &mut Conn) -> Vec<WarningItem> {
    let Ok(rows) = conn.query::<Row, _>("SHOW WARNINGS").await else {
        return Vec::new();
    };
    rows.into_iter()
        .filter_map(|row| {
            let level: String = row.get(0)?;
            let code: u16 = row.get(1)?;
            let message: String = row.get(2)?;
            Some(WarningItem {
                level,
                code,
                message,
            })
        })
        .collect()
}

fn app_error_mysql_code(err: &AppError) -> Option<u16> {
    err.params
        .get("mysql_code")
        .and_then(|s| s.parse::<u16>().ok())
}

fn app_error_errno(err: &AppError) -> Option<u16> {
    app_error_mysql_code(err)
}

fn build_cancel_notice(kind: StatementKind, in_transaction: bool) -> Option<String> {
    if in_transaction {
        return Some(
            "Transaction is still open; statements executed earlier in this transaction are not committed."
                .to_string(),
        );
    }
    if matches!(
        kind,
        StatementKind::Alter
            | StatementKind::Create
            | StatementKind::Drop
            | StatementKind::Truncate
    ) {
        return Some(
            "DDL interrupted: InnoDB atomic DDL rolls back automatically (may take a moment); MyISAM changes cannot be rolled back."
                .to_string(),
        );
    }
    None
}

fn parse_use_schema(sql: &str) -> Option<String> {
    let rest = sql
        .trim()
        .strip_prefix("USE")
        .or_else(|| sql.trim().strip_prefix("use"))?;
    let trimmed = rest.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('`') && trimmed.ends_with('`') && trimmed.len() >= 2 {
        Some(trimmed[1..trimmed.len() - 1].replace("``", "`"))
    } else {
        Some(trimmed.to_string())
    }
}

async fn run_query_and_check_tx(
    conn: &mut Conn,
    sql: &str,
    was_in_tx: bool,
) -> Result<(Vec<Row>, bool), AppError> {
    let rows: Vec<Row> = conn
        .query(sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;
    let next_tx = compute_tx_state(sql, was_in_tx);
    Ok((rows, next_tx))
}

fn compute_tx_state(sql: &str, was_in_tx: bool) -> bool {
    let upper = sql.trim_start().to_ascii_uppercase();
    if upper.starts_with("BEGIN") || upper.starts_with("START TRANSACTION") {
        return true;
    }
    if upper.starts_with("COMMIT")
        || upper.starts_with("ROLLBACK") && !upper.starts_with("ROLLBACK TO")
        || upper.starts_with("CREATE ")
        || upper.starts_with("ALTER ")
        || upper.starts_with("DROP ")
        || upper.starts_with("TRUNCATE ")
        || upper.starts_with("RENAME ")
    {
        return false;
    }
    was_in_tx
}

const fn is_lost_connection_error(err: &AppError) -> bool {
    matches!(
        err.code,
        ErrorCode::ConnLost | ErrorCode::ConnServerGoneAway | ErrorCode::ConnRefused
    )
}

async fn session_summary(sess: &LiveSession) -> SessionSummary {
    let state = *sess.state.read().await;
    let default_schema = sess.default_schema.read().await.clone();
    let slots: Vec<Arc<TabSlot>> = sess.tab_conns.lock().await.values().cloned().collect();
    let mut open_tx_tabs = 0usize;
    for slot in slots {
        if let Ok(entry) = slot.entry.try_lock() {
            if entry.in_transaction {
                open_tx_tabs += 1;
            }
        }
    }

    SessionSummary {
        session_id: sess.session_id.clone(),
        connection_id: sess.config.id.clone(),
        name: sess.config.name.clone(),
        host: sess.config.mysql.host.clone(),
        port: sess.config.mysql.port,
        username: sess.config.mysql.username.clone(),
        default_schema,
        state,
        server_info: Some(sess.server_info.clone()),
        via_ssh: sess.config.method == ConnectionMethod::TcpOverSsh,
        open_tx_tabs,
    }
}
