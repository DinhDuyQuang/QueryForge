//! Settings IPC commands (`get_settings`, `update_settings`) and change events.

use crate::state::AppState;
use qf_core::settings::{Settings, SettingsPatch};
use qf_core::AppError;
use tauri::{AppHandle, Emitter, State};

/// Event name emitted whenever application settings are updated.
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";

/// Loads the current application settings from SQLite.
#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, AppError> {
    state.store.get_settings().await
}

/// Applies a partial settings patch, validates, persists, and emits `settings-changed`.
#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<Settings, AppError> {
    let updated = state.store.update_settings(patch).await?;
    if let Err(err) = app.emit(SETTINGS_CHANGED_EVENT, &updated) {
        tracing::warn!(error = %err, "failed to emit settings-changed event");
    }
    Ok(updated)
}
