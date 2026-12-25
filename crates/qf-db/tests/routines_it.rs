#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    CellValue, ConnectionConfig, ConnectionMethod, ConnectionSecrets, MysqlConfig, PasswordMode,
    RoutineArgInput, SessionManager, TlsConfig, TlsMode, TrustAnyHostKey,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql84() -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: "routines-it".to_string(),
            name: "Routines IT".to_string(),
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
async fn routine_metadata_and_execution_with_out_inout_and_function() {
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

    let meta = mgr
        .get_routine_metadata(
            &summary.session_id,
            "qf_test",
            "sp_customer_orders",
            "PROCEDURE",
        )
        .await
        .expect("routine metadata");
    assert_eq!(meta.params.len(), 3);
    assert_eq!(meta.params[0].mode, "IN");
    assert_eq!(meta.params[1].mode, "OUT");
    assert_eq!(meta.params[2].mode, "INOUT");

    let report = mgr
        .execute_routine(
            &summary.session_id,
            "tab-rt",
            "qf_test",
            "sp_customer_orders",
            "PROCEDURE",
            &[
                RoutineArgInput {
                    name: "p_customer_id".into(),
                    mode: "IN".into(),
                    value: Some("1".into()),
                    is_null: false,
                    data_type: "bigint".into(),
                },
                RoutineArgInput {
                    name: "p_order_count".into(),
                    mode: "OUT".into(),
                    value: None,
                    is_null: true,
                    data_type: "int".into(),
                },
                RoutineArgInput {
                    name: "p_min_total".into(),
                    mode: "INOUT".into(),
                    value: Some("0.00".into()),
                    is_null: false,
                    data_type: "decimal".into(),
                },
            ],
            "rt-1".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("execute_routine");

    // SET @qf_out_2 + CALL (2 result sets) + SELECT OUT vars (1 result set)
    assert_eq!(report.failed_count, 0);
    let call_stmt = report
        .statements
        .iter()
        .find(|s| s.kind == "CALL")
        .expect("CALL stmt");
    assert_eq!(call_stmt.result_sets.len(), 2);
    let out_stmt = report.statements.last().expect("OUT SELECT");
    assert_eq!(out_stmt.result_sets[0].columns.len(), 2);

    // Create & execute a temporary function with DATE and DECIMAL parameters
    let _ = mgr
        .execute_ddl_script(
            &summary.session_id,
            Some("qf_test"),
            &[
                "DROP FUNCTION IF EXISTS `qf_test`.`fn_it_tax`".into(),
                "CREATE FUNCTION `qf_test`.`fn_it_tax`(d DATE, amt DECIMAL(10,2)) RETURNS DECIMAL(10,2) DETERMINISTIC RETURN IF(YEAR(d) >= 2026, ROUND(amt * 0.1, 2), 0.00)".into(),
            ],
        )
        .await
        .expect("create fn");

    let fn_meta = mgr
        .get_routine_metadata(&summary.session_id, "qf_test", "fn_it_tax", "FUNCTION")
        .await
        .expect("fn meta");
    assert_eq!(fn_meta.params.len(), 2);
    assert!(fn_meta.return_type.is_some());

    let fn_rep = mgr
        .execute_routine(
            &summary.session_id,
            "tab-rt",
            "qf_test",
            "fn_it_tax",
            "FUNCTION",
            &[
                RoutineArgInput {
                    name: "d".into(),
                    mode: "IN".into(),
                    value: Some("2026-12-25".into()),
                    is_null: false,
                    data_type: "date".into(),
                },
                RoutineArgInput {
                    name: "amt".into(),
                    mode: "IN".into(),
                    value: Some("200.00".into()),
                    is_null: false,
                    data_type: "decimal".into(),
                },
            ],
            "rt-fn".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("exec fn");
    assert_eq!(
        fn_rep.statements[0].result_sets[0].rows[0][0],
        CellValue::Text("20.00".into())
    );

    let _ = mgr
        .execute_ddl_script(
            &summary.session_id,
            Some("qf_test"),
            &["DROP FUNCTION IF EXISTS `qf_test`.`fn_it_tax`".into()],
        )
        .await;
    mgr.disconnect_session(&summary.session_id)
        .await
        .expect("disconnect");
}
