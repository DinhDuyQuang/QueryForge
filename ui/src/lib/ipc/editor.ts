import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand } from './client';
import type { EditorTabRecord } from './bindings/EditorTabRecord';
import type { ExecOptions } from './bindings/ExecOptions';
import type { ExecutionReport } from './bindings/ExecutionReport';
import type { QueryProgressEvent } from './bindings/QueryProgressEvent';
import type { SqlFileReadResult } from './bindings/SqlFileReadResult';
import type { SqlFileStat } from './bindings/SqlFileStat';
import type { WorkspaceState } from './bindings/WorkspaceState';

export function executeSql(
  sessionId: string,
  tabId: string,
  sqlText: string,
  options: ExecOptions,
): Promise<ExecutionReport> {
  return invokeCommand<ExecutionReport>('execute_sql', {
    sessionId,
    tabId,
    sqlText,
    options,
  });
}

export function cancelTabQuery(sessionId: string, tabId: string): Promise<boolean> {
  return invokeCommand<boolean>('cancel_tab_query', { sessionId, tabId });
}

export function setTabAutocommit(
  sessionId: string,
  tabId: string,
  enabled: boolean,
): Promise<boolean> {
  return invokeCommand<boolean>('set_tab_autocommit', { sessionId, tabId, enabled });
}

export function commitTab(sessionId: string, tabId: string): Promise<void> {
  return invokeCommand<void>('commit_tab', { sessionId, tabId });
}

export function rollbackTab(sessionId: string, tabId: string): Promise<void> {
  return invokeCommand<void>('rollback_tab', { sessionId, tabId });
}

export function closeTabSession(sessionId: string, tabId: string): Promise<void> {
  return invokeCommand<void>('close_tab_session', { sessionId, tabId });
}

export function updateConnectionRowLimit(connectionId: string, rowLimit: number): Promise<void> {
  return invokeCommand<void>('update_connection_row_limit', { connectionId, rowLimit });
}

export function readSqlFile(path: string): Promise<SqlFileReadResult> {
  return invokeCommand<SqlFileReadResult>('read_sql_file', { path });
}

export function writeSqlFile(path: string, content: string): Promise<bigint> {
  return invokeCommand<bigint>('write_sql_file', { path, content });
}

export function statSqlFile(path: string): Promise<SqlFileStat> {
  return invokeCommand<SqlFileStat>('stat_sql_file', { path });
}

export function listEditorTabs(): Promise<EditorTabRecord[]> {
  return invokeCommand<EditorTabRecord[]>('list_editor_tabs', {});
}

export function saveEditorTab(tab: EditorTabRecord): Promise<void> {
  return invokeCommand<void>('save_editor_tab', { tab });
}

export function saveEditorTabsBatch(tabs: EditorTabRecord[]): Promise<void> {
  return invokeCommand<void>('save_editor_tabs_batch', { tabs });
}

export function deleteEditorTab(id: string): Promise<void> {
  return invokeCommand<void>('delete_editor_tab', { id });
}

export function getWorkspaceState(): Promise<WorkspaceState> {
  return invokeCommand<WorkspaceState>('get_workspace_state', {});
}

export function setWorkspaceState(workspace: WorkspaceState): Promise<void> {
  return invokeCommand<void>('set_workspace_state', { workspace });
}

export function onQueryProgress(cb: (ev: QueryProgressEvent) => void): Promise<UnlistenFn> {
  return listen<QueryProgressEvent>('query-progress', (event) => cb(event.payload));
}
