//! ResultStore, virtualized paging, server count, inline grid edits, and quick export IPC commands
//! (`P6-T01`, `P6-T05`, `P6-T06`, `P6-T09`, `P6-T11`).

use crate::state::AppState;
use qf_core::task::{TaskEvent, TaskEventSink, TaskKind};
use qf_core::{AppError, ErrorCode, SourceKind};
use qf_db::{
    ColumnMeta, ExecutionReport, QuickExportFormat, ResultEditBatch, ResultPageSlice, SortSpec,
    SourceTableMeta,
};
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

struct TauriTaskSink {
    app: AppHandle,
}

impl TaskEventSink for TauriTaskSink {
    fn send(&self, event: TaskEvent) {
        let _ = self.app.emit("task-event", event);
    }
}

#[tauri::command]
pub async fn result_get_rows(
    state: State<'_, AppState>,
    result_id: String,
    offset: usize,
    count: usize,
) -> Result<ResultPageSlice, AppError> {
    state.results.get_rows(&result_id, offset, count).await
}

#[tauri::command]
pub async fn result_sort(
    state: State<'_, AppState>,
    result_id: String,
    specs: Vec<SortSpec>,
) -> Result<(), AppError> {
    state.results.sort_result(&result_id, &specs).await
}

#[tauri::command]
pub async fn result_release(
    state: State<'_, AppState>,
    result_ids: Vec<String>,
) -> Result<(), AppError> {
    state.results.release(&result_ids).await;
    Ok(())
}

#[tauri::command]
pub async fn result_detect_source(
    state: State<'_, AppState>,
    session_id: String,
    columns: Vec<ColumnMeta>,
    sql: String,
) -> Result<Option<SourceTableMeta>, AppError> {
    Ok(state
        .sessions
        .detect_source_table(&session_id, &columns, &sql)
        .await)
}

#[tauri::command]
pub async fn result_count_total(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    original_sql: String,
    timeout_secs: u64,
) -> Result<Option<u64>, AppError> {
    let sessions = state.sessions.clone();
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app });
    let (tx, rx) = tokio::sync::oneshot::channel();

    state
        .tasks
        .spawn_task(TaskKind::Count, sink, move |ctx| async move {
            ctx.report_progress(Some(10.0), "counting", 0, None, "counting");
            let res = sessions
                .count_query_total(&session_id, &original_sql, timeout_secs)
                .await;
            let _ = tx.send(res);
            Ok(())
        });

    rx.await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))?
}

#[tauri::command]
pub async fn result_fetch_page(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
    original_sql: String,
    offset: u64,
    limit: u32,
) -> Result<ExecutionReport, AppError> {
    let sessions = state.sessions.clone();
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app });
    let (tx, rx) = tokio::sync::oneshot::channel();
    let sid = session_id.clone();
    let sql_for_source = original_sql.clone();

    state
        .tasks
        .spawn_task(TaskKind::Query, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let tid = ctx.id.0.clone();
            let res = sessions
                .fetch_result_page(&sid, &tab_id, &original_sql, offset, limit, tid, cancel)
                .await;
            let _ = tx.send(res);
            Ok(())
        });

    let report = rx
        .await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))??;

    for stmt in &report.statements {
        for rs in &stmt.result_sets {
            let src = state
                .sessions
                .detect_source_table(&session_id, &rs.columns, &sql_for_source)
                .await;
            state.results.store_result_set(rs, src).await;
        }
    }

    Ok(report)
}

#[tauri::command]
pub async fn result_generate_edit_sql(
    state: State<'_, AppState>,
    result_id: String,
    batch: ResultEditBatch,
) -> Result<Vec<String>, AppError> {
    state.results.generate_edit_dml(&result_id, &batch).await
}

#[tauri::command]
pub async fn result_apply_edits(
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
    statements: Vec<String>,
) -> Result<usize, AppError> {
    state
        .sessions
        .apply_result_edits(&session_id, &tab_id, &statements)
        .await
}

#[tauri::command]
pub async fn result_quick_export(
    state: State<'_, AppState>,
    result_id: String,
    format: QuickExportFormat,
    path: String,
    table_name: Option<String>,
) -> Result<usize, AppError> {
    state
        .results
        .quick_export(&result_id, format, Path::new(&path), table_name.as_deref())
        .await
}
