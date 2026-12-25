//! P0-T05 technical spike verifying `mysql_async`, `russh`, `KILL QUERY`, and `keyring`
//! against QueryForge Docker fixtures (`mysql80`, `mysql84`, `mariadb11`, `sshd`).

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use futures_util::StreamExt;
use mysql_async::prelude::*;
use mysql_async::{Conn, OptsBuilder, Row, SslOpts};
use russh::client::{self, AuthResult};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKey, load_secret_key};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct SpikeSshHandler {
    saw_host_key: Arc<std::sync::atomic::AtomicBool>,
}

impl client::Handler for SpikeSshHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKey,
    ) -> std::result::Result<bool, Self::Error> {
        let fp = server_public_key.fingerprint(HashAlg::Sha256);
        println!("  [SSH] Server host key fingerprint: {fp}");
        self.saw_host_key
            .store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(true)
    }
}

fn mysql_opts(port: u16, use_tls: bool) -> OptsBuilder {
    let mut builder = OptsBuilder::default()
        .ip_or_hostname("127.0.0.1")
        .tcp_port(port)
        .user(Some("root"))
        .pass(Some("qf_root_pass"))
        .db_name(Some("qf_test"));

    if use_tls {
        builder = builder.ssl_opts(SslOpts::default().with_danger_accept_invalid_certs(true));
    } else {
        builder = builder.ssl_opts(None::<SslOpts>);
    }
    builder
}

async fn check_auth_and_tls() -> Result<()> {
    println!("1. Auth & TLS checks (MySQL 8.0, MySQL 8.4, MariaDB 11):");

    for (label, port, tls) in [
        ("MySQL 8.0 (TLS)", 33080, true),
        ("MySQL 8.0 (non-TLS caching_sha2)", 33080, false),
        ("MySQL 8.4 (TLS)", 33084, true),
        ("MySQL 8.4 (non-TLS caching_sha2)", 33084, false),
        ("MariaDB 11 (non-TLS)", 33110, false),
    ] {
        let mut conn = Conn::new(mysql_opts(port, tls))
            .await
            .with_context(|| format!("connect failed for {label}"))?;
        let version: Option<String> = conn.query_first("SELECT VERSION()").await?;
        println!("  [OK] {label}: VERSION() = {}", version.unwrap_or_default());
        conn.disconnect().await?;
    }

    Ok(())
}

async fn check_streaming_1m_rows() -> Result<()> {
    println!("2. Streaming 1,000,000 rows via query_iter (MySQL 8.4):");
    let mut conn = Conn::new(mysql_opts(33084, false)).await?;

    // Generate 1,000,000 rows server-side without slow disk table creation:
    // 1000 x 1000 cross join of a 1000-row CTE.
    let sql = r#"
        WITH RECURSIVE d(n) AS (
            SELECT 0
            UNION ALL
            SELECT n + 1 FROM d WHERE n < 999
        )
        SELECT a.n * 1000 + b.n AS id, CONCAT('row-', a.n, '-', b.n) AS label
        FROM d a CROSS JOIN d b
    "#;

    let t0 = Instant::now();
    let mut result = conn.query_iter(sql).await?;
    let mut count: u64 = 0;

    if let Some(mut stream) = result.stream::<Row>().await? {
        while let Some(row_res) = stream.next().await {
            let _row = row_res?;
            count += 1;
        }
    }
    drop(result);
    let elapsed = t0.elapsed();
    ensure!(count == 1_000_000, "expected 1,000,000 rows, got {count}");
    let rps = (count as f64) / elapsed.as_secs_f64();
    println!(
        "  [OK] Streamed {count} rows in {:.2} ms ({:.0} rows/sec)",
        elapsed.as_secs_f64() * 1000.0,
        rps
    );
    conn.disconnect().await?;
    Ok(())
}

async fn check_multi_result_set() -> Result<()> {
    println!("3. Multi-result-set CALL qf_test.sp_customer_orders:");
    let mut conn = Conn::new(mysql_opts(33084, false)).await?;
    conn.query_drop("SET @min = 0.00").await?;

    let mut res = conn
        .query_iter("CALL qf_test.sp_customer_orders(1, @cnt, @min)")
        .await?;

    let mut set_idx = 0usize;
    while !res.is_empty() {
        let rows: Vec<Row> = res.collect().await?;
        set_idx += 1;
        println!("  [OK] Result set #{set_idx}: {} row(s)", rows.len());
    }
    drop(res);

    let out_cnt: Option<i64> = conn.query_first("SELECT @cnt").await?;
    println!("  [OK] OUT @cnt = {:?}", out_cnt);
    ensure!(set_idx >= 2, "expected at least 2 result sets, got {set_idx}");
    conn.disconnect().await?;
    Ok(())
}

async fn check_kill_query() -> Result<()> {
    println!("4. Safe query cancellation via KILL QUERY <conn_id>:");
    let mut conn_a = Conn::new(mysql_opts(33084, false)).await?;
    let mut conn_b = Conn::new(mysql_opts(33084, false)).await?;

    let conn_a_id = conn_a.id();
    println!("  [INFO] conn_a.id() = {conn_a_id}");

    let kill_task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        conn_b
            .query_drop(format!("KILL QUERY {conn_a_id}"))
            .await?;
        conn_b.disconnect().await?;
        Ok::<(), anyhow::Error>(())
    });

    // Note: MySQL's SLEEP() handles KILL QUERY by returning 1 instead of ER_QUERY_INTERRUPTED (1317),
    // so we run a heavy cross-join query to verify real ER_QUERY_INTERRUPTED (1317) behavior.
    let long_sql = r#"
        WITH RECURSIVE d(n) AS (
            SELECT 0 UNION ALL SELECT n + 1 FROM d WHERE n < 999
        )
        SELECT COUNT(*) FROM d a CROSS JOIN d b CROSS JOIN d c
    "#;
    let err = conn_a
        .query_drop(long_sql)
        .await
        .expect_err("long query should be interrupted by KILL QUERY");

    kill_task.await??;

    match &err {
        mysql_async::Error::Server(server_err) => {
            println!(
                "  [OK] conn_a interrupted with MySQL error code {}: {}",
                server_err.code, server_err.message
            );
            ensure!(
                server_err.code == 1317,
                "expected error code 1317, got {}",
                server_err.code
            );
        }
        other => anyhow::bail!("expected Server error 1317, got: {other:?}"),
    }

    let one: Option<u8> = conn_a.query_first("SELECT 1").await?;
    ensure!(one == Some(1), "conn_a should still be reusable after KILL QUERY");
    println!("  [OK] conn_a reused after KILL QUERY: SELECT 1 -> {one:?}");
    conn_a.disconnect().await?;
    Ok(())
}

async fn check_ssh_tunnel() -> Result<()> {
    println!("5. SSH tunnel via russh (password + ed25519 key + MySQL over tunnel):");
    let ssh_addr: SocketAddr = "127.0.0.1:2222".parse()?;

    // 5a. Password auth
    {
        let config = Arc::new(client::Config::default());
        let saw = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut session = client::connect(
            config,
            ssh_addr,
            SpikeSshHandler {
                saw_host_key: saw.clone(),
            },
        )
        .await?;
        let auth = session.authenticate_password("qf_ssh", "qf_ssh_pass").await?;
        ensure!(matches!(auth, AuthResult::Success), "SSH password auth failed");
        ensure!(
            saw.load(std::sync::atomic::Ordering::SeqCst),
            "host key callback did not fire"
        );
        println!("  [OK] SSH password auth succeeded");
        session
            .disconnect(russh::Disconnect::ByApplication, "", "en")
            .await?;
    }

    // 5b. Ed25519 key auth + local port forward -> MySQL 8.4
    let key_path = Path::new("tests/fixtures/ssh/id_ed25519");
    let key_pair = load_secret_key(key_path, None)
        .with_context(|| format!("failed to load SSH key at {}", key_path.display()))?;

    let config = Arc::new(client::Config::default());
    let saw = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut session = client::connect(
        config,
        ssh_addr,
        SpikeSshHandler {
            saw_host_key: saw,
        },
    )
    .await?;

    let auth = session
        .authenticate_publickey(
            "qf_ssh",
            PrivateKeyWithHashAlg::new(Arc::new(key_pair), None),
        )
        .await?;
    ensure!(matches!(auth, AuthResult::Success), "SSH ed25519 auth failed");
    println!("  [OK] SSH ed25519 key auth succeeded");

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let local_addr = listener.local_addr()?;

    let session = Arc::new(session);
    let session_fwd = Arc::clone(&session);
    let fwd_task = tokio::spawn(async move {
        if let Ok((mut tcp_stream, peer)) = listener.accept().await {
            let channel = session_fwd
                .channel_open_direct_tcpip("mysql84", 3306, &peer.ip().to_string(), peer.port() as u32)
                .await?;
            let mut ch_stream = channel.into_stream();
            let (mut tr, mut tw) = tcp_stream.split();
            let (mut cr, mut cw) = tokio::io::split(&mut ch_stream);
            let _ = tokio::join!(
                async {
                    let mut buf = [0u8; 16384];
                    loop {
                        let n = tr.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        cw.write_all(&buf[..n]).await?;
                    }
                    cw.shutdown().await?;
                    Ok::<(), anyhow::Error>(())
                },
                async {
                    let mut buf = [0u8; 16384];
                    loop {
                        let n = cr.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        tw.write_all(&buf[..n]).await?;
                    }
                    tw.shutdown().await?;
                    Ok::<(), anyhow::Error>(())
                }
            );
        }
        Ok::<(), anyhow::Error>(())
    });

    let mut conn = Conn::new(mysql_opts(local_addr.port(), false)).await?;
    let ver: Option<String> = conn.query_first("SELECT VERSION()").await?;
    println!("  [OK] MySQL over SSH tunnel VERSION() = {}", ver.unwrap_or_default());
    conn.disconnect().await?;
    let _ = fwd_task.await;
    session
        .disconnect(russh::Disconnect::ByApplication, "", "en")
        .await?;
    Ok(())
}

fn check_keyring() -> Result<()> {
    println!("6. OS Keyring probe (Windows Credential Manager):");
    let entry = keyring::Entry::new("QueryForge-Spike", "probe")?;
    entry.set_password("qf_spike_secret_123")?;
    let got = entry.get_password()?;
    ensure!(got == "qf_spike_secret_123", "keyring value mismatch");
    entry.delete_credential()?;
    println!("  [OK] Keyring set/get/delete round-trip succeeded");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    check_auth_and_tls().await?;
    check_streaming_1m_rows().await?;
    check_multi_result_set().await?;
    check_kill_query().await?;
    check_ssh_tunnel().await?;
    check_keyring()?;
    println!("\nALL P0-T05 SPIKE CHECKS PASSED.");
    Ok(())
}
