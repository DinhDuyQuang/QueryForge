//! Stored Procedure & Function parameter inspection and execution IPC commands (`P7-T01`..`P7-T04`).

use crate::state::AppState;
use qf_core::task::{TaskEvent, TaskEventSink, TaskKind};
use qf_core::{AppError, ErrorCode, SourceKind};
use qf_db::{ExecutionReport, QueryProgressEvent, RoutineArgInput, RoutineMetadata};
use std::sync::Arc;
use std::time::Instant;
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
pub async fn routine_get_metadata(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
    name: String,
    routine_type: String,
) -> Result<RoutineMetadata, AppError> {
    state
        .sessions
        .get_routine_metadata(&session_id, &schema, &name, &routine_type)
        .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn routine_execute(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    tab_id: String,
    schema: String,
    name: String,
    routine_type: String,
    args: Vec<RoutineArgInput>,
) -> Result<ExecutionReport, AppError> {
    let sessions = state.sessions.clone();
    let history_session_id = session_id.clone();
    let history_sql =
        qf_db::routines::build_routine_invocation_sql(&schema, &name, &routine_type, &args);
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app: app.clone() });
    let (tx, rx) = tokio::sync::oneshot::channel();
    let app_for_task = app.clone();
    let tab_for_task = tab_id.clone();

    let task_id = state
        .tasks
        .spawn_task(TaskKind::Query, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let tid = ctx.id.0.clone();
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
                .execute_routine(
                    &session_id,
                    &tab_for_task,
                    &schema,
                    &name,
                    &routine_type,
                    &args,
                    tid,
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
            &history_session_id,
            &history_sql,
            rep,
        )
        .await;
        for stmt in &rep.statements {
            for rs in &stmt.result_sets {
                state.results.store_result_set(rs, None).await;
            }
        }
    }

    report
}
