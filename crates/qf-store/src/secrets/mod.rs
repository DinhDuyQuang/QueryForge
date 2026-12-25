//! Secret storage abstraction supporting OS keyring, encrypted fallback vault,
//! and per-connection "Always ask" mode.

pub mod keyring_backend;
pub mod vault_backend;

pub use keyring_backend::KeyringBackend;
pub use vault_backend::VaultBackend;

use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_core::SecretString;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use ts_rs::TS;

/// Kind of credential stored for a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SecretKind {
    MysqlPassword,
    SshPassword,
    SshKeyPassphrase,
}

impl SecretKind {
    /// Returns the stable suffix used in account identifiers.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MysqlPassword => "mysql_password",
            Self::SshPassword => "ssh_password",
            Self::SshKeyPassphrase => "ssh_key_passphrase",
        }
    }
}

/// Per-connection secret persistence policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SecretMode {
    #[default]
    Store,
    AlwaysAsk,
}

/// Formats the canonical account identifier `conn:<uuid>:<kind>`.
#[must_use]
pub fn account_key(connection_id: &str, kind: SecretKind) -> String {
    format!("conn:{connection_id}:{}", kind.as_str())
}

/// Backend interface implemented by [`KeyringBackend`] and [`VaultBackend`].
pub trait SecretBackend: Send + Sync {
    /// Returns the backend identifier (`"keyring"` or `"vault"`).
    fn backend_name(&self) -> &'static str;

    /// Retrieves a stored secret for `account`, if present.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Secret.*`) if the backend cannot be accessed.
    fn get(&self, account: &str) -> Result<Option<SecretString>, AppError>;

    /// Stores or overwrites a secret for `account`.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Secret.*`) if writing fails.
    fn set(&self, account: &str, secret: &SecretString) -> Result<(), AppError>;

    /// Deletes a stored secret for `account` (no-op if missing).
    ///
    /// # Errors
    /// Returns [`AppError`] (`Secret.*`) if deletion fails.
    fn delete(&self, account: &str) -> Result<(), AppError>;

    /// Returns `true` if a secret exists for `account`.
    ///
    /// # Errors
    /// Returns [`AppError`] if checking fails.
    fn has(&self, account: &str) -> Result<bool, AppError> {
        Ok(self.get(account)?.is_some())
    }
}

/// Result of probing which secret backend should be active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ActiveSecretBackendKind {
    Keyring,
    Vault,
}

/// Coordinates secret reads/writes across the selected backend and `AlwaysAsk` mode.
#[derive(Clone)]
pub struct SecretManager {
    backend: Arc<dyn SecretBackend>,
}

impl SecretManager {
    /// Wraps a concrete [`SecretBackend`].
    #[must_use]
    pub fn new(backend: Arc<dyn SecretBackend>) -> Self {
        Self { backend }
    }

    /// Probes the OS keyring; returns `ActiveSecretBackendKind::Keyring` if healthy,
    /// or `ActiveSecretBackendKind::Vault` if keyring is unavailable.
    #[must_use]
    pub fn probe_preferred_backend(preference: &str) -> ActiveSecretBackendKind {
        match preference {
            "vault" => ActiveSecretBackendKind::Vault,
            "keyring" => ActiveSecretBackendKind::Keyring,
            _ => {
                if KeyringBackend::new().probe().is_ok() {
                    ActiveSecretBackendKind::Keyring
                } else {
                    ActiveSecretBackendKind::Vault
                }
            }
        }
    }

    /// Creates a [`SecretManager`] backed by `secrets.vault` (creating if absent,
    /// unlocking if present).
    ///
    /// # Errors
    /// Returns [`AppError`] (`Secret.BadMasterPassword` or `Secret.VaultCorrupted`).
    pub fn open_vault(
        vault_path: impl AsRef<Path>,
        master_password: SecretString,
    ) -> Result<Self, AppError> {
        let path = vault_path.as_ref();
        let backend = if path.exists() {
            VaultBackend::unlock(path, master_password)?
        } else {
            VaultBackend::create(path, master_password)?
        };
        Ok(Self::new(Arc::new(backend)))
    }

    /// Returns the active backend name (`"keyring"` or `"vault"`).
    #[must_use]
    pub fn backend_name(&self) -> &'static str {
        self.backend.backend_name()
    }

    /// Stores a connection secret unless `mode == SecretMode::AlwaysAsk` (in which case
    /// any previously stored secret for that key is deleted).
    ///
    /// # Errors
    /// Returns [`AppError`] on backend failure.
    pub fn set_connection_secret(
        &self,
        connection_id: &str,
        kind: SecretKind,
        mode: SecretMode,
        secret: &SecretString,
    ) -> Result<(), AppError> {
        let key = account_key(connection_id, kind);
        match mode {
            SecretMode::Store => self.backend.set(&key, secret),
            SecretMode::AlwaysAsk => self.backend.delete(&key),
        }
    }

    /// Retrieves a connection secret when `mode == SecretMode::Store`.
    /// Returns `Ok(None)` immediately when `mode == SecretMode::AlwaysAsk`.
    ///
    /// # Errors
    /// Returns [`AppError`] on backend failure.
    pub fn get_connection_secret(
        &self,
        connection_id: &str,
        kind: SecretKind,
        mode: SecretMode,
    ) -> Result<Option<SecretString>, AppError> {
        if mode == SecretMode::AlwaysAsk {
            return Ok(None);
        }
        let key = account_key(connection_id, kind);
        self.backend.get(&key)
    }

    /// Checks whether a secret is stored without returning its value.
    ///
    /// # Errors
    /// Returns [`AppError`] on backend failure.
    pub fn has_connection_secret(
        &self,
        connection_id: &str,
        kind: SecretKind,
        mode: SecretMode,
    ) -> Result<bool, AppError> {
        if mode == SecretMode::AlwaysAsk {
            return Ok(false);
        }
        let key = account_key(connection_id, kind);
        self.backend.has(&key)
    }

    /// Deletes all stored secret kinds for `connection_id`.
    ///
    /// # Errors
    /// Returns [`AppError`] on backend failure.
    pub fn delete_connection_secrets(&self, connection_id: &str) -> Result<(), AppError> {
        for kind in [
            SecretKind::MysqlPassword,
            SecretKind::SshPassword,
            SecretKind::SshKeyPassphrase,
        ] {
            self.backend.delete(&account_key(connection_id, kind))?;
        }
        Ok(())
    }
}

pub(crate) fn map_keyring_error(err: keyring::Error) -> AppError {
    match err {
        keyring::Error::NoEntry => AppError::new(ErrorCode::SecretNotFound, SourceKind::Secret),
        keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
            AppError::new(ErrorCode::SecretKeyringUnavailable, SourceKind::Secret)
                .with_detail(err.to_string())
        }
        other => AppError::new(ErrorCode::SecretFailed, SourceKind::Secret)
            .with_detail(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::vault_backend::KdfParams;

    #[test]
    fn always_ask_never_persists_secret_and_deletes_existing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("secrets.vault");
        let vault = VaultBackend::create_with_params(
            &vault_path,
            SecretString::from("master"),
            KdfParams {
                m_cost_kib: 1024,
                t_cost: 1,
                p_cost: 1,
            },
        )
        .expect("create");
        let mgr = SecretManager::new(Arc::new(vault));

        mgr.set_connection_secret(
            "c-1",
            SecretKind::MysqlPassword,
            SecretMode::Store,
            &SecretString::from("pw1"),
        )
        .expect("store");
        assert!(mgr
            .has_connection_secret("c-1", SecretKind::MysqlPassword, SecretMode::Store)
            .expect("has"));

        mgr.set_connection_secret(
            "c-1",
            SecretKind::MysqlPassword,
            SecretMode::AlwaysAsk,
            &SecretString::from("pw2"),
        )
        .expect("always ask");
        assert!(!mgr
            .has_connection_secret("c-1", SecretKind::MysqlPassword, SecretMode::Store)
            .expect("deleted"));
        assert!(mgr
            .get_connection_secret("c-1", SecretKind::MysqlPassword, SecretMode::AlwaysAsk)
            .expect("get")
            .is_none());
    }
}
