//! Shared Tauri application state managed across IPC commands.

use qf_core::logging::LoggingGuard;
use qf_core::TaskManager;
use qf_db::{ResultStore, SessionManager};
use qf_store::secrets::SecretManager;
use qf_store::Store;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::sync::Mutex;

/// Global backend state registered via `tauri::Builder::manage`.
pub struct AppState {
    pub store: Store,
    pub secrets: SecretManager,
    pub sessions: SessionManager,
    pub tasks: TaskManager,
    pub results: ResultStore,
    pub log_dir: PathBuf,
    pub active_tab_tasks: Mutex<HashMap<String, String>>,
    _logging_guard: LoggingGuard,
}

impl AppState {
    /// Creates a new `AppState`.
    #[must_use]
    pub fn new(
        store: Store,
        secrets: SecretManager,
        sessions: SessionManager,
        tasks: TaskManager,
        log_dir: PathBuf,
        logging_guard: LoggingGuard,
    ) -> Self {
        Self {
            store,
            secrets,
            sessions,
            tasks,
            results: ResultStore::default(),
            log_dir,
            active_tab_tasks: Mutex::new(HashMap::new()),
            _logging_guard: logging_guard,
        }
    }
}
