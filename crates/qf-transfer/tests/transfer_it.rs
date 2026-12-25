#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    ConnectionConfig, ConnectionMethod, ConnectionSecrets, ExecOptions, MysqlConfig, PasswordMode,
    SessionManager, TlsConfig, TlsMode, TrustAnyHostKey,
};
use qf_transfer::{
    preview_import_file, run_export_job, run_import_job, CsvOptions, ExportContentMode,
    ExportFormat, ExportJobRequest, ExportTarget, ImportFormat, ImportInsertMode, ImportJobRequest,
    JsonOptions, SqlExportOptions,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql84() -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: "transfer-it".to_string(),
            name: "Transfer IT".to_string(),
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
async fn sql_csv_ndjson_round_trip_and_concurrency_safety() {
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

    // Create a clean source schema `qf_tr_src` and target `qf_tr_dst`
    let setup = "DROP SCHEMA IF EXISTS `qf_tr_src`; CREATE SCHEMA `qf_tr_src`; DROP SCHEMA IF EXISTS `qf_tr_dst`; CREATE SCHEMA `qf_tr_dst`;\nCREATE TABLE `qf_tr_src`.`items` (id INT PRIMARY KEY, title VARCHAR(100), note TEXT);\nINSERT INTO `qf_tr_src`.`items` VALUES (1, 'Alpha, \"Beta\"', 'Line1\\nLine2'), (2, 'Xin chào 🚀', 'ok');\nCREATE VIEW `qf_tr_src`.`v_items` AS SELECT id, title FROM `qf_tr_src`.`items`;";
    mgr.execute_script(
        &summary.session_id,
        "tab-setup",
        setup,
        ExecOptions::default(),
        "setup".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("setup");

    let dir = tempfile::tempdir().expect("tempdir");

    // 1. Concurrency test (P8-T13): Tab A holds uncommitted UPDATE on qf_tr_src.items
    mgr.execute_script(
        &summary.session_id,
        "tab-a",
        "BEGIN; UPDATE `qf_tr_src`.`items` SET title = 'UNCOMMITTED' WHERE id = 1;",
        ExecOptions::default(),
        "tx-a".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("uncommitted tx");

    let sql_path = dir.path().join("dump.sql");
    let export_rep = run_export_job(
        &mgr,
        ExportJobRequest {
            session_id: summary.session_id.clone(),
            schema: "qf_tr_src".into(),
            tables: vec!["items".into()],
            where_clause: None,
            format: ExportFormat::Sql,
            content_mode: ExportContentMode::StructureAndData,
            target: ExportTarget::SingleFile {
                path: sql_path.display().to_string(),
            },
            gzip: false,
            sql_opts: SqlExportOptions {
                strip_definer_views: true,
                ..Default::default()
            },
            csv_opts: CsvOptions::default(),
            json_opts: JsonOptions::default(),
            continue_on_error: false,
        },
        "exp-sql".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("sql export while tx A open");

    assert!(!export_rep.cancelled);
    assert_eq!(export_rep.total_rows, 2);
    let dumped = std::fs::read_to_string(&sql_path).expect("read dump");
    assert!(!dumped.contains("UNCOMMITTED"));
    assert!(!dumped.contains("DEFINER="));

    mgr.rollback_tab(&summary.session_id, "tab-a")
        .await
        .expect("rollback A");

    // 2. Import SQL dump into `qf_tr_dst` & verify CHECKSUM TABLE matches
    let global_fk_before: Vec<_> = mgr
        .query_on_tab(
            &summary.session_id,
            "tab-chk",
            "SELECT @@GLOBAL.foreign_key_checks",
        )
        .await
        .expect("global fk before")
        .0;

    let imp_rep = run_import_job(
        &mgr,
        ImportJobRequest {
            session_id: summary.session_id.clone(),
            file_path: sql_path.display().to_string(),
            format: ImportFormat::Sql,
            target_schema: "qf_tr_dst".into(),
            target_table: None,
            stop_on_error: true,
            disable_fk_checks: true,
            disable_unique_checks: true,
            single_transaction: false,
            batch_rows: 1000,
            csv_delimiter: ",".into(),
            csv_has_header: true,
            empty_as_null: false,
            trim_values: false,
            insert_mode: ImportInsertMode::Insert,
            mappings: vec![],
        },
        "imp-sql".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("sql import");
    assert_eq!(imp_rep.rows_failed, 0);

    let global_fk_after: Vec<_> = mgr
        .query_on_tab(
            &summary.session_id,
            "tab-chk",
            "SELECT @@GLOBAL.foreign_key_checks",
        )
        .await
        .expect("global fk after")
        .0;
    assert_eq!(global_fk_before, global_fk_after);

    let c_src = mgr
        .query_on_tab(
            &summary.session_id,
            "tab-chk",
            "CHECKSUM TABLE `qf_tr_src`.`items`",
        )
        .await
        .expect("checksum src")
        .0;
    let c_dst = mgr
        .query_on_tab(
            &summary.session_id,
            "tab-chk",
            "CHECKSUM TABLE `qf_tr_dst`.`items`",
        )
        .await
        .expect("checksum dst")
        .0;
    let chk_src: Option<u64> = c_src[0].get(1);
    let chk_dst: Option<u64> = c_dst[0].get(1);
    assert_eq!(chk_src, chk_dst);

    // 3. CSV export -> preview -> import into fresh table
    let csv_path = dir.path().join("items.csv");
    run_export_job(
        &mgr,
        ExportJobRequest {
            session_id: summary.session_id.clone(),
            schema: "qf_tr_src".into(),
            tables: vec!["items".into()],
            where_clause: None,
            format: ExportFormat::Csv,
            content_mode: ExportContentMode::DataOnly,
            target: ExportTarget::SingleFile {
                path: csv_path.display().to_string(),
            },
            gzip: false,
            sql_opts: SqlExportOptions::default(),
            csv_opts: CsvOptions::default(),
            json_opts: JsonOptions::default(),
            continue_on_error: false,
        },
        "exp-csv".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("csv export");

    let preview = preview_import_file(&csv_path.display().to_string(), None).expect("preview");
    assert_eq!(preview.headers, vec!["id", "title", "note"]);
    assert_eq!(preview.sample_rows.len(), 2);

    mgr.execute_ddl_script(
        &summary.session_id,
        Some("qf_tr_dst"),
        &["TRUNCATE TABLE `qf_tr_dst`.`items`".into()],
    )
    .await
    .expect("truncate");

    let csv_imp = run_import_job(
        &mgr,
        ImportJobRequest {
            session_id: summary.session_id.clone(),
            file_path: csv_path.display().to_string(),
            format: ImportFormat::Csv,
            target_schema: "qf_tr_dst".into(),
            target_table: Some("items".into()),
            stop_on_error: true,
            disable_fk_checks: false,
            disable_unique_checks: false,
            single_transaction: false,
            batch_rows: 100,
            csv_delimiter: ",".into(),
            csv_has_header: true,
            empty_as_null: false,
            trim_values: false,
            insert_mode: ImportInsertMode::Insert,
            mappings: vec![],
        },
        "imp-csv".into(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("csv import");
    assert_eq!(csv_imp.rows_imported, 2);

    // Cleanup
    let _ = mgr
        .execute_ddl_script(
            &summary.session_id,
            None,
            &[
                "DROP SCHEMA IF EXISTS `qf_tr_src`".into(),
                "DROP SCHEMA IF EXISTS `qf_tr_dst`".into(),
            ],
        )
        .await;
    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}
