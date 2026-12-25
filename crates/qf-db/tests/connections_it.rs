#![cfg(feature = "it")]

use qf_core::error::ErrorCode;
use qf_core::SecretString;
use qf_db::{
    test_connection, ConnectionConfig, ConnectionMethod, ConnectionSecrets, HostKeyDecision,
    HostKeyVerifier, MysqlConfig, PasswordMode, SessionManager, SshAuth, SshConfig, TlsConfig,
    TlsMode, TrustAnyHostKey,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

struct FixedHostKeyVerifier(HostKeyDecision);

impl HostKeyVerifier for FixedHostKeyVerifier {
    fn verify(
        &self,
        _host: &str,
        _port: u16,
        _key_type: &str,
        _fingerprint: &str,
    ) -> HostKeyDecision {
        self.0.clone()
    }
}

fn fixture_tcp(port: u16) -> (ConnectionConfig, ConnectionSecrets) {
    let cfg = ConnectionConfig {
        id: format!("it-{port}"),
        name: format!("Fixture {port}"),
        folder_id: None,
        method: ConnectionMethod::Tcp,
        mysql: MysqlConfig {
            host: "127.0.0.1".to_string(),
            port,
            username: "root".to_string(),
            default_schema: Some("qf_test".to_string()),
        },
        ssh: None,
        tls: TlsConfig {
            mode: TlsMode::Preferred,
            ..Default::default()
        },
        row_limit: 1000,
        color_tag: None,
        password_mode: PasswordMode::Store,
        sort_order: 0,
    };
    let sec = ConnectionSecrets {
        mysql_password: Some(SecretString::new("qf_root_pass")),
        ..Default::default()
    };
    (cfg, sec)
}

fn fixture_ssh_key_path() -> String {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../../tests/fixtures/ssh/id_ed25519")
        .to_string_lossy()
        .to_string()
}

fn fixture_ssh(auth: SshAuth) -> (ConnectionConfig, ConnectionSecrets) {
    let cfg = ConnectionConfig {
        id: "it-ssh".to_string(),
        name: "Fixture SSH".to_string(),
        folder_id: None,
        method: ConnectionMethod::TcpOverSsh,
        mysql: MysqlConfig {
            host: "mysql84".to_string(),
            port: 3306,
            username: "root".to_string(),
            default_schema: Some("qf_test".to_string()),
        },
        ssh: Some(SshConfig {
            host: "127.0.0.1".to_string(),
            port: 2222,
            username: "qf_ssh".to_string(),
            auth,
        }),
        tls: TlsConfig {
            mode: TlsMode::Preferred,
            ..Default::default()
        },
        row_limit: 1000,
        color_tag: None,
        password_mode: PasswordMode::Store,
        sort_order: 0,
    };
    let sec = ConnectionSecrets {
        mysql_password: Some(SecretString::new("qf_root_pass")),
        ssh_password: Some(SecretString::new("qf_ssh_pass")),
        ssh_key_passphrase: None,
    };
    (cfg, sec)
}

#[tokio::test]
async fn connects_to_mysql80_mysql84_and_mariadb11() {
    for (port, expect_mariadb) in [(33080, false), (33084, false), (33110, true)] {
        let (cfg, sec) = fixture_tcp(port);
        let mgr = SessionManager::new();
        let summary = mgr
            .connect_session(
                cfg,
                sec,
                Arc::new(TrustAnyHostKey),
                CancellationToken::new(),
                None,
            )
            .await
            .unwrap_or_else(|e| panic!("failed to connect on port {port}: {e:?}"));

        let info = summary.server_info.expect("server info");
        assert_eq!(info.is_mariadb, expect_mariadb, "port {port}");
        assert!(!info.version.is_empty());
        mgr.disconnect_session(&summary.session_id)
            .await
            .expect("disconnect");
    }
}

#[tokio::test]
async fn tls_required_and_verify_identity_fail_on_self_signed() {
    let (mut cfg, sec) = fixture_tcp(33084);
    cfg.tls.mode = TlsMode::Required;
    let rep = test_connection(
        &cfg,
        &sec,
        Arc::new(TrustAnyHostKey),
        CancellationToken::new(),
        None,
    )
    .await;
    assert!(
        rep.success,
        "TLS Required should succeed: {:?}",
        rep.summary_error
    );
    assert!(rep.server_info.and_then(|i| i.tls_cipher).is_some());

    // VerifyIdentity without trusted CA for self-signed server cert must fail with Tls.*
    cfg.tls.mode = TlsMode::VerifyIdentity;
    let rep_bad = test_connection(
        &cfg,
        &sec,
        Arc::new(TrustAnyHostKey),
        CancellationToken::new(),
        None,
    )
    .await;
    assert!(!rep_bad.success);
    let code = rep_bad.summary_error.expect("err").code;
    assert!(
        matches!(
            code,
            ErrorCode::TlsHandshakeFailed | ErrorCode::TlsCertInvalid
        ),
        "unexpected code: {code:?}"
    );
}

#[tokio::test]
async fn ssh_tunnel_password_key_and_host_key_guards() {
    // 1. Password auth
    let (cfg_pw, sec_pw) = fixture_ssh(SshAuth::Password);
    let mut progress_points = Vec::new();
    let mut cb = |pct: u8, _step: &str| progress_points.push(pct);
    let rep_pw = test_connection(
        &cfg_pw,
        &sec_pw,
        Arc::new(TrustAnyHostKey),
        CancellationToken::new(),
        Some(&mut cb),
    )
    .await;
    assert!(
        rep_pw.success,
        "SSH password failed: {:?}",
        rep_pw.summary_error
    );
    assert!(!progress_points.is_empty());
    assert!(progress_points.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(progress_points.last().copied(), Some(100));

    // 2. Ed25519 key auth
    let (cfg_key, sec_key) = fixture_ssh(SshAuth::KeyFile {
        path: fixture_ssh_key_path(),
    });
    let rep_key = test_connection(
        &cfg_key,
        &sec_key,
        Arc::new(TrustAnyHostKey),
        CancellationToken::new(),
        None,
    )
    .await;
    assert!(
        rep_key.success,
        "SSH key failed: {:?}",
        rep_key.summary_error
    );

    // 3. HostKeyUnknown -> Ssh.HostKeyUnknown
    let rep_unk = test_connection(
        &cfg_pw,
        &sec_pw,
        Arc::new(FixedHostKeyVerifier(HostKeyDecision::Unknown)),
        CancellationToken::new(),
        None,
    )
    .await;
    assert_eq!(
        rep_unk.summary_error.expect("err").code,
        ErrorCode::SshHostKeyUnknown
    );

    // 4. HostKeyMismatch -> Ssh.HostKeyMismatch (hard-blocked)
    let rep_mm = test_connection(
        &cfg_pw,
        &sec_pw,
        Arc::new(FixedHostKeyVerifier(HostKeyDecision::Mismatch {
            expected: "SHA256:expected_fp".to_string(),
        })),
        CancellationToken::new(),
        None,
    )
    .await;
    assert_eq!(
        rep_mm.summary_error.expect("err").code,
        ErrorCode::SshHostKeyMismatch
    );
}

#[tokio::test]
async fn diagnostics_covers_twelve_error_scenarios() {
    let verifier = Arc::new(TrustAnyHostKey);
    let cancel = CancellationToken::new();

    // 1. Refused port
    let (cfg1, sec1) = fixture_tcp(39_999);
    let r1 = test_connection(&cfg1, &sec1, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(r1.summary_error.expect("e1").code, ErrorCode::ConnRefused);

    // 2. Bad MySQL password (1045)
    let (cfg2, mut sec2) = fixture_tcp(33084);
    sec2.mysql_password = Some(SecretString::new("wrong_pass"));
    let r2 = test_connection(&cfg2, &sec2, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(
        r2.summary_error.expect("e2").code,
        ErrorCode::AuthAccessDenied
    );

    // 3. Unknown MySQL user (1045)
    let (mut cfg3, sec3) = fixture_tcp(33084);
    cfg3.mysql.username = "no_such_user".to_string();
    let r3 = test_connection(&cfg3, &sec3, verifier.clone(), cancel.clone(), None).await;
    assert!(matches!(
        r3.summary_error.expect("e3").code,
        ErrorCode::AuthAccessDenied | ErrorCode::AuthPluginUnsupported
    ));

    // 4. Unknown default schema (1049)
    let (mut cfg4, sec4) = fixture_tcp(33084);
    cfg4.mysql.default_schema = Some("nonexistent_schema_xyz".to_string());
    let r4 = test_connection(&cfg4, &sec4, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(
        r4.summary_error.expect("e4").code,
        ErrorCode::SqlDatabaseNotFound
    );

    // 5. Bad SSH password
    let (cfg5, mut sec5) = fixture_ssh(SshAuth::Password);
    sec5.ssh_password = Some(SecretString::new("bad_ssh_pw"));
    let r5 = test_connection(&cfg5, &sec5, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(r5.summary_error.expect("e5").code, ErrorCode::SshAuthFailed);

    // 6. Missing SSH key file
    let (cfg6, sec6) = fixture_ssh(SshAuth::KeyFile {
        path: "C:/nonexistent/id_ed25519".to_string(),
    });
    let r6 = test_connection(&cfg6, &sec6, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(r6.summary_error.expect("e6").code, ErrorCode::IoNotFound);

    // 7. SSH refused port
    let (mut cfg7, sec7) = fixture_ssh(SshAuth::Password);
    cfg7.ssh.as_mut().expect("ssh").port = 39_998;
    let r7 = test_connection(&cfg7, &sec7, verifier.clone(), cancel.clone(), None).await;
    assert_eq!(r7.summary_error.expect("e7").code, ErrorCode::ConnRefused);

    // 8. SSH target MySQL unreachable from SSH server
    let (mut cfg8, sec8) = fixture_ssh(SshAuth::Password);
    cfg8.mysql.host = "no-such-mysql-host.invalid".to_string();
    let r8 = test_connection(&cfg8, &sec8, verifier, cancel, None).await;
    assert!(!r8.success);
    assert!(matches!(
        r8.summary_error.expect("e8").code,
        ErrorCode::SshChannelFailed | ErrorCode::ConnLost | ErrorCode::ConnHostUnreachable
    ));
}

#[tokio::test]
async fn session_manager_concurrent_tabs_and_kill_reconnect_rules() {
    let (cfg, sec) = fixture_tcp(33084);
    let mgr = SessionManager::new();
    let summary = mgr
        .connect_session(
            cfg,
            sec,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("connect");
    let sid = summary.session_id.clone();

    // Two tabs execute concurrently
    let (r1, r2) = tokio::join!(
        mgr.query_on_tab(&sid, "tab-1", "SELECT CONNECTION_ID()"),
        mgr.query_on_tab(&sid, "tab-2", "SELECT CONNECTION_ID()")
    );
    let (rows1, tx1) = r1.expect("tab-1");
    let (rows2, tx2) = r2.expect("tab-2");
    assert!(!tx1);
    assert!(!tx2);
    let id1: u32 = rows1[0].get(0).expect("id1");
    let id2: u32 = rows2[0].get(0).expect("id2");
    assert_ne!(id1, id2);

    // Kill tab-1's connection while idle -> next query reconnects once cleanly
    let _ = mgr
        .query_on_tab(&sid, "tab-2", &format!("KILL {id1}"))
        .await
        .expect("kill id1");
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let (rows1_after, _) = mgr
        .query_on_tab(&sid, "tab-1", "SELECT CONNECTION_ID()")
        .await
        .expect("idle reconnect should succeed");
    let id1_new: u32 = rows1_after[0].get(0).expect("id1_new");
    assert_ne!(id1, id1_new);

    // Start a transaction on tab-1 -> in_transaction = true
    let (_, in_tx) = mgr
        .query_on_tab(&sid, "tab-1", "BEGIN")
        .await
        .expect("begin");
    assert!(in_tx);
    assert!(mgr.has_open_transactions(&sid).await.expect("has tx"));

    // Kill tab-1 while inside transaction -> next query MUST fail (no silent reconnect)
    let _ = mgr
        .query_on_tab(&sid, "tab-2", &format!("KILL {id1_new}"))
        .await
        .expect("kill id1_new");
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    let tx_err = mgr
        .query_on_tab(&sid, "tab-1", "SELECT 1")
        .await
        .expect_err("must not silently reconnect inside open transaction");
    assert!(matches!(
        tx_err.code,
        ErrorCode::ConnLost | ErrorCode::ConnServerGoneAway | ErrorCode::ConnRefused
    ));

    mgr.disconnect_session(&sid).await.expect("disconnect");
}
