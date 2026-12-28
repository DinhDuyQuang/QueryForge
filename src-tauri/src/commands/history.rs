//! Query execution history Tauri IPC commands and recording helper.

use crate::state::AppState;
use qf_core::AppError;
use qf_db::ExecutionReport;
use qf_store::{QueryHistoryFacets, QueryHistoryFilter, QueryHistoryRecord};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;
use uuid::Uuid;

fn now_epoch_ms_string() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    format!("{ms}")
}

/// Records an executed SQL script or routine invocation into local SQLite history.
/// Errors are logged and ignored so history persistence never breaks query execution.
pub async fn record_execution_history(
    state: &AppState,
    session_id: &str,
    sql_text: &str,
    report: &ExecutionReport,
) {
    let trimmed = sql_text.trim();
    if trimmed.is_empty() {
        return;
    }

    let sessions = state.sessions.list_sessions().await;
    let sess = sessions.into_iter().find(|s| s.session_id == session_id);

    let connection_id = sess.as_ref().map(|s| s.connection_id.clone());
    let connection_name = sess
        .as_ref()
        .map_or_else(|| "Unknown".to_string(), |s| s.name.clone());
    let schema_name = report
        .active_schema
        .clone()
        .or_else(|| sess.and_then(|s| s.default_schema));

    let has_result_sets = report
        .statements
        .iter()
        .any(|s| !s.result_sets.is_empty());
    let row_count_u64: u64 = if has_result_sets {
        report
            .statements
            .iter()
            .flat_map(|s| s.result_sets.iter())
            .map(|rs| u64::try_from(rs.total_rows_fetched).unwrap_or(0))
            .sum()
    } else {
        report.statements.iter().map(|s| s.rows_affected).sum()
    };

    let status = if report.failed_count > 0 {
        "failed"
    } else if report.cancelled {
        "cancelled"
    } else {
        "success"
    };

    let error_message = report
        .statements
        .iter()
        .find(|s| s.status == qf_db::StatementStatus::Failed)
        .and_then(|s| s.error_message.clone());

    let rec = QueryHistoryRecord {
        id: Uuid::new_v4().to_string(),
        connection_id,
        connection_name,
        schema_name,
        sql_text: trimmed.to_string(),
        row_count: i64::try_from(row_count_u64).unwrap_or(i64::MAX),
        duration_ms: i64::try_from(report.total_duration_ms).unwrap_or(i64::MAX),
        status: status.to_string(),
        error_message,
        executed_at: now_epoch_ms_string(),
    };

    if let Err(err) = state.store.insert_query_history(rec).await {
        tracing::warn!("Failed to record query history: {err}");
    }
}

#[tauri::command]
pub async fn history_list(
    state: State<'_, AppState>,
    filter: QueryHistoryFilter,
) -> Result<Vec<QueryHistoryRecord>, AppError> {
    state.store.list_query_history(filter).await
}

#[tauri::command]
pub async fn history_facets(
    state: State<'_, AppState>,
    connection_name: Option<String>,
) -> Result<QueryHistoryFacets, AppError> {
    state.store.list_query_history_facets(connection_name).await
}

#[tauri::command]
pub async fn history_delete(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    state.store.delete_query_history(id).await
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> Result<(), AppError> {
    state.store.clear_query_history().await
}
