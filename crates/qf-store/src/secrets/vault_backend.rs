//! Encrypted fallback secret vault (`secrets.vault`) using Argon2id + AES-256-GCM.

use crate::secrets::SecretBackend;
use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use qf_core::SecretString;
use rand::rngs::OsRng;
use rand::RngCore;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zeroize::Zeroizing;

const VAULT_MAGIC: &[u8; 4] = b"QFV1";
const VAULT_VERSION: u8 = 1;
const HEADER_LEN: usize = 4 + 1 + 4 + 4 + 4 + 16 + 12; // 45 bytes

/// Default Argon2id memory cost (64 MiB in KiB).
pub const DEFAULT_M_COST_KIB: u32 = 64 * 1024;
/// Default Argon2id time cost (iterations).
pub const DEFAULT_T_COST: u32 = 3;
/// Default Argon2id parallelism.
pub const DEFAULT_P_COST: u32 = 1;

/// Argon2id KDF parameters stored in the vault header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            m_cost_kib: DEFAULT_M_COST_KIB,
            t_cost: DEFAULT_T_COST,
            p_cost: DEFAULT_P_COST,
        }
    }
}

struct VaultState {
    master_password: SecretString,
    kdf: KdfParams,
    salt: [u8; 16],
    entries: BTreeMap<String, String>,
}

/// Encrypted file-backed secret store (`secrets.vault`).
pub struct VaultBackend {
    path: PathBuf,
    state: Mutex<VaultState>,
}

impl VaultBackend {
    /// Creates a new encrypted vault file at `path` protected by `master_password`
    /// using the standard production Argon2id parameters (`64 MiB, t=3, p=1`).
    ///
    /// # Errors
    /// Returns [`AppError`] if the file cannot be written or encryption fails.
    pub fn create(path: impl AsRef<Path>, master_password: SecretString) -> Result<Self, AppError> {
        Self::create_with_params(path, master_password, KdfParams::default())
    }

    /// Creates a new encrypted vault file with explicit KDF parameters.
    ///
    /// # Errors
    /// Returns [`AppError`] if the parameters are invalid or writing fails.
    pub fn create_with_params(
        path: impl AsRef<Path>,
        master_password: SecretString,
        kdf: KdfParams,
    ) -> Result<Self, AppError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
            set_dir_permissions_if_unix(parent)?;
        }

        let mut salt = [0_u8; 16];
        OsRng.fill_bytes(&mut salt);

        let state = VaultState {
            master_password,
            kdf,
            salt,
            entries: BTreeMap::new(),
        };

        write_vault_file(&path, &state)?;

        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    /// Opens and unlocks an existing `secrets.vault` file with `master_password`.
    ///
    /// # Errors
    /// Returns `Secret.VaultCorrupted` if the header is invalid, or
    /// `Secret.BadMasterPassword` if AES-GCM authentication fails.
    pub fn unlock(path: impl AsRef<Path>, master_password: SecretString) -> Result<Self, AppError> {
        let path = path.as_ref().to_path_buf();
        let bytes = fs::read(&path)?;
        if bytes.len() < HEADER_LEN {
            return Err(
                AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret)
                    .with_detail("vault file is truncated"),
            );
        }

        if &bytes[0..4] != VAULT_MAGIC || bytes[4] != VAULT_VERSION {
            return Err(
                AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret)
                    .with_detail("unsupported vault magic or version"),
            );
        }

        let m_cost_kib = u32::from_le_bytes(
            bytes[5..9]
                .try_into()
                .map_err(|_| AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret))?,
        );
        let t_cost = u32::from_le_bytes(
            bytes[9..13]
                .try_into()
                .map_err(|_| AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret))?,
        );
        let p_cost = u32::from_le_bytes(
            bytes[13..17]
                .try_into()
                .map_err(|_| AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret))?,
        );

        let mut salt = [0_u8; 16];
        salt.copy_from_slice(&bytes[17..33]);

        let mut nonce_bytes = [0_u8; 12];
        nonce_bytes.copy_from_slice(&bytes[33..45]);
        let ciphertext = &bytes[45..];

        let kdf = KdfParams {
            m_cost_kib,
            t_cost,
            p_cost,
        };
        let key = derive_key(&master_password, &salt, kdf)?;
        let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| {
            AppError::new(ErrorCode::SecretFailed, SourceKind::Secret)
                .with_detail("invalid AES-256-GCM key length")
        })?;

        let plaintext = Zeroizing::new(
            cipher
                .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext)
                .map_err(|_| {
                    AppError::new(ErrorCode::SecretBadMasterPassword, SourceKind::Secret)
                        .with_detail("failed to decrypt vault with provided master password")
                })?,
        );

        let entries: BTreeMap<String, String> =
            serde_json::from_slice(&plaintext).map_err(|err| {
                AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret)
                    .with_detail(format!("corrupt vault payload JSON: {err}"))
            })?;

        Ok(Self {
            path,
            state: Mutex::new(VaultState {
                master_password,
                kdf,
                salt,
                entries,
            }),
        })
    }

    /// Returns the path of the vault file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl SecretBackend for VaultBackend {
    fn backend_name(&self) -> &'static str {
        "vault"
    }

    fn get(&self, account: &str) -> Result<Option<SecretString>, AppError> {
        let guard = self
            .state
            .lock()
            .map_err(|_| AppError::internal("vault mutex poisoned"))?;
        Ok(guard.entries.get(account).cloned().map(SecretString::from))
    }

    fn set(&self, account: &str, secret: &SecretString) -> Result<(), AppError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::internal("vault mutex poisoned"))?;
        guard
            .entries
            .insert(account.to_string(), secret.expose_secret().to_string());
        write_vault_file(&self.path, &guard)
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AppError::internal("vault mutex poisoned"))?;
        if guard.entries.remove(account).is_some() {
            write_vault_file(&self.path, &guard)?;
        }
        Ok(())
    }
}

fn derive_key(
    master_password: &SecretString,
    salt: &[u8; 16],
    kdf: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, AppError> {
    let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(32)).map_err(|err| {
        AppError::new(ErrorCode::SecretVaultCorrupted, SourceKind::Secret)
            .with_detail(format!("invalid Argon2id params: {err}"))
    })?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0_u8; 32]);
    argon2
        .hash_password_into(master_password.expose_secret().as_bytes(), salt, &mut *key)
        .map_err(|err| {
            AppError::new(ErrorCode::SecretFailed, SourceKind::Secret)
                .with_detail(format!("Argon2id key derivation failed: {err}"))
        })?;
    Ok(key)
}

fn write_vault_file(path: &Path, state: &VaultState) -> Result<(), AppError> {
    let key = derive_key(&state.master_password, &state.salt, state.kdf)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| {
        AppError::new(ErrorCode::SecretFailed, SourceKind::Secret)
            .with_detail("invalid AES-256-GCM key length")
    })?;

    let mut nonce_bytes = [0_u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);

    let plaintext =
        Zeroizing::new(serde_json::to_vec(&state.entries).map_err(|err| {
            AppError::internal(format!("failed to serialize vault entries: {err}"))
        })?);

    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), plaintext.as_slice())
        .map_err(|err| {
            AppError::new(ErrorCode::SecretFailed, SourceKind::Secret)
                .with_detail(format!("vault encryption failed: {err}"))
        })?;

    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(VAULT_MAGIC);
    out.push(VAULT_VERSION);
    out.extend_from_slice(&state.kdf.m_cost_kib.to_le_bytes());
    out.extend_from_slice(&state.kdf.t_cost.to_le_bytes());
    out.extend_from_slice(&state.kdf.p_cost.to_le_bytes());
    out.extend_from_slice(&state.salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);

    let tmp_path = path.with_extension("vault.tmp");
    fs::write(&tmp_path, &out)?;
    set_file_permissions_if_unix(&tmp_path)?;
    fs::rename(&tmp_path, path)?;
    set_file_permissions_if_unix(path)?;
    Ok(())
}

#[cfg(unix)]
fn set_dir_permissions_if_unix(dir: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_dir_permissions_if_unix(_dir: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(unix)]
fn set_file_permissions_if_unix(file: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    if file.exists() {
        fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_file_permissions_if_unix(_file: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_params() -> KdfParams {
        KdfParams {
            m_cost_kib: 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }

    #[test]
    fn vault_round_trip_and_no_plaintext_on_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("secrets.vault");
        let master = SecretString::from("master-pass-123");
        let secret_val = SecretString::from("mysql_super_secret_pw_999");

        let vault = VaultBackend::create_with_params(&vault_path, master.clone(), fast_params())
            .expect("create vault");
        vault
            .set("conn:123:mysql_password", &secret_val)
            .expect("set secret");
        assert_eq!(
            vault
                .get("conn:123:mysql_password")
                .expect("get")
                .map(|s| s.expose_secret().to_string()),
            Some("mysql_super_secret_pw_999".to_string())
        );

        let raw_bytes = fs::read(&vault_path).expect("read raw");
        let needle = b"mysql_super_secret_pw_999";
        assert!(!raw_bytes.windows(needle.len()).any(|w| w == needle));

        let reopened = VaultBackend::unlock(&vault_path, master).expect("unlock");
        assert_eq!(
            reopened
                .get("conn:123:mysql_password")
                .expect("get reopened")
                .map(|s| s.expose_secret().to_string()),
            Some("mysql_super_secret_pw_999".to_string())
        );

        reopened.delete("conn:123:mysql_password").expect("delete");
        assert!(reopened
            .get("conn:123:mysql_password")
            .expect("get after delete")
            .is_none());
    }

    #[test]
    fn wrong_master_password_returns_bad_master_password() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("secrets.vault");
        let vault = VaultBackend::create_with_params(
            &vault_path,
            SecretString::from("correct-password"),
            fast_params(),
        )
        .expect("create");
        vault
            .set("conn:1:mysql_password", &SecretString::from("db_pw"))
            .expect("set");

        let err = match VaultBackend::unlock(&vault_path, SecretString::from("wrong-password")) {
            Ok(_) => panic!("expected bad master password error"),
            Err(e) => e,
        };
        assert_eq!(err.code, ErrorCode::SecretBadMasterPassword);
    }

    #[test]
    fn tampered_ciphertext_fails_gcm_tag() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("secrets.vault");
        let master = SecretString::from("master");
        let vault = VaultBackend::create_with_params(&vault_path, master.clone(), fast_params())
            .expect("create");
        vault
            .set("conn:1:mysql_password", &SecretString::from("db_pw"))
            .expect("set");

        let mut bytes = fs::read(&vault_path).expect("read");
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        fs::write(&vault_path, &bytes).expect("write tampered");

        let err = match VaultBackend::unlock(&vault_path, master) {
            Ok(_) => panic!("expected decryption failure"),
            Err(e) => e,
        };
        assert_eq!(err.code, ErrorCode::SecretBadMasterPassword);
    }

    #[test]
    fn corrupt_header_returns_vault_corrupted() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("secrets.vault");
        fs::write(&vault_path, b"BAD!").expect("write");

        let err = match VaultBackend::unlock(&vault_path, SecretString::from("pw")) {
            Ok(_) => panic!("expected corrupted error"),
            Err(e) => e,
        };
        assert_eq!(err.code, ErrorCode::SecretVaultCorrupted);
    }

    #[test]
    fn production_argon2id_params_create_and_unlock() {
        let dir = tempfile::tempdir().expect("tempdir");
        let vault_path = dir.path().join("prod.vault");
        let master = SecretString::from("prod-master");
        let vault = VaultBackend::create(&vault_path, master.clone()).expect("create prod");
        vault
            .set("conn:p:mysql_password", &SecretString::from("secret"))
            .expect("set");
        let unlocked = VaultBackend::unlock(&vault_path, master).expect("unlock prod");
        assert!(unlocked.has("conn:p:mysql_password").expect("has"));
    }
}
