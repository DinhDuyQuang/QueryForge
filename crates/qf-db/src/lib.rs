//! MySQL client (`mysql_async`), pure-Rust SSH tunnel (`russh`), `SessionManager`,
//! step-by-step diagnostics, and connection configuration validation.

pub mod analyze;
pub mod config;
pub mod diagnostics;
pub mod diagram;
pub mod exec;
pub mod meta;
pub mod meta_cache;
pub mod mysql;
pub mod result_store;
pub mod routines;
pub mod session;
pub mod ssh;
pub mod users;

pub use analyze::{
    ExplainFinding, ExplainMode, ExplainRequest, ExplainTableRow, FindingSeverity,
    IndexRecommendation, PlanNode, QueryAnalysisReport, QueryStatsDelta,
};
pub use config::{
    is_valid_host, ConnectionConfig, ConnectionMethod, ConnectionSecrets, MysqlConfig,
    PasswordMode, SshAuth, SshConfig, TlsConfig, TlsMode,
};
pub use diagnostics::{test_connection, TestReport, TestStepResult, TestStepStatus};
pub use diagram::{DiagramCardinality, DiagramColumn, DiagramEdge, DiagramGraph, DiagramTable};
pub use exec::{
    CellValue, ColumnMeta, ExecMode, ExecOptions, ExecutionReport, QueryProgressEvent,
    ResultSetData, StatementResult, StatementStatus, WarningItem,
};
pub use meta::{
    BulkColumnEntry, ColumnInfo, DdlExecReport, DdlStepResult, EventInfo, ForeignKeyInfo,
    IndexColInfo, IndexInfo, ObjectKind, RoutineInfo, SchemaInfo, TableInfo, TriggerInfo, ViewInfo,
};
pub use meta_cache::MetaCache;
pub use mysql::ServerInfo;
pub use result_store::{
    CellEdit, QuickExportFormat, ResultEditBatch, ResultPageSlice, ResultStore, SortSpec,
    SourceTableMeta,
};
pub use routines::{RoutineArgInput, RoutineMetadata, RoutineParamInfo};
pub use session::{SessionManager, SessionState, SessionSummary};
pub use ssh::{HostKeyDecision, HostKeyVerifier, SshTunnel, TrustAnyHostKey};
pub use users::{
    CurrentUserCapabilities, DefaultRolesSpec, ObjectGrantEntry, PasswordExpireMode,
    PasswordPolicyInfo, PrivilegeColEntry, RoleGrantEntry, SchemaGrantEntry, ServerPrivilegeInfo,
    TlsRequirement, UserAccountDetail, UserAccountDraft, UserAccountSummary, UserApplyReport,
    UserApplyStepResult, UserQuickAction, UserSqlPlan,
};

/// Returns the crate identifier for smoke-testing workspace wiring.
#[must_use]
pub const fn crate_name() -> &'static str {
    "qf-db"
}
