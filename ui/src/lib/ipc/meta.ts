import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand } from './client';
import type { BulkColumnEntry } from './bindings/BulkColumnEntry';
import type { ColumnInfo } from './bindings/ColumnInfo';
import type { DdlExecReport } from './bindings/DdlExecReport';
import type { EventInfo } from './bindings/EventInfo';
import type { ForeignKeyInfo } from './bindings/ForeignKeyInfo';
import type { IndexInfo } from './bindings/IndexInfo';
import type { MetaChangedEvent } from './bindings/MetaChangedEvent';
import type { ObjectKind } from './bindings/ObjectKind';
import type { RoutineInfo } from './bindings/RoutineInfo';
import type { SchemaInfo } from './bindings/SchemaInfo';
import type { TableInfo } from './bindings/TableInfo';
import type { TableModel } from './bindings/TableModel';
import type { TriggerInfo } from './bindings/TriggerInfo';
import type { ViewInfo } from './bindings/ViewInfo';

export function metaListSchemas(sessionId: string, includeSystem: boolean): Promise<SchemaInfo[]> {
  return invokeCommand<SchemaInfo[]>('meta_list_schemas', { sessionId, includeSystem });
}

export function metaListTables(sessionId: string, schema: string): Promise<TableInfo[]> {
  return invokeCommand<TableInfo[]>('meta_list_tables', { sessionId, schema });
}

export function metaListViews(sessionId: string, schema: string): Promise<ViewInfo[]> {
  return invokeCommand<ViewInfo[]>('meta_list_views', { sessionId, schema });
}

export function metaListRoutines(sessionId: string, schema: string): Promise<RoutineInfo[]> {
  return invokeCommand<RoutineInfo[]>('meta_list_routines', { sessionId, schema });
}

export function metaListTriggers(sessionId: string, schema: string): Promise<TriggerInfo[]> {
  return invokeCommand<TriggerInfo[]>('meta_list_triggers', { sessionId, schema });
}

export function metaListEvents(sessionId: string, schema: string): Promise<EventInfo[]> {
  return invokeCommand<EventInfo[]>('meta_list_events', { sessionId, schema });
}

export function metaListColumns(
  sessionId: string,
  schema: string,
  table: string,
): Promise<ColumnInfo[]> {
  return invokeCommand<ColumnInfo[]>('meta_list_columns', { sessionId, schema, table });
}

export function metaListIndexes(
  sessionId: string,
  schema: string,
  table: string,
): Promise<IndexInfo[]> {
  return invokeCommand<IndexInfo[]>('meta_list_indexes', { sessionId, schema, table });
}

export function metaListForeignKeys(
  sessionId: string,
  schema: string,
  table: string,
): Promise<ForeignKeyInfo[]> {
  return invokeCommand<ForeignKeyInfo[]>('meta_list_foreign_keys', { sessionId, schema, table });
}

export function metaListColumnsBulk(sessionId: string, schema: string): Promise<BulkColumnEntry[]> {
  return invokeCommand<BulkColumnEntry[]>('meta_list_columns_bulk', { sessionId, schema });
}

export function metaGetCreateDdl(
  sessionId: string,
  kind: ObjectKind,
  schema: string,
  name: string,
): Promise<string> {
  return invokeCommand<string>('meta_get_create_ddl', { sessionId, kind, schema, name });
}

export function metaRefresh(
  sessionId: string,
  schema: string | null = null,
  table: string | null = null,
): Promise<void> {
  return invokeCommand<void>('meta_refresh', { sessionId, schema, table });
}

export function setDefaultSchema(sessionId: string, schema: string): Promise<void> {
  return invokeCommand<void>('set_default_schema', { sessionId, schema });
}

export function ddlGenerateCreateTable(model: TableModel): Promise<string[]> {
  return invokeCommand<string[]>('ddl_generate_create_table', { model });
}

export function ddlGenerateAlterTable(
  oldModel: TableModel,
  newModel: TableModel,
): Promise<string[]> {
  return invokeCommand<string[]>('ddl_generate_alter_table', { old: oldModel, new: newModel });
}

export function ddlExecuteScript(
  sessionId: string,
  schema: string | null,
  statements: string[],
): Promise<DdlExecReport> {
  return invokeCommand<DdlExecReport>('ddl_execute_script', { sessionId, schema, statements });
}

export function onMetaChanged(handler: (ev: MetaChangedEvent) => void): Promise<UnlistenFn> {
  return listen<MetaChangedEvent>('meta-changed', (event) => handler(event.payload));
}
