//! Tauri IPC commands for MySQL -> MySQL Schema Transfer Wizard (`P12-T01`..`P12-T07`).

use crate::state::AppState;
use qf_core::error::AppError;
use qf_transfer::{
    build_transfer_script, compare_schemas, execute_schema_transfer, verify_schema_transfer,
    SchemaCompareReport, SchemaCompareRequest, SchemaScriptPlan, SchemaTransferReport,
    SchemaTransferRequest,
};
use tauri::State;
use tokio_util::sync::CancellationToken;

#[tauri::command]
pub async fn schema_transfer_compare(
    state: State<'_, AppState>,
    request: SchemaCompareRequest,
) -> Result<SchemaCompareReport, AppError> {
    compare_schemas(&state.sessions, &request).await
}

#[tauri::command]
pub async fn schema_transfer_preview_script(
    state: State<'_, AppState>,
    request: SchemaTransferRequest,
) -> Result<SchemaScriptPlan, AppError> {
    build_transfer_script(&state.sessions, &request).await
}

#[tauri::command]
pub async fn schema_transfer_execute(
    state: State<'_, AppState>,
    request: SchemaTransferRequest,
) -> Result<SchemaTransferReport, AppError> {
    execute_schema_transfer(&state.sessions, &request, &CancellationToken::new()).await
}

#[tauri::command]
pub async fn schema_transfer_verify(
    state: State<'_, AppState>,
    request: SchemaCompareRequest,
    tables: Vec<String>,
) -> Result<(usize, bool), AppError> {
    verify_schema_transfer(&state.sessions, &request, &tables).await
}
