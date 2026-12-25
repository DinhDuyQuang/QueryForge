//! Tauri IPC commands for Database Diagram (`P11-T01`..`P11-T06`).

use crate::state::AppState;
use base64::Engine as _;
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_db::DiagramGraph;
use qf_store::DiagramLayoutRecord;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn diagram_load_graph(
    state: State<'_, AppState>,
    session_id: String,
    schemas: Vec<String>,
) -> Result<DiagramGraph, AppError> {
    state
        .sessions
        .diagram_load_graph(&session_id, &schemas)
        .await
}

#[tauri::command]
pub async fn diagram_list_layouts(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<Vec<DiagramLayoutRecord>, AppError> {
    state.store.list_diagram_layouts(connection_id).await
}

#[tauri::command]
pub async fn diagram_save_layout(
    state: State<'_, AppState>,
    layout: DiagramLayoutRecord,
) -> Result<(), AppError> {
    state.store.save_diagram_layout(layout).await
}

#[tauri::command]
pub async fn diagram_delete_layout(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.delete_diagram_layout(id).await
}

#[tauri::command]
pub async fn diagram_export_file(
    path: String,
    is_base64: bool,
    content: String,
) -> Result<(), AppError> {
    let bytes = if is_base64 {
        base64::engine::general_purpose::STANDARD
            .decode(content.trim())
            .map_err(|e| {
                AppError::new(ErrorCode::ValidationFailed, SourceKind::Io)
                    .with_detail(format!("Invalid PNG payload: {e}"))
            })?
    } else {
        content.into_bytes()
    };

    let target = PathBuf::from(&path);
    let tmp = target.with_extension("partial");
    std::fs::write(&tmp, &bytes).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        AppError::new(ErrorCode::IoFailed, SourceKind::Io).with_detail(e.to_string())
    })?;
    Ok(())
}
