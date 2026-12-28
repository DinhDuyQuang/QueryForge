//! SQL Editor execution, cancellation, transaction control, atomic `.sql` file I/O,
//! and tab/workspace persistence Tauri IPC commands (`P5-T04`, `P5-T07`, `P5-T10`, `P5-T11`, `P5-T12`).

use crate::commands::meta::MetaChangedEvent;
use crate::state::AppState;
use qf_core::task::{TaskEvent, TaskEventSink, TaskId, TaskKind};
use qf_core::{AppError, ErrorCode, SourceKind};
use qf_db::{ExecOptions, ExecutionReport, QueryProgressEvent};
use qf_store::repo::{EditorTabRecord, WorkspaceState};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};
use ts_rs::TS;
use uuid::Uuid;

struct TauriTaskSink {
    app: AppHandle,
}

impl TaskEventSink for TauriTaskSink {
    fn send(&self, event: TaskEvent) {
        let _ = self.app.emit("task-event", event);
    }
}

/// Result of reading a `.sql` file with encoding/BOM detection (`P5-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SqlFileReadResult {
    pub content: String,
    pub encoding: String,
    pub has_bom: bool,
    pub modified_ms: u64,
}

/// File modification status (`P5-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SqlFileStat {
    pub exists: bool,
    pub modified_ms: u64,
}

fn file_modified_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

fn now_iso_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{secs}")
}

/// Executes `sql_text` on `tab_id` inside `session_id`, streaming `"query-progress"` events.
#[tauri::command]
pub async fn execute_sql(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
    sql_text: String,
    options: ExecOptions,
) -> Result<ExecutionReport, AppError> {
    let sessions = state.sessions.clone();
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app: app.clone() });
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tab_id_for_task = tab_id.clone();
    let session_id_for_task = session_id.clone();
    let sql_text_for_history = sql_text.clone();
    let app_for_task = app.clone();

    let task_id: TaskId = state
        .tasks
        .spawn_task(TaskKind::Query, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let tid_str = ctx.id.0.clone();
            let mut last_emit = Instant::now() - std::time::Duration::from_millis(200);
            let mut cb = |ev: QueryProgressEvent| {
                ctx.report_progress(
                    Some(f32::from(ev.percent)),
                    &ev.phase,
                    u64::try_from(ev.rows_fetched).unwrap_or(0),
                    Some(u64::try_from(ev.total_statements).unwrap_or(0)),
                    &ev.phase,
                );
                if ev.percent == 100 || last_emit.elapsed().as_millis() >= 100 {
                    last_emit = Instant::now();
                    let _ = app_for_task.emit("query-progress", ev);
                }
            };

            let res = sessions
                .execute_script(
                    &session_id_for_task,
                    &tab_id_for_task,
                    &sql_text,
                    options,
                    tid_str,
                    cancel,
                    &mut cb,
                )
                .await;
            let _ = tx.send(res);
            Ok(())
        });

    state
        .active_tab_tasks
        .lock()
        .await
        .insert(tab_id.clone(), task_id.0.clone());

    let report = rx
        .await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))?;

    state.active_tab_tasks.lock().await.remove(&tab_id);

    if let Ok(ref rep) = report {
        crate::commands::history::record_execution_history(
            &state,
            &session_id,
            &sql_text_for_history,
            rep,
        )
        .await;
        for stmt in &rep.statements {
            for rs in &stmt.result_sets {
                let src = if stmt.kind == "SELECT" {
                    state
                        .sessions
                        .detect_source_table(&session_id, &rs.columns, &stmt.sql_preview)
                        .await
                } else {
                    None
                };
                state.results.store_result_set(rs, src).await;
            }
        }
        let has_ddl = rep
            .statements
            .iter()
            .any(|s| matches!(s.kind.as_str(), "CREATE" | "ALTER" | "DROP" | "TRUNCATE"));
        if has_ddl {
            let _ = app.emit(
                "meta-changed",
                MetaChangedEvent {
                    session_id,
                    schema: rep.active_schema.clone(),
                },
            );
        }
    }

    report
}

/// Safely cancels an in-flight query on `tab_id` using `KILL QUERY` on the control connection.
#[tauri::command]
pub async fn cancel_tab_query(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
) -> Result<bool, AppError> {
    if let Some(task_id) = state.active_tab_tasks.lock().await.get(&tab_id).cloned() {
        let _ = state.tasks.cancel(&TaskId(task_id));
    }
    state.sessions.kill_tab_query(&session_id, &tab_id).await
}

#[tauri::command]
pub async fn set_tab_autocommit(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
    enabled: bool,
) -> Result<bool, AppError> {
    state
        .sessions
        .set_tab_autocommit(&session_id, &tab_id, enabled)
        .await
}

#[tauri::command]
pub async fn commit_tab(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
) -> Result<(), AppError> {
    state.sessions.commit_tab(&session_id, &tab_id).await
}

#[tauri::command]
pub async fn rollback_tab(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
) -> Result<(), AppError> {
    state.sessions.rollback_tab(&session_id, &tab_id).await
}

#[tauri::command]
pub async fn close_tab_session(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
) -> Result<(), AppError> {
    state.sessions.close_tab(&session_id, &tab_id).await
}

#[tauri::command]
pub async fn update_connection_row_limit(
    state: State<'_, AppState>,
    connection_id: String,
    row_limit: u32,
) -> Result<(), AppError> {
    state
        .store
        .update_connection_row_limit(connection_id, row_limit)
        .await
}

/// Reads a `.sql` file from disk, detecting UTF-8 BOM and UTF-16 LE/BE BOMs (`P5-T07`).
#[tauri::command]
pub async fn read_sql_file(path: String) -> Result<SqlFileReadResult, AppError> {
    let p = Path::new(&path);
    let bytes = std::fs::read(p).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;
    let modified_ms = file_modified_ms(p);

    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let content = String::from_utf8(bytes[3..].to_vec()).map_err(|e| {
            AppError::new(ErrorCode::ValidationInvalidFormat, SourceKind::Validation)
                .with_detail(format!("Invalid UTF-8 content: {e}"))
        })?;
        return Ok(SqlFileReadResult {
            content,
            encoding: "utf-8-bom".to_string(),
            has_bom: true,
            modified_ms,
        });
    }

    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let content = String::from_utf16(&u16s).map_err(|e| {
            AppError::new(ErrorCode::ValidationInvalidFormat, SourceKind::Validation)
                .with_detail(format!("Invalid UTF-16LE content: {e}"))
        })?;
        return Ok(SqlFileReadResult {
            content,
            encoding: "utf-16le".to_string(),
            has_bom: true,
            modified_ms,
        });
    }

    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        let content = String::from_utf16(&u16s).map_err(|e| {
            AppError::new(ErrorCode::ValidationInvalidFormat, SourceKind::Validation)
                .with_detail(format!("Invalid UTF-16BE content: {e}"))
        })?;
        return Ok(SqlFileReadResult {
            content,
            encoding: "utf-16be".to_string(),
            has_bom: true,
            modified_ms,
        });
    }

    match String::from_utf8(bytes) {
        Ok(content) => Ok(SqlFileReadResult {
            content,
            encoding: "utf-8".to_string(),
            has_bom: false,
            modified_ms,
        }),
        Err(e) => {
            let content = String::from_utf8_lossy(e.as_bytes()).into_owned();
            Ok(SqlFileReadResult {
                content,
                encoding: "non-utf8-lossy".to_string(),
                has_bom: false,
                modified_ms,
            })
        }
    }
}

/// Atomically writes `content` to `path` via a temp file in the same directory + rename (`P5-T07`).
#[tauri::command]
pub async fn write_sql_file(path: String, content: String) -> Result<u64, AppError> {
    let target = Path::new(&path);
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let tmp_name = format!(".qf-tmp-{}.sql", Uuid::new_v4());
    let tmp_path = parent.join(tmp_name);

    std::fs::write(&tmp_path, content.as_bytes()).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;

    if let Err(err) = std::fs::rename(&tmp_path, target) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(err.to_string()));
    }

    Ok(file_modified_ms(target))
}

#[tauri::command]
pub async fn stat_sql_file(path: String) -> Result<SqlFileStat, AppError> {
    let p = Path::new(&path);
    if !p.exists() {
        return Ok(SqlFileStat {
            exists: false,
            modified_ms: 0,
        });
    }
    Ok(SqlFileStat {
        exists: true,
        modified_ms: file_modified_ms(p),
    })
}

#[tauri::command]
pub async fn list_editor_tabs(
    state: State<'_, AppState>,
) -> Result<Vec<EditorTabRecord>, AppError> {
    state.store.list_editor_tabs().await
}

#[tauri::command]
pub async fn save_editor_tab(
    state: State<'_, AppState>,
    tab: EditorTabRecord,
) -> Result<(), AppError> {
    state.store.upsert_editor_tab(tab).await
}

#[tauri::command]
pub async fn save_editor_tabs_batch(
    state: State<'_, AppState>,
    tabs: Vec<EditorTabRecord>,
) -> Result<(), AppError> {
    state.store.save_editor_tabs_batch(tabs).await
}

#[tauri::command]
pub async fn delete_editor_tab(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.delete_editor_tab(id).await
}

#[tauri::command]
pub async fn get_workspace_state(state: State<'_, AppState>) -> Result<WorkspaceState, AppError> {
    state.store.get_workspace_state().await
}

#[tauri::command]
pub async fn set_workspace_state(
    state: State<'_, AppState>,
    workspace: WorkspaceState,
) -> Result<(), AppError> {
    state
        .store
        .set_workspace_state(workspace, now_iso_utc())
        .await
}
