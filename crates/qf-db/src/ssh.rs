//! Pure-Rust SSH tunnel (`russh`) with host key verification (TOFU + MITM guard)
//! and loopback local port forwarding (`P3-T05`).

use crate::config::{ConnectionSecrets, SshAuth, SshConfig};
use qf_core::error::{AppError, ErrorCode, SourceKind};
use russh::client::{self, AuthResult, Handle};
use russh::keys::{load_secret_key, HashAlg, PrivateKeyWithHashAlg, PublicKey};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Default SSH connect timeout (15 s).
pub const SSH_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Result of checking a presented SSH server host key against known hosts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostKeyDecision {
    Trusted,
    Unknown,
    Mismatch { expected: String },
}

/// Callback interface for verifying SSH host keys (backed by `qf-store::known_hosts`).
pub trait HostKeyVerifier: Send + Sync {
    fn verify(&self, host: &str, port: u16, key_type: &str, fingerprint: &str) -> HostKeyDecision;
}

/// Permissive verifier used only in tests that explicitly opt into trusting any key.
#[derive(Debug, Default)]
pub struct TrustAnyHostKey;

impl HostKeyVerifier for TrustAnyHostKey {
    fn verify(
        &self,
        _host: &str,
        _port: u16,
        _key_type: &str,
        _fingerprint: &str,
    ) -> HostKeyDecision {
        HostKeyDecision::Trusted
    }
}

#[derive(Debug, Clone)]
struct ObservedHostKey {
    key_type: String,
    fingerprint: String,
    decision: HostKeyDecision,
}

struct TunnelSshHandler {
    host: String,
    port: u16,
    verifier: Arc<dyn HostKeyVerifier>,
    observed: Arc<Mutex<Option<ObservedHostKey>>>,
}

impl client::Handler for TunnelSshHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKey,
    ) -> Result<bool, Self::Error> {
        let key_type = server_public_key.algorithm().as_str().to_string();
        let fingerprint = server_public_key.fingerprint(HashAlg::Sha256).to_string();
        let decision = self
            .verifier
            .verify(&self.host, self.port, &key_type, &fingerprint);

        let accepted = matches!(decision, HostKeyDecision::Trusted);
        if let Ok(mut guard) = self.observed.lock() {
            *guard = Some(ObservedHostKey {
                key_type,
                fingerprint,
                decision,
            });
        }
        Ok(accepted)
    }
}

/// Active SSH tunnel forwarding `127.0.0.1:<local_port>` to `target_host:target_port`.
pub struct SshTunnel {
    local_addr: SocketAddr,
    session: Arc<Handle<TunnelSshHandler>>,
    cancel: CancellationToken,
    accept_task: Option<JoinHandle<()>>,
}

impl SshTunnel {
    /// Returns the loopback address (`127.0.0.1:<ephemeral_port>`) that MySQL should connect to.
    #[must_use]
    pub const fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Connects to the SSH server, verifies the host key, authenticates, and starts
    /// the local loopback TCP forwarder.
    ///
    /// # Errors
    /// Returns [`AppError`] (`Ssh.*`, `Io.*`, or `Task.Cancelled`).
    pub async fn connect(
        ssh: &SshConfig,
        secrets: &ConnectionSecrets,
        target_host: &str,
        target_port: u16,
        verifier: Arc<dyn HostKeyVerifier>,
        cancel: CancellationToken,
    ) -> Result<Self, AppError> {
        if cancel.is_cancelled() {
            return Err(AppError::new(ErrorCode::TaskCancelled, SourceKind::Task));
        }

        let addr_str = format!("{}:{}", ssh.host.trim(), ssh.port);
        let config = Arc::new(client::Config {
            keepalive_interval: Some(Duration::from_secs(30)),
            keepalive_max: 3,
            ..Default::default()
        });

        let observed = Arc::new(Mutex::new(None));
        let handler = TunnelSshHandler {
            host: ssh.host.trim().to_string(),
            port: ssh.port,
            verifier,
            observed: Arc::clone(&observed),
        };

        let connect_fut = client::connect(config, addr_str.as_str(), handler);
        let mut session = tokio::select! {
            _ = cancel.cancelled() => {
                return Err(AppError::new(ErrorCode::TaskCancelled, SourceKind::Task));
            }
            res = tokio::time::timeout(SSH_CONNECT_TIMEOUT, connect_fut) => {
                match res {
                    Ok(Ok(sess)) => sess,
                    Ok(Err(err)) => return Err(map_ssh_connect_error(&err, &observed)),
                    Err(_) => {
                        return Err(AppError::new(ErrorCode::ConnTimeout, SourceKind::Ssh)
                            .with_detail(format!(
                                "SSH connection to {addr_str} timed out after {}s",
                                SSH_CONNECT_TIMEOUT.as_secs()
                            )));
                    }
                }
            }
        };

        authenticate_ssh(&mut session, ssh, secrets).await?;

        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| {
            AppError::new(ErrorCode::SshChannelFailed, SourceKind::Ssh).with_detail(e.to_string())
        })?;
        let local_addr = listener.local_addr().map_err(|e| {
            AppError::new(ErrorCode::SshChannelFailed, SourceKind::Ssh).with_detail(e.to_string())
        })?;

        let session = Arc::new(session);
        let fwd_cancel = cancel.child_token();
        let task_cancel = fwd_cancel.clone();
        let task_session = Arc::clone(&session);
        let fwd_host = target_host.to_string();

        let accept_task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = task_cancel.cancelled() => break,
                    accept_res = listener.accept() => {
                        let Ok((tcp_stream, peer)) = accept_res else {
                            break;
                        };
                        let sess = Arc::clone(&task_session);
                        let host = fwd_host.clone();
                        tokio::spawn(async move {
                            let _ = forward_connection(sess, tcp_stream, &host, target_port, peer).await;
                        });
                    }
                }
            }
        });

        Ok(Self {
            local_addr,
            session,
            cancel: fwd_cancel,
            accept_task: Some(accept_task),
        })
    }

    /// Verifies that opening a `direct-tcpip` forwarding channel to `target_host:target_port`
    /// succeeds (used by diagnostics to verify `AllowTcpForwarding` and target reachability).
    ///
    /// # Errors
    /// Returns `Ssh.ChannelFailed` if forwarding is rejected or target is unreachable.
    pub async fn probe_forward(&self, target_host: &str, target_port: u16) -> Result<(), AppError> {
        let ch = self
            .session
            .channel_open_direct_tcpip(target_host, u32::from(target_port), "127.0.0.1", 0)
            .await
            .map_err(|e| {
                AppError::new(ErrorCode::SshChannelFailed, SourceKind::Ssh).with_detail(format!(
                    "direct-tcpip to {target_host}:{target_port} failed: {e}"
                ))
            })?;
        let _ = ch.close().await;
        Ok(())
    }

    /// Closes the local listener and SSH session cleanly.
    pub async fn close(mut self) {
        self.cancel.cancel();
        if let Some(handle) = self.accept_task.take() {
            handle.abort();
            let _ = handle.await;
        }
        let _ = self
            .session
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await;
    }
}

async fn forward_connection(
    session: Arc<Handle<TunnelSshHandler>>,
    mut tcp_stream: tokio::net::TcpStream,
    target_host: &str,
    target_port: u16,
    peer: SocketAddr,
) -> Result<(), AppError> {
    let channel = session
        .channel_open_direct_tcpip(
            target_host,
            u32::from(target_port),
            &peer.ip().to_string(),
            u32::from(peer.port()),
        )
        .await
        .map_err(|e| {
            AppError::new(ErrorCode::SshChannelFailed, SourceKind::Ssh).with_detail(e.to_string())
        })?;

    let mut ch_stream = channel.into_stream();
    let (mut tr, mut tw) = tcp_stream.split();
    let (mut cr, mut cw) = tokio::io::split(&mut ch_stream);

    let _ = tokio::join!(
        async {
            let mut buf = [0u8; 16384];
            loop {
                let n = match tr.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                if cw.write_all(&buf[..n]).await.is_err() {
                    break;
                }
            }
            let _ = cw.shutdown().await;
        },
        async {
            let mut buf = [0u8; 16384];
            loop {
                let n = match cr.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                if tw.write_all(&buf[..n]).await.is_err() {
                    break;
                }
            }
            let _ = tw.shutdown().await;
        }
    );

    Ok(())
}

async fn authenticate_ssh(
    session: &mut Handle<TunnelSshHandler>,
    ssh: &SshConfig,
    secrets: &ConnectionSecrets,
) -> Result<(), AppError> {
    let username = ssh.username.trim();
    match &ssh.auth {
        SshAuth::Password => {
            let pwd = secrets
                .ssh_password
                .as_ref()
                .map(|s| s.expose_secret())
                .unwrap_or("");
            let res = session
                .authenticate_password(username, pwd)
                .await
                .map_err(|e| {
                    AppError::new(ErrorCode::SshAuthFailed, SourceKind::Ssh)
                        .with_detail(e.to_string())
                })?;
            if !matches!(res, AuthResult::Success) {
                return Err(AppError::new(ErrorCode::SshAuthFailed, SourceKind::Ssh)
                    .with_detail("SSH password authentication rejected"));
            }
        }
        SshAuth::KeyFile { path } | SshAuth::KeyFileWithPassphrase { path } => {
            let key_path = Path::new(path.trim());
            if !key_path.is_file() {
                return Err(AppError::new(ErrorCode::IoNotFound, SourceKind::Io)
                    .with_detail(format!("SSH key not found: {}", key_path.display())));
            }
            let passphrase = match &ssh.auth {
                SshAuth::KeyFileWithPassphrase { .. } => secrets
                    .ssh_key_passphrase
                    .as_ref()
                    .map(|s| s.expose_secret()),
                _ => None,
            };
            let key_pair = load_secret_key(key_path, passphrase).map_err(|e| {
                let msg = e.to_string();
                let lower = msg.to_ascii_lowercase();
                if lower.contains("encrypted")
                    || lower.contains("passphrase")
                    || lower.contains("decrypt")
                {
                    AppError::new(ErrorCode::SshPassphraseRequired, SourceKind::Ssh)
                        .with_detail("SSH private key requires a valid passphrase")
                } else {
                    AppError::new(ErrorCode::SshKeyInvalid, SourceKind::Ssh).with_detail(msg)
                }
            })?;

            let hash_alg = session
                .best_supported_rsa_hash()
                .await
                .ok()
                .flatten()
                .flatten();

            let res = session
                .authenticate_publickey(
                    username,
                    PrivateKeyWithHashAlg::new(Arc::new(key_pair), hash_alg),
                )
                .await
                .map_err(|e| {
                    AppError::new(ErrorCode::SshAuthFailed, SourceKind::Ssh)
                        .with_detail(e.to_string())
                })?;
            if !matches!(res, AuthResult::Success) {
                return Err(AppError::new(ErrorCode::SshAuthFailed, SourceKind::Ssh)
                    .with_detail("SSH public key authentication rejected"));
            }
        }
    }
    Ok(())
}

fn map_ssh_connect_error(
    err: &russh::Error,
    observed: &Arc<Mutex<Option<ObservedHostKey>>>,
) -> AppError {
    if let Ok(guard) = observed.lock() {
        if let Some(obs) = guard.as_ref() {
            match &obs.decision {
                HostKeyDecision::Unknown => {
                    return AppError::new(ErrorCode::SshHostKeyUnknown, SourceKind::Ssh)
                        .with_param("key_type", obs.key_type.clone())
                        .with_param("fingerprint", obs.fingerprint.clone())
                        .with_detail(format!(
                            "Unknown host key ({}): {}",
                            obs.key_type, obs.fingerprint
                        ));
                }
                HostKeyDecision::Mismatch { expected } => {
                    return AppError::new(ErrorCode::SshHostKeyMismatch, SourceKind::Ssh)
                        .with_param("key_type", obs.key_type.clone())
                        .with_param("fingerprint", obs.fingerprint.clone())
                        .with_param("expected", expected.clone())
                        .with_detail(format!(
                            "Host key mismatch! Expected {expected}, got {}",
                            obs.fingerprint
                        ));
                }
                HostKeyDecision::Trusted => {}
            }
        }
    }

    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if lower.contains("refused") {
        AppError::new(ErrorCode::ConnRefused, SourceKind::Ssh).with_detail(msg)
    } else if lower.contains("timed out") {
        AppError::new(ErrorCode::ConnTimeout, SourceKind::Ssh).with_detail(msg)
    } else if lower.contains("no such host")
        || lower.contains("lookup")
        || lower.contains("unreachable")
    {
        AppError::new(ErrorCode::ConnHostUnreachable, SourceKind::Ssh).with_detail(msg)
    } else {
        AppError::new(ErrorCode::SshChannelFailed, SourceKind::Ssh).with_detail(msg)
    }
}
