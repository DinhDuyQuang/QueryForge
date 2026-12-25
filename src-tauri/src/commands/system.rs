//! System-level IPC commands (health check, local log directory, app info).

use crate::state::AppState;
use qf_core::AppError;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub license: String,
    pub portable_mode: bool,
}

/// Returns `true` when `portable.flag` exists next to the executable (`P14-T03`).
#[must_use]
pub fn is_portable_mode() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("portable.flag").exists()))
        .unwrap_or(false)
}

/// Returns the application name for IPC smoke testing.
#[tauri::command]
pub fn ping() -> Result<&'static str, AppError> {
    Ok("QueryForge")
}

/// Returns application metadata, version, license, and portable mode status (`P13-T08`, `P14-T01`).
#[tauri::command]
pub fn get_app_info() -> Result<AppInfo, AppError> {
    Ok(AppInfo {
        name: "QueryForge".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        license: "MIT OR Apache-2.0".to_string(),
        portable_mode: is_portable_mode(),
    })
}

/// Returns the local log directory path so the user can open it in their file manager.
#[tauri::command]
pub fn get_log_dir(state: State<'_, AppState>) -> Result<String, AppError> {
    Ok(state.log_dir.display().to_string())
}
