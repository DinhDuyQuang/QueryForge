//! Metadata, default-schema, and DDL execution Tauri IPC commands (`P4-T01`..`P4-T11`).

use crate::state::AppState;
use qf_core::AppError;
use qf_db::{
    BulkColumnEntry, ColumnInfo, DdlExecReport, EventInfo, ForeignKeyInfo, IndexInfo, ObjectKind,
    RoutineInfo, SchemaInfo, TableInfo, TriggerInfo, ViewInfo,
};
use qf_sql::ddl::{generate_alter_table, generate_create_table, TableModel};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use ts_rs::TS;

/// Event payload emitted on `"meta-changed"` when schema/object metadata is refreshed or mutated.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct MetaChangedEvent {
    pub session_id: String,
    pub schema: Option<String>,
}

fn emit_meta_changed(app: &AppHandle, session_id: &str, schema: Option<&str>) {
    let _ = app.emit(
        "meta-changed",
        MetaChangedEvent {
            session_id: session_id.to_string(),
            schema: schema.map(str::to_string),
        },
    );
}

#[tauri::command]
pub async fn meta_list_schemas(
    state: State<'_, AppState>,
    session_id: String,
    include_system: bool,
) -> Result<Vec<SchemaInfo>, AppError> {
    state
        .sessions
        .list_schemas(&session_id, include_system)
        .await
}

#[tauri::command]
pub async fn meta_list_tables(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<TableInfo>, AppError> {
    state.sessions.list_tables(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_list_views(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<ViewInfo>, AppError> {
    state.sessions.list_views(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_list_routines(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<RoutineInfo>, AppError> {
    state.sessions.list_routines(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_list_triggers(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<TriggerInfo>, AppError> {
    state.sessions.list_triggers(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_list_events(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<EventInfo>, AppError> {
    state.sessions.list_events(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_list_columns(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
    table: String,
) -> Result<Vec<ColumnInfo>, AppError> {
    state
        .sessions
        .list_columns(&session_id, &schema, &table)
        .await
}

#[tauri::command]
pub async fn meta_list_indexes(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
    table: String,
) -> Result<Vec<IndexInfo>, AppError> {
    state
        .sessions
        .list_indexes(&session_id, &schema, &table)
        .await
}

#[tauri::command]
pub async fn meta_list_foreign_keys(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
    table: String,
) -> Result<Vec<ForeignKeyInfo>, AppError> {
    state
        .sessions
        .list_foreign_keys(&session_id, &schema, &table)
        .await
}

#[tauri::command]
pub async fn meta_list_columns_bulk(
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<Vec<BulkColumnEntry>, AppError> {
    state.sessions.list_columns_bulk(&session_id, &schema).await
}

#[tauri::command]
pub async fn meta_get_create_ddl(
    state: State<'_, AppState>,
    session_id: String,
    kind: ObjectKind,
    schema: String,
    name: String,
) -> Result<String, AppError> {
    state
        .sessions
        .get_create_ddl(&session_id, kind, &schema, &name)
        .await
}

#[tauri::command]
pub async fn meta_refresh(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    schema: Option<String>,
    table: Option<String>,
) -> Result<(), AppError> {
    state
        .sessions
        .refresh_meta(&session_id, schema.as_deref(), table.as_deref())
        .await;
    emit_meta_changed(&app, &session_id, schema.as_deref());
    Ok(())
}

#[tauri::command]
pub async fn set_default_schema(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    schema: String,
) -> Result<(), AppError> {
    state
        .sessions
        .set_default_schema(&session_id, &schema)
        .await?;
    emit_meta_changed(&app, &session_id, Some(&schema));
    Ok(())
}

#[tauri::command]
pub fn ddl_generate_create_table(model: TableModel) -> Vec<String> {
    generate_create_table(&model)
}

#[tauri::command]
pub fn ddl_generate_alter_table(old: TableModel, new: TableModel) -> Vec<String> {
    generate_alter_table(&old, &new)
}

#[tauri::command]
pub async fn ddl_execute_script(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    schema: Option<String>,
    statements: Vec<String>,
) -> Result<DdlExecReport, AppError> {
    let report = state
        .sessions
        .execute_ddl_script(&session_id, schema.as_deref(), &statements)
        .await?;
    emit_meta_changed(&app, &session_id, schema.as_deref());
    Ok(report)
}
