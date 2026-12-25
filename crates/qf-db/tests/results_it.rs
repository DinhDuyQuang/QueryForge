#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    CellEdit, CellValue, ConnectionConfig, ConnectionMethod, ConnectionSecrets, ExecOptions,
    MysqlConfig, PasswordMode, ResultEditBatch, ResultStore, SessionManager, TlsConfig, TlsMode,
    TrustAnyHostKey,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql84() -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: "results-it".to_string(),
            name: "Results IT".to_string(),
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
            row_limit: 100,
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
async fn pagination_and_count_total_on_257_rows() {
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

    // Create a 257-row test table
    let mut setup = String::from(
        "DROP TABLE IF EXISTS `qf_test`.`it_page_257`;\nCREATE TABLE `qf_test`.`it_page_257` (id INT PRIMARY KEY, label VARCHAR(64));\nINSERT INTO `qf_test`.`it_page_257` VALUES ",
    );
    let vals: Vec<String> = (1..=257).map(|i| format!("({i}, 'row_{i}')")).collect();
    setup.push_str(&vals.join(","));
    setup.push(';');

    mgr.execute_script(
        &summary.session_id,
        "tab-pg",
        &setup,
        ExecOptions::default(),
        "setup-pg".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("setup 257 rows");

    let base_sql = "SELECT id, label FROM `qf_test`.`it_page_257` ORDER BY id ASC";
    let total = mgr
        .count_query_total(&summary.session_id, base_sql, 5)
        .await
        .expect("count");
    assert_eq!(total, Some(257));

    // Page 3 (offset 200, limit 100) must return 57 rows
    let page3 = mgr
        .fetch_result_page(
            &summary.session_id,
            "tab-pg",
            base_sql,
            200,
            100,
            "p3".into(),
            CancellationToken::new(),
        )
        .await
        .expect("page 3");
    assert_eq!(page3.statements[0].result_sets[0].rows.len(), 57);

    let _ = mgr
        .execute_ddl_script(
            &summary.session_id,
            Some("qf_test"),
            &["DROP TABLE IF EXISTS `qf_test`.`it_page_257`".into()],
        )
        .await;
    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}

#[tokio::test]
async fn editable_grid_dml_and_readonly_detection() {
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

    // 1. Table without PK -> read-only
    let r_nopk = mgr
        .execute_script(
            &summary.session_id,
            "tab-ed",
            "SELECT * FROM `qf_test`.`no_pk_logs` LIMIT 5;",
            ExecOptions::default(),
            "nopk".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("select no_pk_logs");
    let src_nopk = mgr
        .detect_source_table(
            &summary.session_id,
            &r_nopk.statements[0].result_sets[0].columns,
            "SELECT * FROM `qf_test`.`no_pk_logs` LIMIT 5;",
        )
        .await
        .expect("source meta");
    assert!(!src_nopk.editable);

    // 2. Editable table with PK: insert, update special chars + emoji + NULL, delete
    let setup = "DROP TABLE IF EXISTS `qf_test`.`it_edit_tbl`;\nCREATE TABLE `qf_test`.`it_edit_tbl` (id INT PRIMARY KEY, note VARCHAR(128) NULL);\nINSERT INTO `qf_test`.`it_edit_tbl` VALUES (1, 'init');";
    mgr.execute_script(
        &summary.session_id,
        "tab-ed",
        setup,
        ExecOptions::default(),
        "setup-ed".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("setup edit table");

    let sel = mgr
        .execute_script(
            &summary.session_id,
            "tab-ed",
            "SELECT id, note FROM `qf_test`.`it_edit_tbl` ORDER BY id;",
            ExecOptions::default(),
            "sel-ed".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("select edit table");
    let rs = &sel.statements[0].result_sets[0];
    let src = mgr
        .detect_source_table(
            &summary.session_id,
            &rs.columns,
            "SELECT id, note FROM `qf_test`.`it_edit_tbl` ORDER BY id;",
        )
        .await
        .expect("source");
    assert!(src.editable);

    let store = ResultStore::default();
    store.store_result_set(rs, Some(src)).await;

    let dml = store
        .generate_edit_dml(
            &rs.result_id,
            &ResultEditBatch {
                updates: vec![CellEdit {
                    row_index: 0,
                    column_index: 1,
                    value: CellValue::Text("O'Reilly \\ 🚀".into()),
                    use_default: false,
                }],
                inserted_rows: vec![vec![CellValue::Int("2".into()), CellValue::Null]],
                deleted_rows: vec![],
            },
        )
        .await
        .expect("dml");

    let applied = mgr
        .apply_result_edits(&summary.session_id, "tab-ed", &dml)
        .await
        .expect("apply edits");
    assert_eq!(applied, 2);

    let verify = mgr
        .execute_script(
            &summary.session_id,
            "tab-ed",
            "SELECT id, note FROM `qf_test`.`it_edit_tbl` ORDER BY id;",
            ExecOptions::default(),
            "ver-ed".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("verify");
    assert_eq!(
        verify.statements[0].result_sets[0].rows[0][1],
        CellValue::Text("O'Reilly \\ 🚀".into())
    );
    assert_eq!(
        verify.statements[0].result_sets[0].rows[1][1],
        CellValue::Null
    );

    let _ = mgr
        .execute_ddl_script(
            &summary.session_id,
            Some("qf_test"),
            &["DROP TABLE IF EXISTS `qf_test`.`it_edit_tbl`".into()],
        )
        .await;
    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}
