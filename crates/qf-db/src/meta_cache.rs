//! Per-session lazy metadata cache with DDL-driven invalidation (`P4-T02`).

use crate::meta::{
    ColumnInfo, EventInfo, ForeignKeyInfo, IndexInfo, RoutineInfo, SchemaInfo, TableInfo,
    TriggerInfo, ViewInfo,
};
use qf_sql::{split, SqlMode, StatementKind};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Default)]
struct SessionMeta {
    schemas: Option<Vec<SchemaInfo>>,
    tables: HashMap<String, Vec<TableInfo>>,
    views: HashMap<String, Vec<ViewInfo>>,
    routines: HashMap<String, Vec<RoutineInfo>>,
    triggers: HashMap<String, Vec<TriggerInfo>>,
    events: HashMap<String, Vec<EventInfo>>,
    columns: HashMap<(String, String), Vec<ColumnInfo>>,
    indexes: HashMap<(String, String), Vec<IndexInfo>>,
    foreign_keys: HashMap<(String, String), Vec<ForeignKeyInfo>>,
}

/// Thread-safe per-session metadata cache.
#[derive(Clone, Default)]
pub struct MetaCache {
    sessions: Arc<RwLock<HashMap<String, SessionMeta>>>,
}

impl MetaCache {
    /// Creates an empty [`MetaCache`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes all cached metadata for `session_id`.
    pub async fn invalidate_session(&self, session_id: &str) {
        self.sessions.write().await.remove(session_id);
    }

    /// Clears cached objects inside `schema` for `session_id`.
    pub async fn invalidate_schema(&self, session_id: &str, schema: &str) {
        let mut map = self.sessions.write().await;
        let Some(sess) = map.get_mut(session_id) else {
            return;
        };
        sess.schemas = None;
        sess.tables.remove(schema);
        sess.views.remove(schema);
        sess.routines.remove(schema);
        sess.triggers.remove(schema);
        sess.events.remove(schema);
        sess.columns.retain(|(s, _), _| s != schema);
        sess.indexes.retain(|(s, _), _| s != schema);
        sess.foreign_keys.retain(|(s, _), _| s != schema);
    }

    /// Clears cached columns/indexes/FKs for `schema.table` and invalidates table/trigger lists.
    pub async fn invalidate_table(&self, session_id: &str, schema: &str, table: &str) {
        let mut map = self.sessions.write().await;
        let Some(sess) = map.get_mut(session_id) else {
            return;
        };
        sess.tables.remove(schema);
        sess.triggers.remove(schema);
        let key = (schema.to_string(), table.to_string());
        sess.columns.remove(&key);
        sess.indexes.remove(&key);
        sess.foreign_keys.remove(&key);
    }

    /// Inspects executed SQL using `qf_sql::split`; if any statement is DDL,
    /// invalidates either the active schema or the whole session cache.
    pub async fn invalidate_for_sql(
        &self,
        session_id: &str,
        sql: &str,
        current_schema: Option<&str>,
    ) {
        let stmts = split(sql, SqlMode::default());
        let has_ddl = stmts.iter().any(|s| {
            matches!(
                s.kind,
                StatementKind::Create | StatementKind::Alter | StatementKind::Drop
            )
        });
        if !has_ddl {
            return;
        }
        let upper = sql.to_ascii_uppercase();
        if upper.contains("DATABASE") || upper.contains("SCHEMA") {
            self.invalidate_session(session_id).await;
        } else if let Some(schema) = current_schema {
            self.invalidate_schema(session_id, schema).await;
        } else {
            self.invalidate_session(session_id).await;
        }
    }

    pub async fn get_schemas(&self, session_id: &str) -> Option<Vec<SchemaInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.schemas.clone())
    }

    pub async fn set_schemas(&self, session_id: &str, data: Vec<SchemaInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .schemas = Some(data);
    }

    pub async fn get_tables(&self, session_id: &str, schema: &str) -> Option<Vec<TableInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.tables.get(schema).cloned())
    }

    pub async fn set_tables(&self, session_id: &str, schema: &str, data: Vec<TableInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .tables
            .insert(schema.to_string(), data);
    }

    pub async fn get_views(&self, session_id: &str, schema: &str) -> Option<Vec<ViewInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.views.get(schema).cloned())
    }

    pub async fn set_views(&self, session_id: &str, schema: &str, data: Vec<ViewInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .views
            .insert(schema.to_string(), data);
    }

    pub async fn get_routines(&self, session_id: &str, schema: &str) -> Option<Vec<RoutineInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.routines.get(schema).cloned())
    }

    pub async fn set_routines(&self, session_id: &str, schema: &str, data: Vec<RoutineInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .routines
            .insert(schema.to_string(), data);
    }

    pub async fn get_triggers(&self, session_id: &str, schema: &str) -> Option<Vec<TriggerInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.triggers.get(schema).cloned())
    }

    pub async fn set_triggers(&self, session_id: &str, schema: &str, data: Vec<TriggerInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .triggers
            .insert(schema.to_string(), data);
    }

    pub async fn get_events(&self, session_id: &str, schema: &str) -> Option<Vec<EventInfo>> {
        self.sessions
            .read()
            .await
            .get(session_id)
            .and_then(|s| s.events.get(schema).cloned())
    }

    pub async fn set_events(&self, session_id: &str, schema: &str, data: Vec<EventInfo>) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .events
            .insert(schema.to_string(), data);
    }

    pub async fn get_columns(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Option<Vec<ColumnInfo>> {
        self.sessions.read().await.get(session_id).and_then(|s| {
            s.columns
                .get(&(schema.to_string(), table.to_string()))
                .cloned()
        })
    }

    pub async fn set_columns(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
        data: Vec<ColumnInfo>,
    ) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .columns
            .insert((schema.to_string(), table.to_string()), data);
    }

    pub async fn get_indexes(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Option<Vec<IndexInfo>> {
        self.sessions.read().await.get(session_id).and_then(|s| {
            s.indexes
                .get(&(schema.to_string(), table.to_string()))
                .cloned()
        })
    }

    pub async fn set_indexes(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
        data: Vec<IndexInfo>,
    ) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .indexes
            .insert((schema.to_string(), table.to_string()), data);
    }

    pub async fn get_foreign_keys(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
    ) -> Option<Vec<ForeignKeyInfo>> {
        self.sessions.read().await.get(session_id).and_then(|s| {
            s.foreign_keys
                .get(&(schema.to_string(), table.to_string()))
                .cloned()
        })
    }

    pub async fn set_foreign_keys(
        &self,
        session_id: &str,
        schema: &str,
        table: &str,
        data: Vec<ForeignKeyInfo>,
    ) {
        self.sessions
            .write()
            .await
            .entry(session_id.to_string())
            .or_default()
            .foreign_keys
            .insert((schema.to_string(), table.to_string()), data);
    }
}
