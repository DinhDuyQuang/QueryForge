//! Tauri IPC commands for Users & Privileges (`P9-T01`..`P9-T08`).

use crate::state::AppState;
use qf_core::error::AppError;
use qf_db::users::build_quick_action_sql;
use qf_db::{
    CurrentUserCapabilities, ServerPrivilegeInfo, UserAccountDetail, UserAccountDraft,
    UserAccountSummary, UserApplyReport, UserQuickAction, UserSqlPlan,
};
use tauri::State;

#[tauri::command]
pub async fn users_get_capabilities(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<CurrentUserCapabilities, AppError> {
    state.sessions.users_get_capabilities(&session_id).await
}

#[tauri::command]
pub async fn users_list_privileges(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<ServerPrivilegeInfo>, AppError> {
    state.sessions.users_list_privileges(&session_id).await
}

#[tauri::command]
pub async fn users_list_accounts(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<UserAccountSummary>, AppError> {
    state.sessions.users_list_accounts(&session_id).await
}

#[tauri::command]
pub async fn users_get_detail(
    state: State<'_, AppState>,
    session_id: String,
    user: String,
    host: String,
) -> Result<UserAccountDetail, AppError> {
    state
        .sessions
        .users_get_detail(&session_id, &user, &host)
        .await
}

#[tauri::command]
pub async fn users_preview_changes(
    state: State<'_, AppState>,
    session_id: String,
    draft: UserAccountDraft,
) -> Result<UserSqlPlan, AppError> {
    state
        .sessions
        .users_preview_changes(&session_id, &draft)
        .await
}

#[tauri::command]
pub async fn users_apply_changes(
    state: State<'_, AppState>,
    session_id: String,
    draft: UserAccountDraft,
) -> Result<UserApplyReport, AppError> {
    state
        .sessions
        .users_apply_changes(&session_id, &draft)
        .await
}

#[tauri::command]
pub async fn users_preview_quick_action(action: UserQuickAction) -> Result<UserSqlPlan, AppError> {
    let statements = build_quick_action_sql(&action);
    let warnings = match &action {
        UserQuickAction::Drop { is_role, .. } => vec![if *is_role {
            "Dropping a role permanently removes it from the server.".to_string()
        } else {
            "Dropping a user permanently removes the account and its privileges.".to_string()
        }],
        UserQuickAction::RevokeAll { .. } => {
            vec![
                "Revoking all privileges removes all global, schema, object, and role grants."
                    .to_string(),
            ]
        }
        _ => Vec::new(),
    };
    Ok(UserSqlPlan {
        statements,
        warnings,
    })
}

#[tauri::command]
pub async fn users_quick_action(
    state: State<'_, AppState>,
    session_id: String,
    action: UserQuickAction,
) -> Result<UserApplyReport, AppError> {
    state
        .sessions
        .users_quick_action(&session_id, &action)
        .await
}
