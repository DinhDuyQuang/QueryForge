//! QueryForge Tauri 2 desktop host library.

pub mod commands;
pub mod state;

use qf_core::logging::{init_logging, LogLevel};
use qf_core::TaskManager;
use qf_db::SessionManager;
use qf_store::secrets::{KeyringBackend, SecretManager};
use qf_store::Store;
use state::AppState;
use std::sync::Arc;
use tauri::Manager;

/// Configures and runs the Tauri 2 application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let (data_dir, log_dir) = if commands::system::is_portable_mode() {
                let exe_dir = std::env::current_exe()?
                    .parent()
                    .map(std::path::Path::to_path_buf)
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                let d = exe_dir.join("data");
                let l = d.join("logs");
                std::fs::create_dir_all(&l)?;
                (d, l)
            } else {
                (app.path().app_data_dir()?, app.path().app_log_dir()?)
            };

            let logging_guard = init_logging(&log_dir, LogLevel::Info)
                .map_err(|err| Box::new(err) as Box<dyn std::error::Error>)?;

            let db_path = data_dir.join("queryforge.db");
            let store =
                Store::open(&db_path).map_err(|err| Box::new(err) as Box<dyn std::error::Error>)?;

            let secrets = SecretManager::new(Arc::new(KeyringBackend::new()));
            let sessions = SessionManager::new();
            let tasks = TaskManager::new();

            app.manage(AppState::new(
                store,
                secrets,
                sessions,
                tasks,
                log_dir,
                logging_guard,
            ));

            tracing::info!("QueryForge backend initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::ping,
            commands::system::get_app_info,
            commands::system::get_log_dir,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::tasks::list_tasks,
            commands::tasks::cancel_task,
            commands::connections::list_folders,
            commands::connections::save_folder,
            commands::connections::delete_folder,
            commands::connections::move_folder,
            commands::connections::list_connections,
            commands::connections::save_connection,
            commands::connections::delete_connection,
            commands::connections::duplicate_connection,
            commands::connections::move_connection,
            commands::connections::clear_connection_secrets,
            commands::connections::trust_ssh_host_key,
            commands::connections::test_connection,
            commands::connections::connect_session,
            commands::connections::disconnect_session,
            commands::connections::list_sessions,
            commands::meta::meta_list_schemas,
            commands::meta::meta_list_tables,
            commands::meta::meta_list_views,
            commands::meta::meta_list_routines,
            commands::meta::meta_list_triggers,
            commands::meta::meta_list_events,
            commands::meta::meta_list_columns,
            commands::meta::meta_list_indexes,
            commands::meta::meta_list_foreign_keys,
            commands::meta::meta_list_columns_bulk,
            commands::meta::meta_get_create_ddl,
            commands::meta::meta_refresh,
            commands::meta::set_default_schema,
            commands::meta::ddl_generate_create_table,
            commands::meta::ddl_generate_alter_table,
            commands::meta::ddl_execute_script,
            commands::editor::execute_sql,
            commands::editor::cancel_tab_query,
            commands::editor::set_tab_autocommit,
            commands::editor::commit_tab,
            commands::editor::rollback_tab,
            commands::editor::close_tab_session,
            commands::editor::update_connection_row_limit,
            commands::editor::read_sql_file,
            commands::editor::write_sql_file,
            commands::editor::stat_sql_file,
            commands::editor::list_editor_tabs,
            commands::editor::save_editor_tab,
            commands::editor::save_editor_tabs_batch,
            commands::editor::delete_editor_tab,
            commands::editor::get_workspace_state,
            commands::editor::set_workspace_state,
            commands::results::result_get_rows,
            commands::results::result_sort,
            commands::results::result_release,
            commands::results::result_detect_source,
            commands::results::result_count_total,
            commands::results::result_fetch_page,
            commands::results::result_generate_edit_sql,
            commands::results::result_apply_edits,
            commands::results::result_quick_export,
            commands::routines::routine_get_metadata,
            commands::routines::routine_execute,
            commands::history::history_list,
            commands::history::history_facets,
            commands::history::history_delete,
            commands::history::history_clear,
            commands::transfer::transfer_export,
            commands::transfer::transfer_preview_import,
            commands::transfer::transfer_import,
            commands::users::users_get_capabilities,
            commands::users::users_list_privileges,
            commands::users::users_list_accounts,
            commands::users::users_get_detail,
            commands::users::users_preview_changes,
            commands::users::users_apply_changes,
            commands::users::users_preview_quick_action,
            commands::users::users_quick_action,
            commands::analyze::analyze_explain_query,
            commands::diagram::diagram_load_graph,
            commands::diagram::diagram_list_layouts,
            commands::diagram::diagram_save_layout,
            commands::diagram::diagram_delete_layout,
            commands::diagram::diagram_export_file,
            commands::schema_transfer::schema_transfer_compare,
            commands::schema_transfer::schema_transfer_preview_script,
            commands::schema_transfer::schema_transfer_execute,
            commands::schema_transfer::schema_transfer_verify,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        eprintln!("Failed to run QueryForge: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    #[test]
    fn ping_returns_app_name() {
        assert_eq!(commands::system::ping(), Ok("QueryForge"));
    }
}
