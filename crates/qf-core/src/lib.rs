//! Core domain types, unified `AppError`, `SecretString`, redacted logging,
//! versioned `Settings`, and `TaskManager` shared across all QueryForge crates.

pub mod error;
pub mod logging;
pub mod secret;
pub mod settings;
pub mod task;

pub use error::{AppError, ErrorCode, SourceKind};
pub use secret::SecretString;
pub use settings::{Settings, SettingsPatch};
pub use task::{
    Progress, TaskContext, TaskEvent, TaskEventSink, TaskId, TaskKind, TaskManager, TaskState,
    TaskSummary,
};
