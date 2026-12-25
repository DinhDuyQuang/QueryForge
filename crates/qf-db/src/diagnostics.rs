//! Step-by-step connection diagnostics (`P3-T07`) and monotonic progress reporting (`P3-T08`).

use crate::config::{ConnectionConfig, ConnectionMethod, ConnectionSecrets};
use crate::mysql::{connect_mysql, map_mysql_async_error, ServerInfo};
use crate::ssh::{HostKeyVerifier, SshTunnel};
use mysql_async::prelude::Queryable;
use qf_core::error::{AppError, ErrorCode, SourceKind};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

/// Status of an individual diagnostic step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TestStepStatus {
    Passed,
    Failed,
    Skipped,
}

/// Timed result of a single diagnostic step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TestStepResult {
    pub step: String,
    pub status: TestStepStatus,
    pub duration_ms: u64,
    pub error: Option<AppError>,
}

/// Full diagnostic report returned by `test_connection`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TestReport {
    pub success: bool,
    pub steps: Vec<TestStepResult>,
    pub server_info: Option<ServerInfo>,
    pub summary_error: Option<AppError>,
}

/// Progress callback invoked monotonically from 0..=100.
pub type ProgressCallback<'a> = &'a mut (dyn FnMut(u8, &str) + Send);

fn elapsed_ms(t0: Instant) -> u64 {
    u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Runs a complete, cancellable step-by-step diagnostic test using a temporary
/// connection (and temporary SSH tunnel if configured), closing all sockets before returning.
pub async fn test_connection(
    config: &ConnectionConfig,
    secrets: &ConnectionSecrets,
    verifier: Arc<dyn HostKeyVerifier>,
    cancel: CancellationToken,
    mut on_progress: Option<ProgressCallback<'_>>,
) -> TestReport {
    let mut steps = Vec::new();
    let is_ssh = config.method == ConnectionMethod::TcpOverSsh;

    let mut report_progress = |pct: u8, label: &str| {
        if let Some(cb) = on_progress.as_deref_mut() {
            cb(pct, label);
        }
    };

    let mut tunnel: Option<SshTunnel> = None;
    let mut endpoint_override: Option<(String, u16)> = None;

    if is_ssh {
        let Some(ssh) = config.ssh.as_ref() else {
            let err =
                AppError::validation(ErrorCode::ValidationRequired, "ssh", "Missing SSH config");
            steps.push(TestStepResult {
                step: "ssh_config".to_string(),
                status: TestStepStatus::Failed,
                duration_ms: 0,
                error: Some(err.clone()),
            });
            return TestReport {
                success: false,
                steps,
                server_info: None,
                summary_error: Some(err),
            };
        };

        // Step 1: SSH DNS + TCP
        report_progress(10, "ssh_tcp");
        let t_dns = Instant::now();
        let ssh_addr = format!("{}:{}", ssh.host.trim(), ssh.port);
        match tokio::net::lookup_host(ssh_addr.as_str()).await {
            Ok(mut addrs) => {
                if addrs.next().is_some() {
                    steps.push(TestStepResult {
                        step: "ssh_dns_tcp".to_string(),
                        status: TestStepStatus::Passed,
                        duration_ms: elapsed_ms(t_dns),
                        error: None,
                    });
                } else {
                    let err = AppError::new(ErrorCode::ConnHostUnreachable, SourceKind::Ssh)
                        .with_detail(format!("Cannot resolve SSH host {ssh_addr}"));
                    steps.push(TestStepResult {
                        step: "ssh_dns_tcp".to_string(),
                        status: TestStepStatus::Failed,
                        duration_ms: elapsed_ms(t_dns),
                        error: Some(err.clone()),
                    });
                    return TestReport {
                        success: false,
                        steps,
                        server_info: None,
                        summary_error: Some(err),
                    };
                }
            }
            Err(_) => {
                let err = AppError::new(ErrorCode::ConnHostUnreachable, SourceKind::Ssh)
                    .with_detail(format!("Cannot resolve SSH host {ssh_addr}"));
                steps.push(TestStepResult {
                    step: "ssh_dns_tcp".to_string(),
                    status: TestStepStatus::Failed,
                    duration_ms: elapsed_ms(t_dns),
                    error: Some(err.clone()),
                });
                return TestReport {
                    success: false,
                    steps,
                    server_info: None,
                    summary_error: Some(err),
                };
            }
        }

        // Step 2: SSH Handshake + Auth
        report_progress(25, "ssh_auth");
        let t_ssh = Instant::now();
        match SshTunnel::connect(
            ssh,
            secrets,
            config.mysql.host.trim(),
            config.mysql.port,
            verifier,
            cancel.clone(),
        )
        .await
        {
            Ok(tun) => {
                steps.push(TestStepResult {
                    step: "ssh_handshake_auth".to_string(),
                    status: TestStepStatus::Passed,
                    duration_ms: elapsed_ms(t_ssh),
                    error: None,
                });

                // Step 3: Probe direct-tcpip forward
                report_progress(45, "ssh_forward");
                let t_fwd = Instant::now();
                if let Err(err) = tun
                    .probe_forward(config.mysql.host.trim(), config.mysql.port)
                    .await
                {
                    steps.push(TestStepResult {
                        step: "ssh_forward".to_string(),
                        status: TestStepStatus::Failed,
                        duration_ms: elapsed_ms(t_fwd),
                        error: Some(err.clone()),
                    });
                    tun.close().await;
                    return TestReport {
                        success: false,
                        steps,
                        server_info: None,
                        summary_error: Some(err),
                    };
                }
                steps.push(TestStepResult {
                    step: "ssh_forward".to_string(),
                    status: TestStepStatus::Passed,
                    duration_ms: elapsed_ms(t_fwd),
                    error: None,
                });

                let local = tun.local_addr();
                endpoint_override = Some((local.ip().to_string(), local.port()));
                tunnel = Some(tun);
            }
            Err(err) => {
                steps.push(TestStepResult {
                    step: "ssh_handshake_auth".to_string(),
                    status: TestStepStatus::Failed,
                    duration_ms: elapsed_ms(t_ssh),
                    error: Some(err.clone()),
                });
                return TestReport {
                    success: false,
                    steps,
                    server_info: None,
                    summary_error: Some(err),
                };
            }
        }
    } else {
        // Direct TCP DNS/Socket probe
        report_progress(20, "mysql_tcp");
        let t_tcp = Instant::now();
        let mysql_addr = format!("{}:{}", config.mysql.host.trim(), config.mysql.port);
        match tokio::time::timeout(
            std::time::Duration::from_secs(5),
            tokio::net::TcpStream::connect(mysql_addr.as_str()),
        )
        .await
        {
            Ok(Ok(stream)) => {
                drop(stream);
                steps.push(TestStepResult {
                    step: "mysql_dns_tcp".to_string(),
                    status: TestStepStatus::Passed,
                    duration_ms: elapsed_ms(t_tcp),
                    error: None,
                });
            }
            Ok(Err(io_err)) => {
                let err = map_mysql_async_error(&mysql_async::Error::Io(mysql_async::IoError::Io(
                    io_err,
                )));
                steps.push(TestStepResult {
                    step: "mysql_dns_tcp".to_string(),
                    status: TestStepStatus::Failed,
                    duration_ms: elapsed_ms(t_tcp),
                    error: Some(err.clone()),
                });
                return TestReport {
                    success: false,
                    steps,
                    server_info: None,
                    summary_error: Some(err),
                };
            }
            Err(_) => {
                let err = AppError::new(ErrorCode::ConnTimeout, SourceKind::Connection)
                    .with_detail(format!("TCP connect to {mysql_addr} timed out"));
                steps.push(TestStepResult {
                    step: "mysql_dns_tcp".to_string(),
                    status: TestStepStatus::Failed,
                    duration_ms: elapsed_ms(t_tcp),
                    error: Some(err.clone()),
                });
                return TestReport {
                    success: false,
                    steps,
                    server_info: None,
                    summary_error: Some(err),
                };
            }
        }
    }

    if cancel.is_cancelled() {
        if let Some(tun) = tunnel {
            tun.close().await;
        }
        let err = AppError::new(ErrorCode::TaskCancelled, SourceKind::Task);
        return TestReport {
            success: false,
            steps,
            server_info: None,
            summary_error: Some(err),
        };
    }

    // MySQL Handshake + TLS + Auth + Default Schema
    report_progress(75, "mysql_auth");
    let t_mysql = Instant::now();
    let ep_ref = endpoint_override.as_ref().map(|(h, p)| (h.as_str(), *p));

    let (mut conn, server_info) = match connect_mysql(config, secrets, ep_ref, true).await {
        Ok(res) => {
            steps.push(TestStepResult {
                step: "mysql_tls_auth_schema".to_string(),
                status: TestStepStatus::Passed,
                duration_ms: elapsed_ms(t_mysql),
                error: None,
            });
            res
        }
        Err(err) => {
            steps.push(TestStepResult {
                step: "mysql_tls_auth_schema".to_string(),
                status: TestStepStatus::Failed,
                duration_ms: elapsed_ms(t_mysql),
                error: Some(err.clone()),
            });
            if let Some(tun) = tunnel {
                tun.close().await;
            }
            return TestReport {
                success: false,
                steps,
                server_info: None,
                summary_error: Some(err),
            };
        }
    };

    // Check basic privileges (SHOW GRANTS)
    report_progress(95, "mysql_grants");
    let t_grants = Instant::now();
    match conn.query_drop("SHOW GRANTS FOR CURRENT_USER()").await {
        Ok(()) => {
            steps.push(TestStepResult {
                step: "mysql_grants".to_string(),
                status: TestStepStatus::Passed,
                duration_ms: elapsed_ms(t_grants),
                error: None,
            });
        }
        Err(e) => {
            let err = map_mysql_async_error(&e);
            steps.push(TestStepResult {
                step: "mysql_grants".to_string(),
                status: TestStepStatus::Failed,
                duration_ms: elapsed_ms(t_grants),
                error: Some(err),
            });
        }
    }

    let _ = conn.disconnect().await;
    if let Some(tun) = tunnel {
        tun.close().await;
    }

    report_progress(100, "done");
    TestReport {
        success: true,
        steps,
        server_info: Some(server_info),
        summary_error: None,
    }
}
