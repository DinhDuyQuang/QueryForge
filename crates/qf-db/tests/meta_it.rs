#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    ConnectionConfig, ConnectionMethod, ConnectionSecrets, MysqlConfig, ObjectKind, PasswordMode,
    SessionManager, TlsConfig, TlsMode, TrustAnyHostKey,
};
use qf_sql::ddl::{
    generate_create_table, quote_qualified, ColumnSpec, IndexColumnSpec, IndexKind, IndexSpec,
    TableModel, TableOptionsSpec,
};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

fn fixture_mysql84() -> (ConnectionConfig, ConnectionSecrets) {
    (
        ConnectionConfig {
            id: "meta-it".to_string(),
            name: "Meta IT".to_string(),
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
async fn metadata_queries_cache_invalidation_and_set_default_schema() {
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
    let sid = summary.session_id.clone();

    // 1. Schemas (with and without system)
    let user_schemas = mgr.list_schemas(&sid, false).await.expect("user schemas");
    assert!(user_schemas.iter().any(|s| s.name == "qf_test"));
    assert!(!user_schemas.iter().any(|s| s.name == "information_schema"));

    let all_schemas = mgr.list_schemas(&sid, true).await.expect("all schemas");
    assert!(all_schemas.iter().any(|s| s.name == "information_schema"));

    // 2. Tables, views, routines, columns, indexes, FKs, bulk columns, SHOW CREATE
    let tables = mgr.list_tables(&sid, "qf_test").await.expect("tables");
    assert!(tables.iter().any(|t| t.name == "all_types"));
    assert!(tables.iter().any(|t| t.name == "orders"));

    let views = mgr.list_views(&sid, "qf_test").await.expect("views");
    assert!(!views.is_empty());

    let routines = mgr.list_routines(&sid, "qf_test").await.expect("routines");
    assert!(routines.iter().any(|r| r.name == "sp_customer_orders"));

    let cols = mgr
        .list_columns(&sid, "qf_test", "orders")
        .await
        .expect("columns");
    assert!(!cols.is_empty());

    let idxs = mgr
        .list_indexes(&sid, "qf_test", "orders")
        .await
        .expect("indexes");
    assert!(idxs.iter().any(|i| i.name == "PRIMARY"));

    let fks = mgr
        .list_foreign_keys(&sid, "qf_test", "orders")
        .await
        .expect("fks");
    assert!(!fks.is_empty());

    let bulk = mgr
        .list_columns_bulk(&sid, "qf_test")
        .await
        .expect("bulk cols");
    assert!(bulk.len() >= cols.len());

    let ddl = mgr
        .get_create_ddl(&sid, ObjectKind::Table, "qf_test", "orders")
        .await
        .expect("show create");
    assert!(ddl.contains("CREATE TABLE"));

    // 3. Unicode + backtick + space table name via qf_sql::ddl + DDL cache auto-invalidation
    let tricky_name = "bảng `test` 01";
    let model = TableModel {
        schema: "qf_test".to_string(),
        name: tricky_name.to_string(),
        columns: vec![ColumnSpec {
            name: "id".to_string(),
            original_name: Some("id".to_string()),
            datatype: "INT".to_string(),
            primary_key: true,
            not_null: true,
            unique: false,
            binary: false,
            unsigned: false,
            zerofill: false,
            auto_increment: true,
            generated: false,
            generated_expr: None,
            generated_stored: false,
            default_expr: None,
            comment: None,
            charset: None,
            collation: None,
        }],
        indexes: vec![IndexSpec {
            name: "PRIMARY".to_string(),
            kind: IndexKind::Primary,
            columns: vec![IndexColumnSpec {
                column: "id".to_string(),
                length: None,
                descending: false,
            }],
            visible: true,
            comment: None,
        }],
        foreign_keys: vec![],
        triggers: vec![],
        options: TableOptionsSpec::default(),
    };
    let create_stmts = generate_create_table(&model);
    let _ = mgr
        .query_on_tab(&sid, "tab-ddl", &create_stmts[0])
        .await
        .expect("create tricky table");

    // Must appear in list_tables WITHOUT manual refresh!
    let tables_after = mgr
        .list_tables(&sid, "qf_test")
        .await
        .expect("tables after");
    assert!(tables_after.iter().any(|t| t.name == tricky_name));

    // Clean up tricky table
    let drop_sql = format!(
        "DROP TABLE IF EXISTS {}",
        quote_qualified("qf_test", tricky_name)
    );
    let _ = mgr
        .query_on_tab(&sid, "tab-ddl", &drop_sql)
        .await
        .expect("drop tricky table");

    // 4. set_default_schema updates existing & new tabs
    let _ = mgr
        .query_on_tab(&sid, "tab-1", "SELECT 1")
        .await
        .expect("open tab-1");
    mgr.set_default_schema(&sid, "information_schema")
        .await
        .expect("set default schema");
    let (rows1, _) = mgr
        .query_on_tab(&sid, "tab-1", "SELECT DATABASE()")
        .await
        .expect("db tab-1");
    let db1: Option<String> = rows1[0].get(0);
    assert_eq!(db1.as_deref(), Some("information_schema"));

    let (rows2, _) = mgr
        .query_on_tab(&sid, "tab-2", "SELECT DATABASE()")
        .await
        .expect("db tab-2");
    let db2: Option<String> = rows2[0].get(0);
    assert_eq!(db2.as_deref(), Some("information_schema"));

    mgr.disconnect_session(&sid).await.expect("disconnect");
}
