//! Local application persistence (`rusqlite` + migrations), OS keyring integration,
//! and the AES-256-GCM / Argon2id encrypted fallback secret vault.

pub mod db;
pub mod migrations;
pub mod repo;
pub mod secrets;

pub use db::Store;
pub use repo::{
    ConnectionRecord, DiagramLayoutRecord, FolderRecord, KnownHostRecord, QueryHistoryFacets,
    QueryHistoryFilter, QueryHistoryRecord,
};
pub use secrets::{ActiveSecretBackendKind, SecretBackend, SecretKind, SecretManager, SecretMode};
