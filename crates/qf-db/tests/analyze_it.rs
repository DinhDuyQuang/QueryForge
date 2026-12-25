#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    ConnectionConfig, ConnectionMethod, ConnectionSecrets, ExplainMode, ExplainRequest,
    MysqlConfig, PasswordMode, SessionManager, TlsConfig, TlsMode, TrustAnyHostKey,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql(port: u16, id: &str) -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: id.to_string(),
            name: id.to_string(),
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
        },
        ConnectionSecrets {
            mysql_password: Some(SecretString::new("qf_root_pass")),
            ..Default::default()
        },
    )
}

async fn run_explain_suite(port: u16) {
    let (cfg, sec) = fixture_mysql(port, &format!("analyze-it-{port}"));
    let mgr = SessionManager::new();
    let sess = mgr
        .connect_session(
            cfg,
            sec,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("connect");

    // 1. EXPLAIN FORMAT=JSON + stats
    let json_rep = mgr
        .explain_query(
            &sess.session_id,
            &ExplainRequest {
                tab_id: "tab-exp".into(),
                sql: "SELECT * FROM qf_test.orders WHERE status = 'pending' ORDER BY id DESC"
                    .into(),
                mode: ExplainMode::Json,
                allow_dml_rollback: false,
                collect_stats: true,
            },
        )
        .await
        .expect("explain json");
    assert!(json_rep.supports_tree);
    assert!(json_rep.supports_analyze);
    assert!(json_rep.root.is_some());
    assert!(json_rep.raw_json.is_some());
    assert!(!json_rep.tabular_rows.is_empty());
    assert!(json_rep.stats.is_some());

    // 2. EXPLAIN FORMAT=TREE
    let tree_rep = mgr
        .explain_query(
            &sess.session_id,
            &ExplainRequest {
                tab_id: "tab-exp".into(),
                sql: "SELECT id FROM qf_test.orders LIMIT 10".into(),
                mode: ExplainMode::Tree,
                allow_dml_rollback: false,
                collect_stats: false,
            },
        )
        .await
        .expect("explain tree");
    assert!(tree_rep.raw_tree.is_some());

    // 3. EXPLAIN ANALYZE on SELECT
    let analyze_rep = mgr
        .explain_query(
            &sess.session_id,
            &ExplainRequest {
                tab_id: "tab-exp".into(),
                sql: "SELECT COUNT(*) FROM qf_test.orders".into(),
                mode: ExplainMode::Analyze,
                allow_dml_rollback: false,
                collect_stats: true,
            },
        )
        .await
        .expect("explain analyze");
    assert!(analyze_rep.raw_tree.is_some());

    // 4. EXPLAIN ANALYZE on DML requires allow_dml_rollback = true
    let dml_blocked = mgr
        .explain_query(
            &sess.session_id,
            &ExplainRequest {
                tab_id: "tab-exp".into(),
                sql: "DELETE FROM qf_test.orders WHERE id = -999999".into(),
                mode: ExplainMode::Analyze,
                allow_dml_rollback: false,
                collect_stats: false,
            },
        )
        .await;
    assert!(dml_blocked.is_err());

    let dml_ok = mgr
        .explain_query(
            &sess.session_id,
            &ExplainRequest {
                tab_id: "tab-exp".into(),
                sql: "DELETE FROM qf_test.orders WHERE id = -999999".into(),
                mode: ExplainMode::Analyze,
                allow_dml_rollback: true,
                collect_stats: false,
            },
        )
        .await
        .expect("explain analyze dml rollback");
    assert!(!dml_ok.warnings.is_empty());

    let _ = mgr.disconnect_session(&sess.session_id).await;
}

#[tokio::test]
async fn explain_json_tree_analyze_and_dml_rollback_mysql80_and_84() {
    run_explain_suite(33080).await;
    run_explain_suite(33084).await;
}
