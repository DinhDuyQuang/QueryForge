import { SvelteMap } from 'svelte/reactivity';
import { pushToast } from '../components';
import { translateError } from '../i18n/index.svelte';
import { normalizeAppError } from '../ipc/client';
import type { ColumnInfo } from '../ipc/bindings/ColumnInfo';
import type { ForeignKeyInfo } from '../ipc/bindings/ForeignKeyInfo';
import type { IndexInfo } from '../ipc/bindings/IndexInfo';
import type { RoutineInfo } from '../ipc/bindings/RoutineInfo';
import type { SchemaInfo } from '../ipc/bindings/SchemaInfo';
import type { TableInfo } from '../ipc/bindings/TableInfo';
import type { TriggerInfo } from '../ipc/bindings/TriggerInfo';
import type { ViewInfo } from '../ipc/bindings/ViewInfo';
import {
  metaListColumns,
  metaListForeignKeys,
  metaListIndexes,
  metaListRoutines,
  metaListSchemas,
  metaListTables,
  metaListTriggers,
  metaListViews,
  metaRefresh,
  onMetaChanged,
  setDefaultSchema as ipcSetDefaultSchema,
} from '../ipc/meta';

const schemasBySession = new SvelteMap<string, SchemaInfo[]>();
const tablesByKey = new SvelteMap<string, TableInfo[]>();
const viewsByKey = new SvelteMap<string, ViewInfo[]>();
const routinesByKey = new SvelteMap<string, RoutineInfo[]>();
const triggersByKey = new SvelteMap<string, TriggerInfo[]>();
const columnsByKey = new SvelteMap<string, ColumnInfo[]>();
const indexesByKey = new SvelteMap<string, IndexInfo[]>();
const fksByKey = new SvelteMap<string, ForeignKeyInfo[]>();
const defaultSchemaOverrides = new SvelteMap<string, string>();

let showSystemSchemas = $state(false);

function isTauriRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__)
  );
}

const sk = (sid: string, schema: string) => `${sid}::${schema}`;
const tk = (sid: string, schema: string, table: string) => `${sid}::${schema}::${table}`;

export function getShowSystemSchemas(): boolean {
  return showSystemSchemas;
}

export function setShowSystemSchemas(show: boolean): void {
  showSystemSchemas = show;
}

export function getCachedSchemas(sessionId: string): readonly SchemaInfo[] {
  const all = schemasBySession.get(sessionId) ?? [];
  return showSystemSchemas ? all : all.filter((s) => !s.is_system);
}

export function getCachedTables(sessionId: string, schema: string): readonly TableInfo[] {
  return tablesByKey.get(sk(sessionId, schema)) ?? [];
}

export function getCachedViews(sessionId: string, schema: string): readonly ViewInfo[] {
  return viewsByKey.get(sk(sessionId, schema)) ?? [];
}

export function getCachedRoutines(sessionId: string, schema: string): readonly RoutineInfo[] {
  return routinesByKey.get(sk(sessionId, schema)) ?? [];
}

export function getCachedTriggers(sessionId: string, schema: string): readonly TriggerInfo[] {
  return triggersByKey.get(sk(sessionId, schema)) ?? [];
}

export function getCachedColumns(
  sessionId: string,
  schema: string,
  table: string,
): readonly ColumnInfo[] {
  return columnsByKey.get(tk(sessionId, schema, table)) ?? [];
}

export function getCachedIndexes(
  sessionId: string,
  schema: string,
  table: string,
): readonly IndexInfo[] {
  return indexesByKey.get(tk(sessionId, schema, table)) ?? [];
}

export function getCachedForeignKeys(
  sessionId: string,
  schema: string,
  table: string,
): readonly ForeignKeyInfo[] {
  return fksByKey.get(tk(sessionId, schema, table)) ?? [];
}

export function getDefaultSchemaOverride(sessionId: string): string | undefined {
  return defaultSchemaOverrides.get(sessionId);
}

export async function loadSchemas(sessionId: string): Promise<readonly SchemaInfo[]> {
  if (!isTauriRuntime()) return [];
  try {
    const list = await metaListSchemas(sessionId, true);
    schemasBySession.set(sessionId, list);
    return getCachedSchemas(sessionId);
  } catch (err) {
    pushToast(translateError(normalizeAppError(err)), 'error');
    return [];
  }
}

export async function loadSchemaObjects(sessionId: string, schema: string): Promise<void> {
  if (!isTauriRuntime()) return;
  const key = sk(sessionId, schema);
  try {
    const [tables, views, routines, triggers] = await Promise.all([
      metaListTables(sessionId, schema),
      metaListViews(sessionId, schema),
      metaListRoutines(sessionId, schema),
      metaListTriggers(sessionId, schema),
    ]);
    tablesByKey.set(key, tables);
    viewsByKey.set(key, views);
    routinesByKey.set(key, routines);
    triggersByKey.set(key, triggers);
  } catch (err) {
    pushToast(translateError(normalizeAppError(err)), 'error');
  }
}

export async function loadTableDetails(
  sessionId: string,
  schema: string,
  table: string,
): Promise<void> {
  if (!isTauriRuntime()) return;
  const key = tk(sessionId, schema, table);
  try {
    const [cols, idxs, fks] = await Promise.all([
      metaListColumns(sessionId, schema, table),
      metaListIndexes(sessionId, schema, table),
      metaListForeignKeys(sessionId, schema, table),
    ]);
    columnsByKey.set(key, cols);
    indexesByKey.set(key, idxs);
    fksByKey.set(key, fks);
  } catch (err) {
    pushToast(translateError(normalizeAppError(err)), 'error');
  }
}

export async function refreshSessionMeta(
  sessionId: string,
  schema: string | null = null,
  table: string | null = null,
): Promise<void> {
  if (schema && table) {
    columnsByKey.delete(tk(sessionId, schema, table));
    indexesByKey.delete(tk(sessionId, schema, table));
    fksByKey.delete(tk(sessionId, schema, table));
  } else if (schema) {
    const prefix = `${sessionId}::${schema}`;
    tablesByKey.delete(prefix);
    viewsByKey.delete(prefix);
    routinesByKey.delete(prefix);
    triggersByKey.delete(prefix);
  } else {
    schemasBySession.delete(sessionId);
  }
  if (!isTauriRuntime()) return;
  await metaRefresh(sessionId, schema, table);
  await loadSchemas(sessionId);
  if (schema) {
    await loadSchemaObjects(sessionId, schema);
  }
}

export async function changeDefaultSchema(sessionId: string, schema: string): Promise<void> {
  if (!isTauriRuntime()) {
    defaultSchemaOverrides.set(sessionId, schema);
    return;
  }
  await ipcSetDefaultSchema(sessionId, schema);
  defaultSchemaOverrides.set(sessionId, schema);
}

export async function subscribeMetaEvents(): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return onMetaChanged((ev) => {
    void loadSchemas(ev.session_id);
    if (ev.schema) {
      void loadSchemaObjects(ev.session_id, ev.schema);
    }
  });
}

/**
 * Matches an object name against a wildcard filter (`*` -> `.*`).
 */
export function matchesWildcard(name: string, pattern: string): boolean {
  const q = pattern.trim().toLowerCase();
  if (!q) return true;
  if (!q.includes('*')) {
    return name.toLowerCase().includes(q);
  }
  const escaped = q.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replaceAll('*', '.*');
  return new RegExp(`^${escaped}$`).test(name.toLowerCase());
}
