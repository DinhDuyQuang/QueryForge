//! OS Keyring secret backend (`keyring` crate).

use crate::secrets::{map_keyring_error, SecretBackend};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_core::SecretString;

/// Service name registered in the OS credential store.
pub const KEYRING_SERVICE: &str = "QueryForge";
const PROBE_ACCOUNT: &str = "probe:startup";

/// OS-native keyring backend (Windows Credential Manager / Linux Secret Service / macOS Keychain).
#[derive(Debug, Clone, Default)]
pub struct KeyringBackend;

impl KeyringBackend {
    /// Creates a new `KeyringBackend`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Probes whether the OS keyring is available by writing, reading, and deleting
    /// a temporary probe entry.
    ///
    /// # Errors
    /// Returns `Secret.KeyringUnavailable` if the OS keyring cannot be accessed.
    pub fn probe(&self) -> Result<(), AppError> {
        let probe_secret = SecretString::from("queryforge_keyring_probe");
        self.set(PROBE_ACCOUNT, &probe_secret).map_err(|err| {
            AppError::new(ErrorCode::SecretKeyringUnavailable, SourceKind::Secret)
                .with_detail(format!("keyring probe write failed: {err}"))
        })?;
        let fetched = self.get(PROBE_ACCOUNT).map_err(|err| {
            AppError::new(ErrorCode::SecretKeyringUnavailable, SourceKind::Secret)
                .with_detail(format!("keyring probe read failed: {err}"))
        })?;
        let _ = self.delete(PROBE_ACCOUNT);

        if fetched.is_none() {
            return Err(
                AppError::new(ErrorCode::SecretKeyringUnavailable, SourceKind::Secret)
                    .with_detail("keyring probe returned empty value"),
            );
        }
        Ok(())
    }
}

impl SecretBackend for KeyringBackend {
    fn backend_name(&self) -> &'static str {
        "keyring"
    }

    fn get(&self, account: &str) -> Result<Option<SecretString>, AppError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, account).map_err(map_keyring_error)?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(SecretString::from(pw))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(map_keyring_error(err)),
        }
    }

    fn set(&self, account: &str, secret: &SecretString) -> Result<(), AppError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, account).map_err(map_keyring_error)?;
        entry
            .set_password(secret.expose_secret())
            .map_err(map_keyring_error)
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, account).map_err(map_keyring_error)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(map_keyring_error(err)),
        }
    }
}
