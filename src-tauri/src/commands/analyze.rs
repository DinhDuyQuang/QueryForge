//! Tauri IPC commands for Query Performance Analysis (`P10-T01`..`P10-T05`).

use crate::state::AppState;
use qf_core::error::AppError;
use qf_db::{ExplainRequest, QueryAnalysisReport};
use tauri::State;

#[tauri::command]
pub async fn analyze_explain_query(
    state: State<'_, AppState>,
    session_id: String,
    request: ExplainRequest,
) -> Result<QueryAnalysisReport, AppError> {
    state.sessions.explain_query(&session_id, &request).await
}
