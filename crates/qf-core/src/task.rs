//! Unified background task manager with cancellation, throttled progress
//! reporting (<= 10 events/s), and panic recovery.

use crate::error::{AppError, ErrorCode, SourceKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;
use uuid::Uuid;

/// Minimum interval between emitted `TaskEvent::Progress` IPC events (10 Hz cap).
pub const PROGRESS_THROTTLE_INTERVAL: Duration = Duration::from_millis(100);

/// Unique identifier for a managed background task.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskId(pub String);

impl TaskId {
    /// Generates a new random UUIDv4 `TaskId`.
    #[must_use]
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for TaskId {
    fn default() -> Self {
        Self::new()
    }
}

/// Category of background operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskKind {
    Connect,
    Query,
    Export,
    Import,
    Transfer,
    Count,
}

/// Lifecycle state of a managed task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TaskState {
    Queued,
    Running,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
}

/// Structured progress snapshot for a task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Progress {
    pub percent: Option<f32>,
    pub phase: String,
    pub done: u64,
    pub total: Option<u64>,
    pub message_code: String,
    pub elapsed_ms: u64,
}

/// Public task status summary exposed to the UI Task Center.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskSummary {
    pub id: TaskId,
    pub kind: TaskKind,
    pub state: TaskState,
    pub progress: Option<Progress>,
    pub error: Option<AppError>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

/// Events streamed to the UI over a task's IPC channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum TaskEvent {
    Started {
        id: TaskId,
        kind: TaskKind,
    },
    Progress {
        id: TaskId,
        progress: Progress,
    },
    Completed {
        id: TaskId,
        elapsed_ms: u64,
    },
    Failed {
        id: TaskId,
        error: AppError,
        elapsed_ms: u64,
    },
    Cancelled {
        id: TaskId,
        elapsed_ms: u64,
    },
}

/// Sink abstraction decoupling `TaskManager` from Tauri's `Channel` in unit tests.
pub trait TaskEventSink: Send + Sync {
    /// Delivers a `TaskEvent` to the consumer.
    fn send(&self, event: TaskEvent);
}

/// No-op sink for tasks without a live UI channel.
pub struct NoopTaskSink;

impl TaskEventSink for NoopTaskSink {
    fn send(&self, _event: TaskEvent) {}
}

struct TaskEntry {
    summary: TaskSummary,
    cancel: CancellationToken,
}

/// Execution context passed into each spawned task closure.
#[derive(Clone)]
pub struct TaskContext {
    pub id: TaskId,
    pub cancel: CancellationToken,
    started_at: Instant,
    entries: Arc<Mutex<HashMap<String, TaskEntry>>>,
    sink: Arc<dyn TaskEventSink>,
    last_emit: Arc<Mutex<Option<Instant>>>,
}

impl TaskContext {
    /// Returns elapsed milliseconds since task start.
    #[must_use]
    pub fn elapsed_ms(&self) -> u64 {
        u64::try_from(self.started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Returns `true` if cancellation has been requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Updates the stored progress snapshot and emits a `TaskEvent::Progress`
    /// if at least [`PROGRESS_THROTTLE_INTERVAL`] has elapsed since the previous emit.
    pub fn report_progress(
        &self,
        percent: Option<f32>,
        phase: impl Into<String>,
        done: u64,
        total: Option<u64>,
        message_code: impl Into<String>,
    ) {
        let progress = Progress {
            percent,
            phase: phase.into(),
            done,
            total,
            message_code: message_code.into(),
            elapsed_ms: self.elapsed_ms(),
        };

        if let Ok(mut map) = self.entries.lock() {
            if let Some(entry) = map.get_mut(&self.id.0) {
                entry.summary.progress = Some(progress.clone());
                entry.summary.updated_at_ms = now_unix_ms();
            }
        }

        let should_emit = if let Ok(mut last) = self.last_emit.lock() {
            let now = Instant::now();
            match *last {
                Some(prev) if now.duration_since(prev) < PROGRESS_THROTTLE_INTERVAL => false,
                _ => {
                    *last = Some(now);
                    true
                }
            }
        } else {
            false
        };

        if should_emit {
            self.sink.send(TaskEvent::Progress {
                id: self.id.clone(),
                progress,
            });
        }
    }
}

/// Manages background tasks, cancellation tokens, status snapshots, and panic recovery.
#[derive(Clone, Default)]
pub struct TaskManager {
    entries: Arc<Mutex<HashMap<String, TaskEntry>>>,
}

impl TaskManager {
    /// Creates an empty `TaskManager`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns a managed async task, returning its [`TaskId`] immediately.
    pub fn spawn_task<F, Fut>(
        &self,
        kind: TaskKind,
        sink: Arc<dyn TaskEventSink>,
        work: F,
    ) -> TaskId
    where
        F: FnOnce(TaskContext) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), AppError>> + Send + 'static,
    {
        let id = TaskId::new();
        let cancel = CancellationToken::new();
        let now_ms = now_unix_ms();
        let started_at = Instant::now();

        let summary = TaskSummary {
            id: id.clone(),
            kind,
            state: TaskState::Running,
            progress: None,
            error: None,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        };

        if let Ok(mut map) = self.entries.lock() {
            map.insert(
                id.0.clone(),
                TaskEntry {
                    summary,
                    cancel: cancel.clone(),
                },
            );
        }

        sink.send(TaskEvent::Started {
            id: id.clone(),
            kind,
        });

        let ctx = TaskContext {
            id: id.clone(),
            cancel: cancel.clone(),
            started_at,
            entries: Arc::clone(&self.entries),
            sink: Arc::clone(&sink),
            last_emit: Arc::new(Mutex::new(None)),
        };

        let entries_ref = Arc::clone(&self.entries);
        let id_ref = id.clone();

        tokio::spawn(async move {
            let handle = tokio::spawn(work(ctx));
            let outcome = handle.await;
            let elapsed_ms = u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX);

            match outcome {
                Ok(Ok(())) => {
                    if cancel.is_cancelled() {
                        set_terminal_state(&entries_ref, &id_ref, TaskState::Cancelled, None);
                        sink.send(TaskEvent::Cancelled {
                            id: id_ref,
                            elapsed_ms,
                        });
                    } else {
                        set_terminal_state(&entries_ref, &id_ref, TaskState::Completed, None);
                        sink.send(TaskEvent::Completed {
                            id: id_ref,
                            elapsed_ms,
                        });
                    }
                }
                Ok(Err(err)) => {
                    if err.code == ErrorCode::TaskCancelled || cancel.is_cancelled() {
                        set_terminal_state(&entries_ref, &id_ref, TaskState::Cancelled, None);
                        sink.send(TaskEvent::Cancelled {
                            id: id_ref,
                            elapsed_ms,
                        });
                    } else {
                        set_terminal_state(
                            &entries_ref,
                            &id_ref,
                            TaskState::Failed,
                            Some(err.clone()),
                        );
                        sink.send(TaskEvent::Failed {
                            id: id_ref,
                            error: err,
                            elapsed_ms,
                        });
                    }
                }
                Err(join_err) => {
                    let err = AppError::new(ErrorCode::TaskPanicked, SourceKind::Internal)
                        .with_detail(format!("task panicked: {join_err}"));
                    set_terminal_state(&entries_ref, &id_ref, TaskState::Failed, Some(err.clone()));
                    sink.send(TaskEvent::Failed {
                        id: id_ref,
                        error: err,
                        elapsed_ms,
                    });
                }
            }
        });

        id
    }

    /// Requests cancellation of an active task.
    ///
    /// # Errors
    /// Returns `Task.NotFound` if the task ID is unknown.
    pub fn cancel(&self, id: &TaskId) -> Result<(), AppError> {
        let mut map = self
            .entries
            .lock()
            .map_err(|_| AppError::internal("task registry lock poisoned"))?;
        let entry = map
            .get_mut(&id.0)
            .ok_or_else(|| AppError::new(ErrorCode::TaskNotFound, SourceKind::Task))?;

        if matches!(entry.summary.state, TaskState::Queued | TaskState::Running) {
            entry.summary.state = TaskState::Cancelling;
            entry.summary.updated_at_ms = now_unix_ms();
            entry.cancel.cancel();
        }
        Ok(())
    }

    /// Returns a snapshot of all tracked tasks sorted by creation timestamp descending.
    #[must_use]
    pub fn list(&self) -> Vec<TaskSummary> {
        let Ok(map) = self.entries.lock() else {
            return Vec::new();
        };
        let mut items: Vec<TaskSummary> = map.values().map(|e| e.summary.clone()).collect();
        items.sort_by_key(|a| std::cmp::Reverse(a.created_at_ms));
        items
    }

    /// Returns the summary for a single task, if present.
    #[must_use]
    pub fn get(&self, id: &TaskId) -> Option<TaskSummary> {
        let map = self.entries.lock().ok()?;
        map.get(&id.0).map(|e| e.summary.clone())
    }
}

fn set_terminal_state(
    entries: &Arc<Mutex<HashMap<String, TaskEntry>>>,
    id: &TaskId,
    state: TaskState,
    error: Option<AppError>,
) {
    if let Ok(mut map) = entries.lock() {
        if let Some(entry) = map.get_mut(&id.0) {
            entry.summary.state = state;
            entry.summary.error = error;
            entry.summary.updated_at_ms = now_unix_ms();
        }
    }
}

fn now_unix_ms() -> u64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(dur.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingSink {
        events: Mutex<Vec<TaskEvent>>,
    }

    impl TaskEventSink for RecordingSink {
        fn send(&self, event: TaskEvent) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push(event);
            }
        }
    }

    impl RecordingSink {
        fn snapshot(&self) -> Vec<TaskEvent> {
            self.events.lock().map(|g| g.clone()).unwrap_or_default()
        }
    }

    #[tokio::test]
    async fn progress_is_monotonic_and_throttled() {
        let mgr = TaskManager::new();
        let sink = Arc::new(RecordingSink::default());

        let id = mgr.spawn_task(TaskKind::Export, sink.clone(), |ctx| async move {
            for i in 1..=50_u64 {
                ctx.report_progress(
                    Some(i as f32 * 2.0),
                    "exporting",
                    i,
                    Some(50),
                    "task.export",
                );
            }
            Ok(())
        });

        tokio::time::sleep(Duration::from_millis(50)).await;
        let summary = mgr.get(&id).expect("summary");
        assert_eq!(summary.state, TaskState::Completed);

        let events = sink.snapshot();
        let progress_events: Vec<&Progress> = events
            .iter()
            .filter_map(|e| match e {
                TaskEvent::Progress { progress, .. } => Some(progress),
                _ => None,
            })
            .collect();

        // 50 rapid updates in < 10 ms should be throttled to <= 2 progress events.
        assert!(progress_events.len() <= 2);
        for pair in progress_events.windows(2) {
            assert!(pair[0].done <= pair[1].done);
        }
    }

    #[tokio::test]
    async fn cancellation_completes_within_200ms() {
        let mgr = TaskManager::new();
        let sink = Arc::new(RecordingSink::default());

        let id = mgr.spawn_task(TaskKind::Query, sink.clone(), |ctx| async move {
            ctx.cancel.cancelled().await;
            Err(AppError::new(ErrorCode::TaskCancelled, SourceKind::Task))
        });

        tokio::time::sleep(Duration::from_millis(10)).await;
        let start = Instant::now();
        mgr.cancel(&id).expect("cancel");

        loop {
            if let Some(summary) = mgr.get(&id) {
                if summary.state == TaskState::Cancelled {
                    break;
                }
            }
            assert!(start.elapsed() < Duration::from_millis(200));
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert!(start.elapsed() <= Duration::from_millis(200));
    }

    #[tokio::test]
    async fn panicking_task_transitions_to_failed() {
        let mgr = TaskManager::new();
        let sink = Arc::new(RecordingSink::default());

        let id = mgr.spawn_task(TaskKind::Import, sink.clone(), |_ctx| async move {
            panic!("boom inside task");
        });

        tokio::time::sleep(Duration::from_millis(50)).await;
        let summary = mgr.get(&id).expect("summary");
        assert_eq!(summary.state, TaskState::Failed);
        assert_eq!(
            summary.error.as_ref().map(|e| e.code),
            Some(ErrorCode::TaskPanicked)
        );
    }
}
