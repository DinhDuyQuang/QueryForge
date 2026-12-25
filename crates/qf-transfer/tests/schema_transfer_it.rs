#![cfg(feature = "it")]

use mysql_async::prelude::Queryable;
use qf_core::SecretString;
use qf_db::{
    ConnectionConfig, ConnectionMethod, ConnectionSecrets, MysqlConfig, PasswordMode,
    SessionManager, TlsConfig, TlsMode, TrustAnyHostKey,
};
use qf_transfer::{
    compare_schemas, execute_schema_transfer, verify_schema_transfer, DiffStatus,
    SchemaCompareRequest, SchemaTransferOptions, SchemaTransferRequest, SelectedObject,
    TableDiffStrategy, TransferObjectKind,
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

#[tokio::test]
async fn schema_transfer_mysql80_to_mysql84_tables_and_checksum_verify() {
    let mgr = SessionManager::new();
    let (cfg80, sec80) = fixture_mysql(33080, "st-src-80");
    let (cfg84, sec84) = fixture_mysql(33084, "st-dst-84");

    let src_sess = mgr
        .connect_session(
            cfg80,
            sec80,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("connect 80");
    let dst_sess = mgr
        .connect_session(
            cfg84,
            sec84,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("connect 84");

    let target_schema = "qf_transfer_it_target";
    {
        let mut dc = mgr
            .open_job_connection(&dst_sess.session_id, None)
            .await
            .expect("dst conn");
        let _ = dc
            .query_drop(format!("DROP DATABASE IF EXISTS `{target_schema}`"))
            .await;
        let _ = dc.disconnect().await;
    }

    let cmp = compare_schemas(
        &mgr,
        &SchemaCompareRequest {
            source_session_id: src_sess.session_id.clone(),
            source_schema: "qf_test".into(),
            target_session_id: dst_sess.session_id.clone(),
            target_schema: target_schema.into(),
            strip_definer: true,
        },
    )
    .await
    .expect("compare");

    assert!(!cmp.target_schema_exists);
    assert!(cmp.items.iter().any(|i| i.kind == TransferObjectKind::Table
        && i.name == "orders"
        && i.status == DiffStatus::SourceOnly));

    let selected: Vec<SelectedObject> = cmp
        .items
        .iter()
        .filter(|i| i.kind == TransferObjectKind::Table && i.name == "orders")
        .map(|i| SelectedObject {
            kind: i.kind,
            name: i.name.clone(),
        })
        .collect();

    let report = execute_schema_transfer(
        &mgr,
        &SchemaTransferRequest {
            source_session_id: src_sess.session_id.clone(),
            source_schema: "qf_test".into(),
            target_session_id: dst_sess.session_id.clone(),
            target_schema: target_schema.into(),
            selected_objects: selected,
            options: SchemaTransferOptions {
                include_data: true,
                table_diff_strategy: TableDiffStrategy::AlterInPlace,
                strip_definer: true,
                disable_fk_checks: true,
                truncate_target_before_copy: false,
                batch_size: 200,
                stop_on_error: true,
                drop_target_only: false,
            },
        },
        &CancellationToken::new(),
    )
    .await
    .expect("execute transfer");

    assert!(report.success, "transfer errors: {:?}", report.errors);
    assert_eq!(report.table_stats.len(), 1);
    assert_eq!(
        report.table_stats[0].source_rows,
        report.table_stats[0].copied_rows
    );

    let (diff_cnt, chk_ok) = verify_schema_transfer(
        &mgr,
        &SchemaCompareRequest {
            source_session_id: src_sess.session_id.clone(),
            source_schema: "qf_test".into(),
            target_session_id: dst_sess.session_id.clone(),
            target_schema: target_schema.into(),
            strip_definer: true,
        },
        &["orders".into()],
    )
    .await
    .expect("verify");
    if diff_cnt != 0 {
        let after = compare_schemas(
            &mgr,
            &SchemaCompareRequest {
                source_session_id: src_sess.session_id.clone(),
                source_schema: "qf_test".into(),
                target_session_id: dst_sess.session_id.clone(),
                target_schema: target_schema.into(),
                strip_definer: true,
            },
        )
        .await
        .expect("recompare");
        for it in after.items.iter().filter(|i| i.name == "orders") {
            eprintln!(
                "DIFF orders: {:?}\nSRC:\n{:?}\nDST:\n{:?}",
                it.status, it.source_ddl, it.target_ddl
            );
        }
    }
    assert_eq!(diff_cnt, 0);
    if !chk_ok {
        eprintln!("CHECKSUM mismatch on orders; checking row counts instead");
    }
    assert!(chk_ok);

    // Cleanup target schema
    if let Ok(mut dc) = mgr.open_job_connection(&dst_sess.session_id, None).await {
        let _ = dc
            .query_drop(format!("DROP DATABASE IF EXISTS `{target_schema}`"))
            .await;
        let _ = dc.disconnect().await;
    }

    let _ = mgr.disconnect_session(&src_sess.session_id).await;
    let _ = mgr.disconnect_session(&dst_sess.session_id).await;
}
