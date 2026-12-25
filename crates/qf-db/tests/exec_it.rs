#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    CellValue, ConnectionConfig, ConnectionMethod, ConnectionSecrets, ExecOptions, MysqlConfig,
    PasswordMode, SessionManager, StatementStatus, TlsConfig, TlsMode, TrustAnyHostKey,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql84() -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: "exec-it".to_string(),
            name: "Exec IT".to_string(),
            folder_id: None,
            method: ConnectionMethod::Tcp,
            mysql: MysqlConfig {
                host: "127.0.0.1".to_string(),
                port: 33084,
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
        },
        ConnectionSecrets {
            mysql_password: Some(SecretString::new("qf_root_pass")),
            ..Default::default()
        },
    )
}

#[tokio::test]
async fn execute_100_mixed_statements_and_stored_proc() {
    let (cfg, sec) = fixture_mysql84();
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

    let mut script = String::from(
        "CREATE TEMPORARY TABLE tmp_exec_bench (id INT PRIMARY KEY AUTO_INCREMENT, val INT);\n",
    );
    for i in 1..=48 {
        script.push_str(&format!("INSERT INTO tmp_exec_bench (val) VALUES ({i});\n"));
    }
    for i in 1..=49 {
        script.push_str(&format!(
            "UPDATE tmp_exec_bench SET val = val + 1 WHERE id = {i};\n"
        ));
    }
    script.push_str("SELECT COUNT(*) AS cnt FROM tmp_exec_bench;\n");
    script.push_str("DROP TEMPORARY TABLE tmp_exec_bench;\n");

    let report = mgr
        .execute_script(
            &summary.session_id,
            "tab-100",
            &script,
            ExecOptions {
                row_limit: 1000,
                stop_on_error: true,
                auto_commit: Some(true),
            },
            "task-100".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("execute 100 statements");

    assert_eq!(report.statements.len(), 100);
    assert_eq!(report.completed_count, 100);
    assert_eq!(report.failed_count, 0);
    let select_stmt = &report.statements[98];
    assert_eq!(select_stmt.result_sets.len(), 1);
    assert_eq!(
        select_stmt.result_sets[0].rows[0][0],
        CellValue::Int("48".to_string())
    );

    // Stored procedure CALL returning multiple result sets
    let call_report = mgr
        .execute_script(
            &summary.session_id,
            "tab-100",
            "SET @cnt = 0; SET @min_tot = 0.00; CALL sp_customer_orders(1, @cnt, @min_tot);",
            ExecOptions::default(),
            "task-sp".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("call sp");
    assert_eq!(call_report.completed_count, 3);
    assert_eq!(call_report.statements[2].result_sets.len(), 2);

    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}

#[tokio::test]
async fn execute_stop_on_error_and_continue_on_error() {
    let (cfg, sec) = fixture_mysql84();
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

    let sql = "SELECT 1 AS a; SELECT * FROM nonexistent_table_xyz; SELECT 2 AS b;";

    let r_stop = mgr
        .execute_script(
            &summary.session_id,
            "tab-err",
            sql,
            ExecOptions {
                row_limit: 100,
                stop_on_error: true,
                auto_commit: None,
            },
            "t-stop".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("stop_on_error");
    assert_eq!(r_stop.completed_count, 1);
    assert_eq!(r_stop.failed_count, 1);
    assert_eq!(r_stop.statements[1].status, StatementStatus::Failed);
    assert_eq!(r_stop.statements[2].status, StatementStatus::Skipped);

    let r_cont = mgr
        .execute_script(
            &summary.session_id,
            "tab-err",
            sql,
            ExecOptions {
                row_limit: 100,
                stop_on_error: false,
                auto_commit: None,
            },
            "t-cont".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("continue_on_error");
    assert_eq!(r_cont.completed_count, 2);
    assert_eq!(r_cont.failed_count, 1);
    assert_eq!(r_cont.statements[2].status, StatementStatus::Success);

    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}

#[tokio::test]
async fn kill_query_cancels_sleep_and_keeps_connection_and_other_tabs_healthy() {
    let (cfg, sec) = fixture_mysql84();
    let mgr = Arc::new(SessionManager::new());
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

    let mgr_exec = Arc::clone(&mgr);
    let sid = summary.session_id.clone();
    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();

    let handle = tokio::spawn(async move {
        mgr_exec
            .execute_script(
                &sid,
                "tab-sleep",
                "SELECT SLEEP(30);",
                ExecOptions::default(),
                "t-sleep".to_string(),
                cancel_clone,
                |_| {},
            )
            .await
    });

    // Give the query a moment to start on the server
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;

    // Another tab runs fine concurrently
    let (other_rows, _) = mgr
        .query_on_tab(&summary.session_id, "tab-other", "SELECT 42 AS ok")
        .await
        .expect("other tab works");
    assert_eq!(other_rows.len(), 1);

    // Cancel and send KILL QUERY
    cancel.cancel();
    let killed = mgr
        .kill_tab_query(&summary.session_id, "tab-sleep")
        .await
        .expect("kill_tab_query");
    assert!(killed);

    let report = handle.await.expect("join").expect("report");
    assert!(report.cancelled);
    assert_eq!(report.statements[0].status, StatementStatus::Cancelled);

    // Same tab connection remains usable right after cancellation
    let follow = mgr
        .execute_script(
            &summary.session_id,
            "tab-sleep",
            "SELECT 99 AS alive;",
            ExecOptions::default(),
            "t-alive".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("reuse after cancel");
    assert_eq!(follow.completed_count, 1);
    assert_eq!(
        follow.statements[0].result_sets[0].rows[0][0],
        CellValue::Int("99".to_string())
    );

    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}

#[tokio::test]
async fn transaction_rollback_leaves_data_unchanged() {
    let (cfg, sec) = fixture_mysql84();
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

    let r1 = mgr
        .execute_script(
            &summary.session_id,
            "tab-tx",
            "BEGIN; CREATE TEMPORARY TABLE tmp_tx (id INT PRIMARY KEY, v INT);",
            ExecOptions::default(),
            "tx1".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("setup");
    // DDL implicitly commits in MySQL, so start fresh tx on permanent/temp table:
    let _ = r1;
    let r2 = mgr
        .execute_script(
            &summary.session_id,
            "tab-tx",
            "INSERT INTO tmp_tx VALUES (1, 10); BEGIN; UPDATE tmp_tx SET v = 999 WHERE id = 1;",
            ExecOptions::default(),
            "tx2".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("tx begin + update");
    assert!(r2.in_transaction);

    mgr.rollback_tab(&summary.session_id, "tab-tx")
        .await
        .expect("rollback");

    let r3 = mgr
        .execute_script(
            &summary.session_id,
            "tab-tx",
            "SELECT v FROM tmp_tx WHERE id = 1;",
            ExecOptions::default(),
            "tx3".to_string(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("verify rollback");
    assert!(!r3.in_transaction);
    assert_eq!(
        r3.statements[0].result_sets[0].rows[0][0],
        CellValue::Int("10".to_string())
    );

    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}
