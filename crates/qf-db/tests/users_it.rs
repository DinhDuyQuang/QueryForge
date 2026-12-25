#![cfg(feature = "it")]

use qf_core::SecretString;
use qf_db::{
    ConnectionConfig, ConnectionMethod, ConnectionSecrets, DefaultRolesSpec, ExecOptions,
    MysqlConfig, PasswordMode, RoleGrantEntry, SchemaGrantEntry, SessionManager, TlsConfig,
    TlsMode, TrustAnyHostKey, UserAccountDraft, UserQuickAction,
};
use qf_sql::grants::AccountId;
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

async fn run_user_lifecycle_test(port: u16, expect_native_plugin: bool) {
    let (cfg, sec) = fixture_mysql(port, &format!("users-it-{port}"));
    let mgr = SessionManager::new();
    let root_sess = mgr
        .connect_session(
            cfg,
            sec,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("root connect");

    let test_user = "qf_it_priv_user";
    let test_role = "qf_it_role";
    let test_pwd = "QfItPass#2026!";

    // Cleanup any stale artifacts from a prior aborted run
    let _ = mgr
        .users_quick_action(
            &root_sess.session_id,
            &UserQuickAction::Drop {
                user: test_user.into(),
                host: "%".into(),
                is_role: false,
            },
        )
        .await;
    let _ = mgr
        .users_quick_action(
            &root_sess.session_id,
            &UserQuickAction::Drop {
                user: test_role.into(),
                host: "%".into(),
                is_role: true,
            },
        )
        .await;

    // 1. Capabilities & server privileges
    let caps = mgr
        .users_get_capabilities(&root_sess.session_id)
        .await
        .expect("caps");
    assert!(caps.can_manage_users);
    assert!(caps.supports_roles);
    assert_eq!(caps.mysql_native_password_enabled, expect_native_plugin);

    let privs = mgr
        .users_list_privileges(&root_sess.session_id)
        .await
        .expect("privs");
    assert!(privs.iter().any(|p| p.name == "SELECT"));
    assert!(privs.iter().any(|p| p.is_dynamic));

    // 2. Create MySQL 8 Role
    let role_draft = UserAccountDraft {
        is_new: true,
        is_role: true,
        original_user: None,
        original_host: None,
        user: test_role.into(),
        host: "%".into(),
        plugin: String::new(),
        password: None,
        account_locked: false,
        password_expire: None,
        max_questions: 0,
        max_updates: 0,
        max_connections: 0,
        max_user_connections: 0,
        tls: Default::default(),
        global_privileges: vec![],
        global_grant_option: false,
        schema_grants: vec![],
        object_grants: vec![],
        assigned_roles: vec![],
        default_roles_spec: None,
    };
    let role_res = mgr
        .users_apply_changes(&root_sess.session_id, &role_draft)
        .await
        .expect("create role");
    assert!(role_res.success, "role create failed: {role_res:?}");

    // 3. Create user with redacted password preview + SELECT on qf_test.* + role
    let user_draft = UserAccountDraft {
        is_new: true,
        is_role: false,
        original_user: None,
        original_host: None,
        user: test_user.into(),
        host: "%".into(),
        plugin: caps.default_auth_plugin.clone(),
        password: Some(test_pwd.into()),
        account_locked: false,
        password_expire: None,
        max_questions: 0,
        max_updates: 0,
        max_connections: 0,
        max_user_connections: 0,
        tls: Default::default(),
        global_privileges: vec![],
        global_grant_option: false,
        schema_grants: vec![SchemaGrantEntry {
            schema: "qf_test".into(),
            privileges: vec!["SELECT".into()],
            with_grant_option: false,
        }],
        object_grants: vec![],
        assigned_roles: vec![RoleGrantEntry {
            role_user: test_role.into(),
            role_host: "%".into(),
            with_admin_option: false,
        }],
        default_roles_spec: Some(DefaultRolesSpec::List {
            roles: vec![AccountId::new(test_role, "%")],
        }),
    };

    let plan = mgr
        .users_preview_changes(&root_sess.session_id, &user_draft)
        .await
        .expect("preview");
    assert!(!plan.statements.is_empty());
    assert!(plan.statements.iter().all(|s| !s.contains(test_pwd)));
    assert!(plan.statements[0].contains("'***'"));

    let apply_res = mgr
        .users_apply_changes(&root_sess.session_id, &user_draft)
        .await
        .expect("apply user");
    assert!(apply_res.success, "user create failed: {apply_res:?}");

    let accounts = mgr
        .users_list_accounts(&root_sess.session_id)
        .await
        .expect("list accounts");
    assert!(accounts.iter().any(|a| a.user == test_user));

    let detail = mgr
        .users_get_detail(&root_sess.session_id, test_user, "%")
        .await
        .expect("user detail");
    assert_eq!(detail.assigned_roles.len(), 1);
    assert_eq!(detail.default_roles.len(), 1);
    assert!(detail
        .schema_grants
        .iter()
        .any(|s| s.schema == "qf_test" && s.privileges.contains(&"SELECT".to_string())));

    // 4. Connect as the newly created user and verify actual MySQL enforcement!
    let user_cfg = ConnectionConfig {
        id: format!("users-it-login-{port}"),
        name: "Temp User".into(),
        folder_id: None,
        method: ConnectionMethod::Tcp,
        mysql: MysqlConfig {
            host: "127.0.0.1".into(),
            port,
            username: test_user.into(),
            default_schema: Some("qf_test".into()),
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
    };
    let user_sec = ConnectionSecrets {
        mysql_password: Some(SecretString::new(test_pwd)),
        ..Default::default()
    };
    let user_sess = mgr
        .connect_session(
            user_cfg,
            user_sec,
            Arc::new(TrustAnyHostKey),
            CancellationToken::new(),
            None,
        )
        .await
        .expect("connect as new user");

    let sel_report = mgr
        .execute_script(
            &user_sess.session_id,
            "t-sel",
            "SELECT COUNT(*) AS cnt FROM qf_test.orders",
            ExecOptions {
                row_limit: 100,
                stop_on_error: true,
                auto_commit: None,
            },
            "u-sel".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("select script");
    assert_eq!(sel_report.failed_count, 0);

    let drop_report = mgr
        .execute_script(
            &user_sess.session_id,
            "t-drop",
            "DROP TABLE qf_test.orders",
            ExecOptions {
                row_limit: 100,
                stop_on_error: true,
                auto_commit: None,
            },
            "u-drop".into(),
            CancellationToken::new(),
            |_| {},
        )
        .await
        .expect("drop script");
    assert_eq!(drop_report.failed_count, 1);

    let _ = mgr.disconnect_session(&user_sess.session_id).await;

    // 5. Revoke all & drop user + role
    let rev_res = mgr
        .users_quick_action(
            &root_sess.session_id,
            &UserQuickAction::RevokeAll {
                user: test_user.into(),
                host: "%".into(),
            },
        )
        .await
        .expect("revoke all");
    assert!(rev_res.success);

    let drop_u = mgr
        .users_quick_action(
            &root_sess.session_id,
            &UserQuickAction::Drop {
                user: test_user.into(),
                host: "%".into(),
                is_role: false,
            },
        )
        .await
        .expect("drop user");
    assert!(drop_u.success);

    let drop_r = mgr
        .users_quick_action(
            &root_sess.session_id,
            &UserQuickAction::Drop {
                user: test_role.into(),
                host: "%".into(),
                is_role: true,
            },
        )
        .await
        .expect("drop role");
    assert!(drop_r.success);

    let _ = mgr.disconnect_session(&root_sess.session_id).await;
}

#[tokio::test]
async fn users_and_privileges_full_lifecycle_mysql80_and_84() {
    run_user_lifecycle_test(33080, true).await;
    run_user_lifecycle_test(33084, false).await;
}
