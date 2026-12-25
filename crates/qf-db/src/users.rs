//! MySQL Users, Privileges & Roles management (`P9-T01`..`P9-T08`).
//!
//! Uses only standard MySQL account management statements (`CREATE USER`,
//! `ALTER USER`, `RENAME USER`, `DROP USER`, `CREATE ROLE`, `DROP ROLE`,
//! `GRANT`, `REVOKE`, `SET DEFAULT ROLE`) — never mutates `mysql.*` tables directly.

use crate::mysql::{map_mysql_async_error, ServerInfo};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Row, Value};
use qf_core::error::AppError;
use qf_sql::ddl::quote_ident;
use qf_sql::grants::{
    parse_grant_statement, quote_single, redact_sql_passwords, AccountId, GrantScope, ParsedGrant,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;
use ts_rs::TS;

/// `validate_password` component/plugin policy read from the server.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PasswordPolicyInfo {
    pub installed: bool,
    pub policy: Option<String>,
    pub length: Option<u32>,
    pub mixed_case_count: Option<u32>,
    pub number_count: Option<u32>,
    pub special_char_count: Option<u32>,
}

/// Capabilities and privilege status of the currently logged-in MySQL user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CurrentUserCapabilities {
    pub current_user: String,
    pub current_user_name: String,
    pub current_user_host: String,
    pub can_select_mysql_user: bool,
    pub can_create_user: bool,
    pub has_grant_option: bool,
    pub has_role_admin: bool,
    pub has_system_user: bool,
    pub can_manage_users: bool,
    pub supports_roles: bool,
    pub is_mariadb: bool,
    pub server_version: String,
    pub auth_plugins: Vec<String>,
    pub default_auth_plugin: String,
    pub mysql_native_password_enabled: bool,
    pub password_policy: PasswordPolicyInfo,
    pub missing_privilege_reason: Option<String>,
}

/// A static or dynamic privilege supported by the connected MySQL server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ServerPrivilegeInfo {
    pub name: String,
    pub context: String,
    pub comment: String,
    pub is_dynamic: bool,
    pub is_deprecated: bool,
}

/// Summary row for the left-hand Users & Roles list (`P9-T02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserAccountSummary {
    pub user: String,
    pub host: String,
    pub plugin: String,
    pub account_locked: bool,
    pub password_expired: bool,
    pub is_role: bool,
    pub is_current_user: bool,
    pub max_questions: u32,
    pub max_updates: u32,
    pub max_connections: u32,
    pub max_user_connections: u32,
}

/// TLS / X.509 requirement for an account (`P9-T03`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum TlsRequirement {
    #[default]
    None,
    Ssl,
    X509,
    Specified {
        cipher: String,
        issuer: String,
        subject: String,
    },
}

/// Password expiration action when creating/altering an account (`P9-T03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum PasswordExpireMode {
    Default,
    Never,
    Now,
    Interval { days: u32 },
}

/// Schema-level (or `*`) privilege entry (`P9-T06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SchemaGrantEntry {
    pub schema: String,
    pub privileges: Vec<String>,
    pub with_grant_option: bool,
}

/// Column-scoped privilege list on a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PrivilegeColEntry {
    pub privilege: String,
    pub columns: Vec<String>,
}

/// Table- or routine-level privilege entry (`P9-T06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ObjectGrantEntry {
    pub scope_kind: String,
    pub schema: String,
    pub object_name: String,
    pub privileges: Vec<String>,
    pub column_privileges: Vec<PrivilegeColEntry>,
    pub with_grant_option: bool,
}

/// A MySQL 8 role granted to an account (`P9-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoleGrantEntry {
    pub role_user: String,
    pub role_host: String,
    pub with_admin_option: bool,
}

/// Default roles assignment for `SET DEFAULT ROLE ... TO user` (`P9-T07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum DefaultRolesSpec {
    None,
    All,
    Except { roles: Vec<AccountId> },
    List { roles: Vec<AccountId> },
}

/// Complete account/role model loaded from the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserAccountDetail {
    pub user: String,
    pub host: String,
    pub plugin: String,
    pub is_role: bool,
    pub is_current_user: bool,
    pub account_locked: bool,
    pub password_expired: bool,
    pub password_last_changed: Option<String>,
    pub password_lifetime: Option<u32>,
    pub max_questions: u32,
    pub max_updates: u32,
    pub max_connections: u32,
    pub max_user_connections: u32,
    pub tls: TlsRequirement,
    pub global_privileges: Vec<String>,
    pub global_grant_option: bool,
    pub schema_grants: Vec<SchemaGrantEntry>,
    pub object_grants: Vec<ObjectGrantEntry>,
    pub assigned_roles: Vec<RoleGrantEntry>,
    pub default_roles: Vec<AccountId>,
    pub raw_grants: Vec<String>,
}

/// Draft changes submitted from the UI to preview or apply (`P9-T08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserAccountDraft {
    pub is_new: bool,
    pub is_role: bool,
    pub original_user: Option<String>,
    pub original_host: Option<String>,
    pub user: String,
    pub host: String,
    pub plugin: String,
    pub password: Option<String>,
    pub account_locked: bool,
    pub password_expire: Option<PasswordExpireMode>,
    pub max_questions: u32,
    pub max_updates: u32,
    pub max_connections: u32,
    pub max_user_connections: u32,
    pub tls: TlsRequirement,
    pub global_privileges: Vec<String>,
    pub global_grant_option: bool,
    pub schema_grants: Vec<SchemaGrantEntry>,
    pub object_grants: Vec<ObjectGrantEntry>,
    pub assigned_roles: Vec<RoleGrantEntry>,
    pub default_roles_spec: Option<DefaultRolesSpec>,
}

/// Redacted SQL preview plan (`P9-T08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserSqlPlan {
    pub statements: Vec<String>,
    pub warnings: Vec<String>,
}

/// Result of executing a single account/privilege SQL statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserApplyStepResult {
    pub index: usize,
    pub sql: String,
    pub success: bool,
    pub duration_ms: u64,
    pub error: Option<AppError>,
}

/// Sequential execution report for user/privilege changes (`P9-T08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct UserApplyReport {
    pub success: bool,
    pub partial_applied: bool,
    pub results: Vec<UserApplyStepResult>,
}

/// Quick toolbar action on an existing user or role (`P9-T02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum UserQuickAction {
    Drop {
        user: String,
        host: String,
        is_role: bool,
    },
    RevokeAll {
        user: String,
        host: String,
    },
    Lock {
        user: String,
        host: String,
    },
    Unlock {
        user: String,
        host: String,
    },
    ExpirePassword {
        user: String,
        host: String,
    },
}

fn val_to_str(val: &Value) -> Option<String> {
    match val {
        Value::NULL => None,
        Value::Bytes(b) => Some(String::from_utf8_lossy(b).into_owned()),
        Value::Int(i) => Some(i.to_string()),
        Value::UInt(u) => Some(u.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Double(d) => Some(d.to_string()),
        Value::Date(y, m, d, h, mi, s, _) => {
            Some(format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}"))
        }
        Value::Time(neg, d, h, m, s, _) => {
            let sign = if *neg { "-" } else { "" };
            Some(format!("{sign}{d}d {h:02}:{m:02}:{s:02}"))
        }
    }
}

fn col_str(row: &Row, name: &str) -> String {
    row.get_opt::<Value, _>(name)
        .and_then(Result::ok)
        .and_then(|v| val_to_str(&v))
        .unwrap_or_default()
}

fn col_opt_str(row: &Row, name: &str) -> Option<String> {
    row.get_opt::<Value, _>(name)
        .and_then(Result::ok)
        .and_then(|v| val_to_str(&v))
        .filter(|s| !s.is_empty())
}

fn col_u32(row: &Row, name: &str) -> u32 {
    row.get_opt::<Value, _>(name)
        .and_then(Result::ok)
        .and_then(|v| match v {
            Value::Int(i) => u32::try_from(i).ok(),
            Value::UInt(u) => u32::try_from(u).ok(),
            Value::Bytes(b) => String::from_utf8_lossy(&b).trim().parse::<u32>().ok(),
            _ => None,
        })
        .unwrap_or(0)
}

fn col_opt_u32(row: &Row, name: &str) -> Option<u32> {
    row.get_opt::<Value, _>(name)
        .and_then(Result::ok)
        .and_then(|v| match v {
            Value::NULL => None,
            Value::Int(i) => u32::try_from(i).ok(),
            Value::UInt(u) => u32::try_from(u).ok(),
            Value::Bytes(b) => String::from_utf8_lossy(&b).trim().parse::<u32>().ok(),
            _ => None,
        })
}

fn parse_user_host_pair(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some((u, h)) = trimmed.rsplit_once('@') {
        let clean = |s: &str| {
            let t = s.trim();
            if (t.starts_with('\'') && t.ends_with('\''))
                || (t.starts_with('`') && t.ends_with('`'))
            {
                t[1..t.len().saturating_sub(1)].to_string()
            } else {
                t.to_string()
            }
        };
        (clean(u), clean(h))
    } else {
        (trimmed.to_string(), "%".to_string())
    }
}

fn supports_mysql8_roles(server: &ServerInfo) -> bool {
    if server.is_mariadb {
        return false;
    }
    let mut parts = server.version.split(|c: char| !c.is_ascii_digit());
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    major >= 8
}

/// Detects current user's privileges, active auth plugins, and password policy (`P9-T01`, `P9-T03`).
pub async fn query_user_capabilities(
    conn: &mut Conn,
    server: &ServerInfo,
) -> Result<CurrentUserCapabilities, AppError> {
    let current_user: String = conn
        .query_first("SELECT CURRENT_USER()")
        .await
        .map_err(|e| map_mysql_async_error(&e))?
        .unwrap_or_else(|| server.current_user.clone());
    let (current_user_name, current_user_host) = parse_user_host_pair(&current_user);

    let grant_rows: Vec<Row> = conn
        .query("SHOW GRANTS FOR CURRENT_USER()")
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut can_create_user = false;
    let mut has_grant_option = false;
    let mut has_role_admin = false;
    let mut has_system_user = false;
    let mut has_mysql_select = false;

    for row in grant_rows {
        let stmt = row
            .get_opt::<Value, _>(0)
            .and_then(Result::ok)
            .and_then(|v| val_to_str(&v))
            .unwrap_or_default();
        if let Ok(ParsedGrant::Privileges {
            scope,
            privileges,
            with_grant_option,
        }) = parse_grant_statement(&stmt)
        {
            if with_grant_option {
                has_grant_option = true;
            }
            for p in &privileges {
                let up = p.privilege.as_str();
                if up == "ALL PRIVILEGES" && matches!(scope, GrantScope::Global) {
                    can_create_user = true;
                    has_mysql_select = true;
                }
                if up == "CREATE USER" {
                    can_create_user = true;
                }
                if up == "ROLE_ADMIN" {
                    has_role_admin = true;
                }
                if up == "SYSTEM_USER" {
                    has_system_user = true;
                }
                if up == "SELECT"
                    && (matches!(scope, GrantScope::Global)
                        || matches!(&scope, GrantScope::Schema { schema } if schema == "mysql"))
                {
                    has_mysql_select = true;
                }
            }
        }
    }

    let can_select_mysql_user = match conn.query_drop("SELECT 1 FROM mysql.user LIMIT 1").await {
        Ok(()) => true,
        Err(mysql_async::Error::Server(se)) if se.code == 1142 || se.code == 1143 => false,
        Err(_) => has_mysql_select,
    };

    // Active authentication plugins (accurately detects mysql_native_password disabled on 8.4)
    let plugin_rows: Vec<Row> = conn.query("SHOW PLUGINS").await.unwrap_or_default();
    let mut auth_plugins = Vec::new();
    for row in plugin_rows {
        let ptype = col_str(&row, "Type");
        let status = col_str(&row, "Status");
        let name = col_str(&row, "Name");
        if ptype.eq_ignore_ascii_case("AUTHENTICATION")
            && status.eq_ignore_ascii_case("ACTIVE")
            && !name.is_empty()
        {
            auth_plugins.push(name);
        }
    }
    if auth_plugins.is_empty() {
        auth_plugins.push("caching_sha2_password".to_string());
    }

    let default_auth_plugin: String = conn
        .query_first("SELECT @@default_authentication_plugin")
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            if auth_plugins.iter().any(|p| p == "caching_sha2_password") {
                "caching_sha2_password".to_string()
            } else {
                auth_plugins
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "caching_sha2_password".to_string())
            }
        });

    let mysql_native_password_enabled = auth_plugins
        .iter()
        .any(|p| p.eq_ignore_ascii_case("mysql_native_password"));

    // Read validate_password policy if installed
    let mut password_policy = PasswordPolicyInfo::default();
    let policy_rows: Vec<Row> = conn
        .query("SHOW VARIABLES LIKE 'validate_password%'")
        .await
        .unwrap_or_default();
    for row in policy_rows {
        let var_name = col_str(&row, "Variable_name").to_ascii_lowercase();
        let val = col_str(&row, "Value");
        if var_name.ends_with(".policy") || var_name == "validate_password_policy" {
            password_policy.installed = true;
            password_policy.policy = Some(val);
        } else if var_name.ends_with(".length") || var_name == "validate_password_length" {
            password_policy.installed = true;
            password_policy.length = val.parse().ok();
        } else if var_name.ends_with(".mixed_case_count")
            || var_name == "validate_password_mixed_case_count"
        {
            password_policy.mixed_case_count = val.parse().ok();
        } else if var_name.ends_with(".number_count")
            || var_name == "validate_password_number_count"
        {
            password_policy.number_count = val.parse().ok();
        } else if var_name.ends_with(".special_char_count")
            || var_name == "validate_password_special_char_count"
        {
            password_policy.special_char_count = val.parse().ok();
        }
    }

    let can_manage_users = can_select_mysql_user && can_create_user;
    let missing_privilege_reason = if !can_select_mysql_user {
        Some("Requires SELECT privilege on mysql.* (mysql.user) to list accounts.".to_string())
    } else if !can_create_user {
        Some(
            "Read-only mode: requires CREATE USER privilege to create or modify accounts."
                .to_string(),
        )
    } else {
        None
    };

    Ok(CurrentUserCapabilities {
        current_user,
        current_user_name,
        current_user_host,
        can_select_mysql_user,
        can_create_user,
        has_grant_option,
        has_role_admin,
        has_system_user,
        can_manage_users,
        supports_roles: supports_mysql8_roles(server),
        is_mariadb: server.is_mariadb,
        server_version: server.version.clone(),
        auth_plugins,
        default_auth_plugin,
        mysql_native_password_enabled,
        password_policy,
        missing_privilege_reason,
    })
}

/// Queries live static + dynamic privileges supported by the connected server (`P9-T05`).
pub async fn query_server_privileges(
    conn: &mut Conn,
) -> Result<Vec<ServerPrivilegeInfo>, AppError> {
    let mut map: BTreeMap<String, ServerPrivilegeInfo> = BTreeMap::new();

    let rows: Vec<Row> = conn
        .query("SHOW PRIVILEGES")
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    for row in rows {
        let name = col_str(&row, "Privilege").to_ascii_uppercase();
        let context = col_str(&row, "Context");
        let comment = col_str(&row, "Comment");
        if name.is_empty() || name == "USAGE" || name == "ALL PRIVILEGES" || name == "GRANT OPTION"
        {
            continue;
        }
        let is_dynamic = context.eq_ignore_ascii_case("Dynamic")
            || context.to_ascii_lowercase().contains("dynamic")
            || (name.contains('_') && comment.trim().is_empty());
        let is_deprecated = name == "SUPER";
        map.insert(
            name.clone(),
            ServerPrivilegeInfo {
                name,
                context,
                comment,
                is_dynamic,
                is_deprecated,
            },
        );
    }

    // Supplement dynamic privileges from INFORMATION_SCHEMA.USER_PRIVILEGES & mysql.global_grants
    if let Ok(extra_rows) = conn
        .query::<Row, _>("SELECT DISTINCT PRIVILEGE_TYPE FROM INFORMATION_SCHEMA.USER_PRIVILEGES")
        .await
    {
        for row in extra_rows {
            let name = col_str(&row, "PRIVILEGE_TYPE").to_ascii_uppercase();
            if name.is_empty() || name == "USAGE" || map.contains_key(&name) {
                continue;
            }
            map.insert(
                name.clone(),
                ServerPrivilegeInfo {
                    name,
                    context: "Dynamic".to_string(),
                    comment: "Server privilege".to_string(),
                    is_dynamic: true,
                    is_deprecated: false,
                },
            );
        }
    }

    if let Ok(global_rows) = conn
        .query::<Row, _>("SELECT DISTINCT PRIV FROM mysql.global_grants")
        .await
    {
        for row in global_rows {
            let name = col_str(&row, "PRIV").to_ascii_uppercase();
            if name.is_empty() || map.contains_key(&name) {
                continue;
            }
            map.insert(
                name.clone(),
                ServerPrivilegeInfo {
                    name,
                    context: "Dynamic".to_string(),
                    comment: "Dynamic global privilege".to_string(),
                    is_dynamic: true,
                    is_deprecated: false,
                },
            );
        }
    }

    Ok(map.into_values().collect())
}

/// Lists all accounts and roles from `mysql.user` (`P9-T01`, `P9-T02`).
pub async fn query_user_accounts(
    conn: &mut Conn,
    server: &ServerInfo,
) -> Result<Vec<UserAccountSummary>, AppError> {
    let caps = query_user_capabilities(conn, server).await?;
    if !caps.can_select_mysql_user {
        return Ok(Vec::new());
    }

    // Collect accounts that are target roles in mysql.role_edges (MySQL 8+)
    let mut role_targets: BTreeSet<(String, String)> = BTreeSet::new();
    if caps.supports_roles {
        if let Ok(edge_rows) = conn
            .query::<Row, _>("SELECT DISTINCT FROM_USER, FROM_HOST FROM mysql.role_edges")
            .await
        {
            for r in edge_rows {
                role_targets.insert((col_str(&r, "FROM_USER"), col_str(&r, "FROM_HOST")));
            }
        }
    }

    let sql = "SELECT User, Host, plugin, account_locked, password_expired, \
               authentication_string, max_questions, max_updates, max_connections, max_user_connections \
               FROM mysql.user ORDER BY User, Host";
    let rows: Vec<Row> = conn
        .query(sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let user = col_str(&row, "User");
        let host = col_str(&row, "Host");
        let plugin = col_str(&row, "plugin");
        let locked = col_str(&row, "account_locked").eq_ignore_ascii_case("Y");
        let expired = col_str(&row, "password_expired").eq_ignore_ascii_case("Y");
        let auth_str = col_str(&row, "authentication_string");
        let is_role = role_targets.contains(&(user.clone(), host.clone()))
            || (locked && auth_str.is_empty() && caps.supports_roles && expired);
        let is_current_user = user == caps.current_user_name && host == caps.current_user_host;

        out.push(UserAccountSummary {
            user,
            host,
            plugin,
            account_locked: locked,
            password_expired: expired,
            is_role,
            is_current_user,
            max_questions: col_u32(&row, "max_questions"),
            max_updates: col_u32(&row, "max_updates"),
            max_connections: col_u32(&row, "max_connections"),
            max_user_connections: col_u32(&row, "max_user_connections"),
        });
    }

    Ok(out)
}

/// Loads full account details and parsed `SHOW GRANTS` for `'user'@'host'`.
pub async fn query_user_detail(
    conn: &mut Conn,
    server: &ServerInfo,
    user: &str,
    host: &str,
) -> Result<UserAccountDetail, AppError> {
    let caps = query_user_capabilities(conn, server).await?;
    let acc = AccountId::new(user, host);
    let acc_sql = acc.format_sql();

    let mut plugin = caps.default_auth_plugin.clone();
    let mut account_locked = false;
    let mut password_expired = false;
    let mut password_last_changed = None;
    let mut password_lifetime = None;
    let mut max_questions = 0;
    let mut max_updates = 0;
    let mut max_connections = 0;
    let mut max_user_connections = 0;
    let mut tls = TlsRequirement::None;
    let mut is_role = false;

    if caps.can_select_mysql_user {
        let user_sql = format!(
            "SELECT plugin, account_locked, password_expired, password_last_changed, \
             password_lifetime, max_questions, max_updates, max_connections, max_user_connections, \
             ssl_type, ssl_cipher, x509_issuer, x509_subject, authentication_string \
             FROM mysql.user WHERE User = {} AND Host = {}",
            quote_single(user),
            quote_single(host)
        );
        if let Some(row) = conn
            .query_first::<Row, _>(user_sql)
            .await
            .map_err(|e| map_mysql_async_error(&e))?
        {
            plugin = col_str(&row, "plugin");
            account_locked = col_str(&row, "account_locked").eq_ignore_ascii_case("Y");
            password_expired = col_str(&row, "password_expired").eq_ignore_ascii_case("Y");
            password_last_changed = col_opt_str(&row, "password_last_changed");
            password_lifetime = col_opt_u32(&row, "password_lifetime");
            max_questions = col_u32(&row, "max_questions");
            max_updates = col_u32(&row, "max_updates");
            max_connections = col_u32(&row, "max_connections");
            max_user_connections = col_u32(&row, "max_user_connections");
            let ssl_type = col_str(&row, "ssl_type").to_ascii_uppercase();
            tls = match ssl_type.as_str() {
                "ANY" => TlsRequirement::Ssl,
                "X509" => TlsRequirement::X509,
                "SPECIFIED" => TlsRequirement::Specified {
                    cipher: col_str(&row, "ssl_cipher"),
                    issuer: col_str(&row, "x509_issuer"),
                    subject: col_str(&row, "x509_subject"),
                },
                _ => TlsRequirement::None,
            };
            let auth_str = col_str(&row, "authentication_string");
            if account_locked && auth_str.is_empty() && caps.supports_roles && password_expired {
                is_role = true;
            }
        }
    }

    if caps.supports_roles && !is_role {
        let edge_q = format!(
            "SELECT 1 FROM mysql.role_edges WHERE FROM_USER = {} AND FROM_HOST = {} LIMIT 1",
            quote_single(user),
            quote_single(host)
        );
        if let Ok(Some(_)) = conn.query_first::<Row, _>(edge_q).await {
            is_role = true;
        }
    }

    let grants_sql = format!("SHOW GRANTS FOR {acc_sql}");
    let grant_rows: Vec<Row> = conn
        .query(grants_sql)
        .await
        .map_err(|e| map_mysql_async_error(&e))?;

    let mut raw_grants = Vec::with_capacity(grant_rows.len());
    let mut global_privs = BTreeSet::new();
    let mut global_grant_option = false;
    let mut schema_map: BTreeMap<String, (BTreeSet<String>, bool)> = BTreeMap::new();
    let mut object_map: BTreeMap<(String, String, String), ObjectGrantEntry> = BTreeMap::new();
    let mut assigned_roles = Vec::new();

    for row in grant_rows {
        let stmt = row
            .get_opt::<Value, _>(0)
            .and_then(Result::ok)
            .and_then(|v| val_to_str(&v))
            .unwrap_or_default();
        if stmt.is_empty() {
            continue;
        }
        raw_grants.push(stmt.clone());

        if let Ok(parsed) = parse_grant_statement(&stmt) {
            match parsed {
                ParsedGrant::Privileges {
                    scope,
                    privileges,
                    with_grant_option,
                } => match scope {
                    GrantScope::Global => {
                        if with_grant_option {
                            global_grant_option = true;
                        }
                        for p in privileges {
                            if p.privilege != "USAGE" {
                                global_privs.insert(p.privilege);
                            }
                        }
                    }
                    GrantScope::Schema { schema } => {
                        let entry = schema_map.entry(schema).or_default();
                        if with_grant_option {
                            entry.1 = true;
                        }
                        for p in privileges {
                            if p.privilege != "USAGE" {
                                entry.0.insert(p.privilege);
                            }
                        }
                    }
                    GrantScope::Table { schema, table } => {
                        let key = ("table".to_string(), schema.clone(), table.clone());
                        let entry = object_map.entry(key).or_insert_with(|| ObjectGrantEntry {
                            scope_kind: "table".to_string(),
                            schema,
                            object_name: table,
                            privileges: Vec::new(),
                            column_privileges: Vec::new(),
                            with_grant_option: false,
                        });
                        if with_grant_option {
                            entry.with_grant_option = true;
                        }
                        for p in privileges {
                            if p.columns.is_empty() {
                                if !entry.privileges.contains(&p.privilege) {
                                    entry.privileges.push(p.privilege);
                                }
                            } else {
                                entry.column_privileges.push(PrivilegeColEntry {
                                    privilege: p.privilege,
                                    columns: p.columns,
                                });
                            }
                        }
                    }
                    GrantScope::Routine {
                        routine_kind,
                        schema,
                        name,
                    } => {
                        let kind_lower = routine_kind.to_ascii_lowercase();
                        let key = (kind_lower.clone(), schema.clone(), name.clone());
                        let entry = object_map.entry(key).or_insert_with(|| ObjectGrantEntry {
                            scope_kind: kind_lower,
                            schema,
                            object_name: name,
                            privileges: Vec::new(),
                            column_privileges: Vec::new(),
                            with_grant_option: false,
                        });
                        if with_grant_option {
                            entry.with_grant_option = true;
                        }
                        for p in privileges {
                            if !entry.privileges.contains(&p.privilege) {
                                entry.privileges.push(p.privilege);
                            }
                        }
                    }
                },
                ParsedGrant::Roles {
                    roles,
                    with_admin_option,
                } => {
                    for r in roles {
                        assigned_roles.push(RoleGrantEntry {
                            role_user: r.user,
                            role_host: r.host,
                            with_admin_option,
                        });
                    }
                }
                ParsedGrant::Proxy { .. } => {}
            }
        }
    }

    let mut default_roles = Vec::new();
    if caps.supports_roles {
        let def_sql = format!(
            "SELECT DEFAULT_ROLE_USER, DEFAULT_ROLE_HOST FROM mysql.default_roles \
             WHERE USER = {} AND HOST = {}",
            quote_single(user),
            quote_single(host)
        );
        if let Ok(def_rows) = conn.query::<Row, _>(def_sql).await {
            for r in def_rows {
                default_roles.push(AccountId::new(
                    col_str(&r, "DEFAULT_ROLE_USER"),
                    col_str(&r, "DEFAULT_ROLE_HOST"),
                ));
            }
        }
    }

    let schema_grants = schema_map
        .into_iter()
        .map(|(schema, (privs, with_grant_option))| SchemaGrantEntry {
            schema,
            privileges: privs.into_iter().collect(),
            with_grant_option,
        })
        .collect();

    Ok(UserAccountDetail {
        user: user.to_string(),
        host: host.to_string(),
        plugin,
        is_role,
        is_current_user: user == caps.current_user_name && host == caps.current_user_host,
        account_locked,
        password_expired,
        password_last_changed,
        password_lifetime,
        max_questions,
        max_updates,
        max_connections,
        max_user_connections,
        tls,
        global_privileges: global_privs.into_iter().collect(),
        global_grant_option,
        schema_grants,
        object_grants: object_map.into_values().collect(),
        assigned_roles,
        default_roles,
        raw_grants,
    })
}

fn format_tls_clause(tls: &TlsRequirement) -> String {
    match tls {
        TlsRequirement::None => "REQUIRE NONE".to_string(),
        TlsRequirement::Ssl => "REQUIRE SSL".to_string(),
        TlsRequirement::X509 => "REQUIRE X509".to_string(),
        TlsRequirement::Specified {
            cipher,
            issuer,
            subject,
        } => {
            let mut parts = Vec::new();
            if !cipher.trim().is_empty() {
                parts.push(format!("CIPHER {}", quote_single(cipher.trim())));
            }
            if !issuer.trim().is_empty() {
                parts.push(format!("ISSUER {}", quote_single(issuer.trim())));
            }
            if !subject.trim().is_empty() {
                parts.push(format!("SUBJECT {}", quote_single(subject.trim())));
            }
            if parts.is_empty() {
                "REQUIRE NONE".to_string()
            } else {
                format!("REQUIRE {}", parts.join(" "))
            }
        }
    }
}

fn format_expire_clause(mode: &PasswordExpireMode) -> String {
    match mode {
        PasswordExpireMode::Default => "PASSWORD EXPIRE DEFAULT".to_string(),
        PasswordExpireMode::Never => "PASSWORD EXPIRE NEVER".to_string(),
        PasswordExpireMode::Now => "PASSWORD EXPIRE".to_string(),
        PasswordExpireMode::Interval { days } => format!("PASSWORD EXPIRE INTERVAL {days} DAY"),
    }
}

fn format_schema_scope(schema: &str) -> String {
    if schema == "*" {
        "*.*".to_string()
    } else {
        format!("{}.*", quote_ident(schema))
    }
}

fn format_object_scope(scope_kind: &str, schema: &str, object_name: &str) -> String {
    let qualified = format!("{}.{}", quote_ident(schema), quote_ident(object_name));
    match scope_kind.to_ascii_lowercase().as_str() {
        "procedure" => format!("PROCEDURE {qualified}"),
        "function" => format!("FUNCTION {qualified}"),
        _ => qualified,
    }
}

/// Computes the minimal SQL statement diff between `original` and `draft` (`P9-T08`).
///
/// Returns `(exec_statements, redacted_statements, warnings)`.
#[must_use]
pub fn build_user_change_sql(
    original: Option<&UserAccountDetail>,
    draft: &UserAccountDraft,
    supports_roles: bool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut exec_stmts: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    let target = AccountId::new(&draft.user, &draft.host);
    let target_sql = target.format_sql();

    if draft.global_privileges.iter().any(|p| p == "SUPER") {
        warnings.push(
            "SUPER privilege is deprecated in MySQL 8; prefer granular dynamic privileges."
                .to_string(),
        );
    }

    if draft.is_new {
        if draft.is_role {
            exec_stmts.push(format!("CREATE ROLE IF NOT EXISTS {target_sql}"));
        } else {
            let mut stmt = format!("CREATE USER {target_sql}");
            let plugin = draft.plugin.trim();
            if let Some(pwd) = draft.password.as_deref().filter(|p| !p.is_empty()) {
                if plugin.is_empty() {
                    stmt.push_str(&format!(" IDENTIFIED BY {}", quote_single(pwd)));
                } else {
                    stmt.push_str(&format!(
                        " IDENTIFIED WITH {} BY {}",
                        quote_ident(plugin),
                        quote_single(pwd)
                    ));
                }
            } else if !plugin.is_empty() {
                stmt.push_str(&format!(" IDENTIFIED WITH {}", quote_ident(plugin)));
            }
            if !matches!(draft.tls, TlsRequirement::None) {
                stmt.push(' ');
                stmt.push_str(&format_tls_clause(&draft.tls));
            }
            if draft.max_questions > 0
                || draft.max_updates > 0
                || draft.max_connections > 0
                || draft.max_user_connections > 0
            {
                stmt.push_str(&format!(
                    " WITH MAX_QUERIES_PER_HOUR {} MAX_UPDATES_PER_HOUR {} MAX_CONNECTIONS_PER_HOUR {} MAX_USER_CONNECTIONS {}",
                    draft.max_questions,
                    draft.max_updates,
                    draft.max_connections,
                    draft.max_user_connections
                ));
            }
            if let Some(ref exp) = draft.password_expire {
                stmt.push(' ');
                stmt.push_str(&format_expire_clause(exp));
            }
            if draft.account_locked {
                stmt.push_str(" ACCOUNT LOCK");
            }
            exec_stmts.push(stmt);
        }
    } else if let Some(orig) = original {
        if orig.is_current_user {
            warnings.push(
                "You are modifying your currently logged-in account; locking or revoking privileges may disconnect or lock you out."
                    .to_string(),
            );
        }
        let orig_acc = AccountId::new(&orig.user, &orig.host);
        if orig_acc != target {
            exec_stmts.push(format!(
                "RENAME USER {} TO {target_sql}",
                orig_acc.format_sql()
            ));
        }

        if !draft.is_role {
            let mut alter_parts: Vec<String> = Vec::new();
            let pwd_changed = draft.password.as_deref().is_some_and(|p| !p.is_empty());
            let plugin_changed = !draft.plugin.trim().is_empty() && draft.plugin != orig.plugin;
            if pwd_changed || plugin_changed {
                let plugin = if draft.plugin.trim().is_empty() {
                    &orig.plugin
                } else {
                    draft.plugin.trim()
                };
                if let Some(pwd) = draft.password.as_deref().filter(|p| !p.is_empty()) {
                    alter_parts.push(format!(
                        "IDENTIFIED WITH {} BY {}",
                        quote_ident(plugin),
                        quote_single(pwd)
                    ));
                } else {
                    alter_parts.push(format!("IDENTIFIED WITH {}", quote_ident(plugin)));
                }
            }
            if draft.tls != orig.tls {
                alter_parts.push(format_tls_clause(&draft.tls));
            }
            if draft.max_questions != orig.max_questions
                || draft.max_updates != orig.max_updates
                || draft.max_connections != orig.max_connections
                || draft.max_user_connections != orig.max_user_connections
            {
                alter_parts.push(format!(
                    "WITH MAX_QUERIES_PER_HOUR {} MAX_UPDATES_PER_HOUR {} MAX_CONNECTIONS_PER_HOUR {} MAX_USER_CONNECTIONS {}",
                    draft.max_questions,
                    draft.max_updates,
                    draft.max_connections,
                    draft.max_user_connections
                ));
            }
            if let Some(ref exp) = draft.password_expire {
                alter_parts.push(format_expire_clause(exp));
            }
            if draft.account_locked != orig.account_locked {
                alter_parts.push(if draft.account_locked {
                    "ACCOUNT LOCK".to_string()
                } else {
                    "ACCOUNT UNLOCK".to_string()
                });
            }
            if !alter_parts.is_empty() {
                exec_stmts.push(format!("ALTER USER {target_sql} {}", alter_parts.join(" ")));
            }
        }
    }

    // Global privileges diff
    let orig_global: BTreeSet<String> = original
        .map(|o| {
            o.global_privileges
                .iter()
                .filter(|p| p.as_str() != "USAGE")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let new_global: BTreeSet<String> = draft
        .global_privileges
        .iter()
        .filter(|p| p.as_str() != "USAGE")
        .cloned()
        .collect();
    let orig_global_go = original.is_some_and(|o| o.global_grant_option);

    let removed_global: Vec<String> = orig_global.difference(&new_global).cloned().collect();
    let added_global: Vec<String> = new_global.difference(&orig_global).cloned().collect();

    if !removed_global.is_empty() {
        if removed_global.iter().any(|p| p == "ALL PRIVILEGES") {
            exec_stmts.push(format!(
                "REVOKE ALL PRIVILEGES, GRANT OPTION FROM {target_sql}"
            ));
        } else {
            exec_stmts.push(format!(
                "REVOKE {} ON *.* FROM {target_sql}",
                removed_global.join(", ")
            ));
        }
    }
    if orig_global_go && !draft.global_grant_option && !new_global.is_empty() {
        exec_stmts.push(format!("REVOKE GRANT OPTION ON *.* FROM {target_sql}"));
    }
    if !added_global.is_empty() {
        let mut stmt = format!("GRANT {} ON *.* TO {target_sql}", added_global.join(", "));
        if draft.global_grant_option {
            stmt.push_str(" WITH GRANT OPTION");
        }
        exec_stmts.push(stmt);
    } else if !orig_global_go && draft.global_grant_option && !new_global.is_empty() {
        exec_stmts.push(format!(
            "GRANT {} ON *.* TO {target_sql} WITH GRANT OPTION",
            new_global.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }

    // Schema privileges diff
    let orig_schemas: BTreeMap<String, (BTreeSet<String>, bool)> = original
        .map(|o| {
            o.schema_grants
                .iter()
                .map(|s| {
                    (
                        s.schema.clone(),
                        (s.privileges.iter().cloned().collect(), s.with_grant_option),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let new_schemas: BTreeMap<String, (BTreeSet<String>, bool)> = draft
        .schema_grants
        .iter()
        .map(|s| {
            (
                s.schema.clone(),
                (s.privileges.iter().cloned().collect(), s.with_grant_option),
            )
        })
        .collect();

    for (schema, (orig_privs, orig_go)) in &orig_schemas {
        let scope_sql = format_schema_scope(schema);
        match new_schemas.get(schema) {
            None => {
                if !orig_privs.is_empty() {
                    let list = orig_privs.iter().cloned().collect::<Vec<_>>().join(", ");
                    exec_stmts.push(format!("REVOKE {list} ON {scope_sql} FROM {target_sql}"));
                }
                if *orig_go {
                    exec_stmts.push(format!(
                        "REVOKE GRANT OPTION ON {scope_sql} FROM {target_sql}"
                    ));
                }
            }
            Some((new_privs, new_go)) => {
                let removed: Vec<String> = orig_privs.difference(new_privs).cloned().collect();
                if !removed.is_empty() {
                    exec_stmts.push(format!(
                        "REVOKE {} ON {scope_sql} FROM {target_sql}",
                        removed.join(", ")
                    ));
                }
                if *orig_go && !new_go && !new_privs.is_empty() {
                    exec_stmts.push(format!(
                        "REVOKE GRANT OPTION ON {scope_sql} FROM {target_sql}"
                    ));
                }
            }
        }
    }

    for (schema, (new_privs, new_go)) in &new_schemas {
        if new_privs.is_empty() {
            continue;
        }
        let scope_sql = format_schema_scope(schema);
        let (orig_privs, orig_go) = orig_schemas
            .get(schema)
            .cloned()
            .unwrap_or_else(|| (BTreeSet::new(), false));
        let added: Vec<String> = new_privs.difference(&orig_privs).cloned().collect();
        if !added.is_empty() {
            let mut stmt = format!("GRANT {} ON {scope_sql} TO {target_sql}", added.join(", "));
            if *new_go {
                stmt.push_str(" WITH GRANT OPTION");
            }
            exec_stmts.push(stmt);
        } else if !orig_go && *new_go {
            let all_list = new_privs.iter().cloned().collect::<Vec<_>>().join(", ");
            exec_stmts.push(format!(
                "GRANT {all_list} ON {scope_sql} TO {target_sql} WITH GRANT OPTION"
            ));
        }
    }

    // Object & Column privileges diff
    let obj_key = |o: &ObjectGrantEntry| {
        (
            o.scope_kind.to_ascii_lowercase(),
            o.schema.clone(),
            o.object_name.clone(),
        )
    };
    let orig_objs: BTreeMap<(String, String, String), &ObjectGrantEntry> = original
        .map(|o| o.object_grants.iter().map(|e| (obj_key(e), e)).collect())
        .unwrap_or_default();
    let new_objs: BTreeMap<(String, String, String), &ObjectGrantEntry> = draft
        .object_grants
        .iter()
        .map(|e| (obj_key(e), e))
        .collect();

    for (key, orig_entry) in &orig_objs {
        let scope_sql = format_object_scope(&key.0, &key.1, &key.2);
        let matching_new = new_objs.get(key);
        let changed = match matching_new {
            None => true,
            Some(ne) => {
                ne.privileges != orig_entry.privileges
                    || ne.column_privileges != orig_entry.column_privileges
                    || ne.with_grant_option != orig_entry.with_grant_option
            }
        };
        if changed {
            let mut items: Vec<String> = orig_entry.privileges.clone();
            for cp in &orig_entry.column_privileges {
                if !cp.columns.is_empty() {
                    let cols = cp
                        .columns
                        .iter()
                        .map(|c| quote_ident(c))
                        .collect::<Vec<_>>()
                        .join(", ");
                    items.push(format!("{} ({cols})", cp.privilege));
                }
            }
            if !items.is_empty() {
                exec_stmts.push(format!(
                    "REVOKE {} ON {scope_sql} FROM {target_sql}",
                    items.join(", ")
                ));
            }
            if orig_entry.with_grant_option {
                exec_stmts.push(format!(
                    "REVOKE GRANT OPTION ON {scope_sql} FROM {target_sql}"
                ));
            }
        }
    }

    for (key, new_entry) in &new_objs {
        let changed = match orig_objs.get(key) {
            None => true,
            Some(oe) => {
                oe.privileges != new_entry.privileges
                    || oe.column_privileges != new_entry.column_privileges
                    || oe.with_grant_option != new_entry.with_grant_option
            }
        };
        if !changed {
            continue;
        }
        let scope_sql = format_object_scope(&key.0, &key.1, &key.2);
        let mut items: Vec<String> = new_entry.privileges.clone();
        for cp in &new_entry.column_privileges {
            if !cp.columns.is_empty() {
                let cols = cp
                    .columns
                    .iter()
                    .map(|c| quote_ident(c))
                    .collect::<Vec<_>>()
                    .join(", ");
                items.push(format!("{} ({cols})", cp.privilege));
            }
        }
        if !items.is_empty() {
            let mut stmt = format!("GRANT {} ON {scope_sql} TO {target_sql}", items.join(", "));
            if new_entry.with_grant_option {
                stmt.push_str(" WITH GRANT OPTION");
            }
            exec_stmts.push(stmt);
        }
    }

    // MySQL 8 Roles diff
    if supports_roles {
        let orig_roles: BTreeMap<AccountId, bool> = original
            .map(|o| {
                o.assigned_roles
                    .iter()
                    .map(|r| {
                        (
                            AccountId::new(&r.role_user, &r.role_host),
                            r.with_admin_option,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let new_roles: BTreeMap<AccountId, bool> = draft
            .assigned_roles
            .iter()
            .map(|r| {
                (
                    AccountId::new(&r.role_user, &r.role_host),
                    r.with_admin_option,
                )
            })
            .collect();

        for (role_id, orig_admin) in &orig_roles {
            match new_roles.get(role_id) {
                None => {
                    exec_stmts.push(format!("REVOKE {} FROM {target_sql}", role_id.format_sql()));
                }
                Some(new_admin) if orig_admin != new_admin => {
                    exec_stmts.push(format!("REVOKE {} FROM {target_sql}", role_id.format_sql()));
                }
                _ => {}
            }
        }
        for (role_id, new_admin) in &new_roles {
            let needs_grant = match orig_roles.get(role_id) {
                None => true,
                Some(orig_admin) => orig_admin != new_admin,
            };
            if needs_grant {
                let mut stmt = format!("GRANT {} TO {target_sql}", role_id.format_sql());
                if *new_admin {
                    stmt.push_str(" WITH ADMIN OPTION");
                }
                exec_stmts.push(stmt);
            }
        }

        if let Some(ref def_spec) = draft.default_roles_spec {
            let clause = match def_spec {
                DefaultRolesSpec::None => "NONE".to_string(),
                DefaultRolesSpec::All => "ALL".to_string(),
                DefaultRolesSpec::Except { roles } if roles.is_empty() => "ALL".to_string(),
                DefaultRolesSpec::Except { roles } => format!(
                    "ALL EXCEPT {}",
                    roles
                        .iter()
                        .map(AccountId::format_sql)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                DefaultRolesSpec::List { roles } if roles.is_empty() => "NONE".to_string(),
                DefaultRolesSpec::List { roles } => roles
                    .iter()
                    .map(AccountId::format_sql)
                    .collect::<Vec<_>>()
                    .join(", "),
            };
            exec_stmts.push(format!("SET DEFAULT ROLE {clause} TO {target_sql}"));
        }
    }

    let redacted: Vec<String> = exec_stmts.iter().map(|s| redact_sql_passwords(s)).collect();
    (exec_stmts, redacted, warnings)
}

/// Builds SQL for a quick toolbar action (`Drop`, `RevokeAll`, `Lock`, `Unlock`, `ExpirePassword`).
#[must_use]
pub fn build_quick_action_sql(action: &UserQuickAction) -> Vec<String> {
    match action {
        UserQuickAction::Drop {
            user,
            host,
            is_role,
        } => {
            let acc = AccountId::new(user, host).format_sql();
            if *is_role {
                vec![format!("DROP ROLE IF EXISTS {acc}")]
            } else {
                vec![format!("DROP USER {acc}")]
            }
        }
        UserQuickAction::RevokeAll { user, host } => {
            let acc = AccountId::new(user, host).format_sql();
            vec![format!("REVOKE ALL PRIVILEGES, GRANT OPTION FROM {acc}")]
        }
        UserQuickAction::Lock { user, host } => {
            let acc = AccountId::new(user, host).format_sql();
            vec![format!("ALTER USER {acc} ACCOUNT LOCK")]
        }
        UserQuickAction::Unlock { user, host } => {
            let acc = AccountId::new(user, host).format_sql();
            vec![format!("ALTER USER {acc} ACCOUNT UNLOCK")]
        }
        UserQuickAction::ExpirePassword { user, host } => {
            let acc = AccountId::new(user, host).format_sql();
            vec![format!("ALTER USER {acc} PASSWORD EXPIRE")]
        }
    }
}

/// Executes user/privilege SQL statements sequentially, redacting passwords in all outputs.
pub async fn run_user_statements(conn: &mut Conn, exec_stmts: &[String]) -> UserApplyReport {
    let mut results = Vec::with_capacity(exec_stmts.len());
    let mut all_ok = true;
    let mut any_ok = false;

    for (index, raw_sql) in exec_stmts.iter().enumerate() {
        let start = Instant::now();
        let res = conn.query_drop(raw_sql.as_str()).await;
        let duration_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        let safe_sql = redact_sql_passwords(raw_sql);
        match res {
            Ok(()) => {
                any_ok = true;
                results.push(UserApplyStepResult {
                    index,
                    sql: safe_sql,
                    success: true,
                    duration_ms,
                    error: None,
                });
            }
            Err(err) => {
                all_ok = false;
                let mapped = map_mysql_async_error(&err);
                results.push(UserApplyStepResult {
                    index,
                    sql: safe_sql,
                    success: false,
                    duration_ms,
                    error: Some(mapped),
                });
                break;
            }
        }
    }

    UserApplyReport {
        success: all_ok,
        partial_applied: !all_ok && any_ok,
        results,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_create_user_redacts_password_and_grants_schema() {
        let draft = UserAccountDraft {
            is_new: true,
            is_role: false,
            original_user: None,
            original_host: None,
            user: "app_svc".into(),
            host: "10.0.%".into(),
            plugin: "caching_sha2_password".into(),
            password: Some("SuperSecret123!".into()),
            account_locked: false,
            password_expire: None,
            max_questions: 100,
            max_updates: 0,
            max_connections: 10,
            max_user_connections: 5,
            tls: TlsRequirement::Ssl,
            global_privileges: vec![],
            global_grant_option: false,
            schema_grants: vec![SchemaGrantEntry {
                schema: "qf_test".into(),
                privileges: vec!["SELECT".into(), "INSERT".into()],
                with_grant_option: false,
            }],
            object_grants: vec![],
            assigned_roles: vec![],
            default_roles_spec: None,
        };

        let (exec_stmts, redacted, warnings) = build_user_change_sql(None, &draft, true);
        assert!(warnings.is_empty());
        assert_eq!(exec_stmts.len(), 2);
        assert!(exec_stmts[0].contains("SuperSecret123!"));
        assert!(!redacted[0].contains("SuperSecret123!"));
        assert!(redacted[0].contains("IDENTIFIED WITH `caching_sha2_password` BY '***'"));
        assert_eq!(
            redacted[1],
            "GRANT INSERT, SELECT ON `qf_test`.* TO 'app_svc'@'10.0.%'"
        );
    }

    #[test]
    fn build_diff_for_existing_user_generates_minimal_revoke_and_grant() {
        let orig = UserAccountDetail {
            user: "alice".into(),
            host: "%".into(),
            plugin: "caching_sha2_password".into(),
            is_role: false,
            is_current_user: true,
            account_locked: false,
            password_expired: false,
            password_last_changed: None,
            password_lifetime: None,
            max_questions: 0,
            max_updates: 0,
            max_connections: 0,
            max_user_connections: 0,
            tls: TlsRequirement::None,
            global_privileges: vec!["PROCESS".into()],
            global_grant_option: false,
            schema_grants: vec![SchemaGrantEntry {
                schema: "db1".into(),
                privileges: vec!["SELECT".into(), "DELETE".into()],
                with_grant_option: false,
            }],
            object_grants: vec![],
            assigned_roles: vec![],
            default_roles: vec![],
            raw_grants: vec![],
        };

        let draft = UserAccountDraft {
            is_new: false,
            is_role: false,
            original_user: Some("alice".into()),
            original_host: Some("%".into()),
            user: "alice".into(),
            host: "%".into(),
            plugin: "caching_sha2_password".into(),
            password: None,
            account_locked: true,
            password_expire: None,
            max_questions: 0,
            max_updates: 0,
            max_connections: 0,
            max_user_connections: 0,
            tls: TlsRequirement::None,
            global_privileges: vec!["PROCESS".into(), "RELOAD".into()],
            global_grant_option: false,
            schema_grants: vec![SchemaGrantEntry {
                schema: "db1".into(),
                privileges: vec!["SELECT".into(), "UPDATE".into()],
                with_grant_option: false,
            }],
            object_grants: vec![],
            assigned_roles: vec![],
            default_roles_spec: None,
        };

        let (exec_stmts, _, warnings) = build_user_change_sql(Some(&orig), &draft, true);
        assert!(!warnings.is_empty());
        assert!(exec_stmts
            .iter()
            .any(|s| s == "ALTER USER 'alice'@'%' ACCOUNT LOCK"));
        assert!(exec_stmts
            .iter()
            .any(|s| s == "GRANT RELOAD ON *.* TO 'alice'@'%'"));
        assert!(exec_stmts
            .iter()
            .any(|s| s == "REVOKE DELETE ON `db1`.* FROM 'alice'@'%'"));
        assert!(exec_stmts
            .iter()
            .any(|s| s == "GRANT UPDATE ON `db1`.* TO 'alice'@'%'"));
    }
}
