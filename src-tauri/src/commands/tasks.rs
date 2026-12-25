//! Task Center IPC commands (`list_tasks`, `cancel_task`) and Tauri `Channel` sink.

use crate::state::AppState;
use qf_core::task::{TaskEvent, TaskEventSink, TaskId, TaskSummary};
use qf_core::AppError;
use tauri::ipc::Channel;
use tauri::State;

/// [`TaskEventSink`] forwarding task events over a Tauri `Channel<TaskEvent>`.
pub struct TauriChannelSink {
    channel: Channel<TaskEvent>,
}

impl TauriChannelSink {
    /// Wraps a Tauri IPC channel.
    #[must_use]
    pub const fn new(channel: Channel<TaskEvent>) -> Self {
        Self { channel }
    }
}

impl TaskEventSink for TauriChannelSink {
    fn send(&self, event: TaskEvent) {
        if let Err(err) = self.channel.send(event) {
            tracing::debug!(error = %err, "task channel closed before event delivery");
        }
    }
}

/// Lists all tracked background tasks for the UI Task Center.
#[tauri::command]
pub fn list_tasks(state: State<'_, AppState>) -> Result<Vec<TaskSummary>, AppError> {
    Ok(state.tasks.list())
}

/// Requests cancellation of an active background task by ID.
#[tauri::command]
pub fn cancel_task(state: State<'_, AppState>, task_id: TaskId) -> Result<(), AppError> {
    state.tasks.cancel(&task_id)
}
