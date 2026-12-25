//! Export and Import Tauri IPC commands (`P8-T07`, `P8-T12`).

use crate::commands::meta::MetaChangedEvent;
use crate::state::AppState;
use qf_core::task::{TaskEvent, TaskEventSink, TaskKind};
use qf_core::{AppError, ErrorCode, SourceKind};
use qf_transfer::{
    preview_import_file, run_export_job, run_import_job, ExportJobRequest, ExportReport,
    ImportJobRequest, ImportPreview, ImportReport, TransferProgressEvent,
};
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
pub async fn transfer_export(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ExportJobRequest,
) -> Result<ExportReport, AppError> {
    let sessions = state.sessions.clone();
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app: app.clone() });
    let (tx, rx) = tokio::sync::oneshot::channel();
    let app_for_task = app.clone();

    state
        .tasks
        .spawn_task(TaskKind::Export, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let tid = ctx.id.0.clone();
            let mut last_emit = Instant::now() - std::time::Duration::from_millis(200);
            let mut cb = |ev: TransferProgressEvent| {
                ctx.report_progress(
                    Some(f32::from(ev.percent)),
                    &ev.current_object,
                    ev.rows_processed,
                    Some(ev.total_rows_estimate),
                    &ev.kind,
                );
                if ev.percent == 100 || last_emit.elapsed().as_millis() >= 100 {
                    last_emit = Instant::now();
                    let _ = app_for_task.emit("transfer-progress", ev);
                }
            };
            let res = run_export_job(&sessions, req, tid, cancel, &mut cb).await;
            let _ = tx.send(res);
            Ok(())
        });

    rx.await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))?
}

#[tauri::command]
pub async fn transfer_preview_import(
    path: String,
    delimiter_hint: Option<String>,
) -> Result<ImportPreview, AppError> {
    preview_import_file(&path, delimiter_hint.as_deref())
}

#[tauri::command]
pub async fn transfer_import(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ImportJobRequest,
) -> Result<ImportReport, AppError> {
    let sessions = state.sessions.clone();
    let sink: Arc<dyn TaskEventSink> = Arc::new(TauriTaskSink { app: app.clone() });
    let (tx, rx) = tokio::sync::oneshot::channel();
    let app_for_task = app.clone();
    let sid = req.session_id.clone();
    let target_schema = req.target_schema.clone();

    state
        .tasks
        .spawn_task(TaskKind::Import, sink, move |ctx| async move {
            let cancel = ctx.cancel.clone();
            let tid = ctx.id.0.clone();
            let mut last_emit = Instant::now() - std::time::Duration::from_millis(200);
            let mut cb = |ev: TransferProgressEvent| {
                ctx.report_progress(
                    Some(f32::from(ev.percent)),
                    &ev.current_object,
                    ev.rows_processed,
                    Some(ev.total_rows_estimate),
                    &ev.kind,
                );
                if ev.percent == 100 || last_emit.elapsed().as_millis() >= 100 {
                    last_emit = Instant::now();
                    let _ = app_for_task.emit("transfer-progress", ev);
                }
            };
            let res = run_import_job(&sessions, req, tid, cancel, &mut cb).await;
            let _ = tx.send(res);
            Ok(())
        });

    let report = rx
        .await
        .map_err(|_| AppError::new(ErrorCode::TaskPanicked, SourceKind::Task))?;

    if report.is_ok() {
        let _ = app.emit(
            "meta-changed",
            MetaChangedEvent {
                session_id: sid,
                schema: Some(target_schema),
            },
        );
    }

    report
}
