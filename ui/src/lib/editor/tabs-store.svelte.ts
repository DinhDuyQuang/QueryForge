import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { getActiveSession, getConnections } from '../connections/store.svelte';
import { t } from '../i18n/index.svelte';
import type { EditorTabRecord } from '../ipc/bindings/EditorTabRecord';
import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';
import type { QueryProgressEvent } from '../ipc/bindings/QueryProgressEvent';
import {
  cancelTabQuery,
  closeTabSession,
  commitTab,
  deleteEditorTab,
  executeSql,
  getWorkspaceState,
  listEditorTabs,
  onQueryProgress,
  readSqlFile,
  rollbackTab,
  saveEditorTab,
  saveEditorTabsBatch,
  setTabAutocommit,
  setWorkspaceState,
  statSqlFile,
  updateConnectionRowLimit,
  writeSqlFile,
} from '../ipc/editor';
import { getAppSettings, patchSettings } from '../settings/store.svelte';
import { metaGetCreateDdl } from '../ipc/meta';
import { pushToast } from '../components';
import { appendReportToOutput } from '../results/output-store.svelte';

export interface EditorTabState {
  id: string;
  connectionId: string | null;
  title: string;
  filePath: string | null;
  fileModifiedMs: number;
  sqlText: string;
  cursorOffset: number;
  selectionText: string;
  scrollTop: number;
  currentSchema: string | null;
  isDirty: boolean;
  isRunning: boolean;
  inTransaction: boolean;
  autoCommit: boolean;
  stopOnError: boolean;
  lastReport: ExecutionReport | null;
  progress: QueryProgressEvent | null;
  errorDiagnostic: { line: number | null; message: string } | null;
  objectDdl?: {
    kind: 'view' | 'procedure' | 'function';
    schema: string;
    objectName: string | null;
  } | null;
}

let tabs = $state<EditorTabState[]>([]);
let activeTabId = $state<string>('');
let nextQueryNum = 1;
let saveTimer: ReturnType<typeof setTimeout> | null = null;

// Prompt states handled by EditorWorkspace.svelte
export type PendingPrompt =
  | { kind: 'close-tx'; tabId: string }
  | { kind: 'close-dirty'; tabId: string }
  | { kind: 'external-change'; tabId: string; modifiedMs: number }
  | { kind: 'rename'; tabId: string; currentTitle: string };

let pendingPrompt = $state<PendingPrompt | null>(null);

export function getEditorTabs(): EditorTabState[] {
  return tabs;
}

export function getActiveTabId(): string {
  return activeTabId;
}

export function getActiveTab(): EditorTabState | null {
  return tabs.find((tb) => tb.id === activeTabId) ?? null;
}

export function getPendingPrompt(): PendingPrompt | null {
  return pendingPrompt;
}

export function clearPendingPrompt(): void {
  pendingPrompt = null;
}

function toRecord(tab: EditorTabState, idx: number): EditorTabRecord {
  return {
    id: tab.id,
    connection_id: tab.connectionId,
    title: tab.title,
    file_path: tab.filePath,
    sql_text: tab.sqlText,
    cursor_offset: BigInt(Math.max(0, Math.floor(tab.cursorOffset))),
    cursor_json: null,
    scroll_top: BigInt(Math.max(0, Math.floor(tab.scrollTop))),
    current_schema: tab.currentSchema,
    is_dirty: tab.isDirty,
    sort_order: BigInt(idx),
    updated_at: String(Math.floor(Date.now() / 1000)),
  };
}

function scheduleAutosave(): void {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    void flushTabsToStore();
  }, 1000);
}

export async function flushTabsToStore(): Promise<void> {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  try {
    const records = tabs.map((tab, idx) => toRecord(tab, idx));
    if (records.length > 0) {
      await saveEditorTabsBatch(records);
    }
    const activeSess = getActiveSession();
    await setWorkspaceState({
      open_connection_ids: activeSess ? [activeSess.connection_id] : [],
      active_tab_id: activeTabId || null,
    });
  } catch {
    // Ignore persistence errors during shutdown/test env
  }
}

export function createNewTab(opts?: {
  title?: string;
  sqlText?: string;
  filePath?: string | null;
  fileModifiedMs?: number;
  connectionId?: string | null;
  currentSchema?: string | null;
  objectDdl?: {
    kind: 'view' | 'procedure' | 'function';
    schema: string;
    objectName: string | null;
  } | null;
}): EditorTabState {
  const sess = getActiveSession();
  const id = `tab-${crypto.randomUUID()}`;
  const title = opts?.title ?? `Query ${nextQueryNum++}`;
  const tab: EditorTabState = {
    id,
    connectionId: opts?.connectionId ?? sess?.connection_id ?? null,
    title,
    filePath: opts?.filePath ?? null,
    fileModifiedMs: opts?.fileModifiedMs ?? 0,
    sqlText: opts?.sqlText ?? '',
    cursorOffset: 0,
    selectionText: '',
    scrollTop: 0,
    currentSchema: opts?.currentSchema ?? sess?.default_schema ?? null,
    isDirty: false,
    isRunning: false,
    inTransaction: false,
    autoCommit: true,
    stopOnError: true,
    lastReport: null,
    progress: null,
    errorDiagnostic: null,
    objectDdl: opts?.objectDdl ?? null,
  };
  tabs = [...tabs, tab];
  activeTabId = id;
  scheduleAutosave();
  return tab;
}

function starterObjectDdl(kind: 'view' | 'procedure' | 'function', schemaName: string): string {
  const qSchema = `\`${schemaName.replaceAll('`', '``')}\``;
  if (kind === 'view') {
    return `CREATE OR REPLACE VIEW ${qSchema}.\`new_view\` AS\nSELECT 1 AS id;`;
  }
  if (kind === 'procedure') {
    return `CREATE PROCEDURE ${qSchema}.\`new_proc\`(IN p_id INT)\n-- @param p_id Sample parameter\nBEGIN\n  SELECT p_id AS result;\nEND`;
  }
  return `CREATE FUNCTION ${qSchema}.\`new_func\`(p_val INT)\nRETURNS INT\nDETERMINISTIC\n-- @param p_val Input value\nBEGIN\n  RETURN p_val;\nEND`;
}

export async function openObjectDdlTab(
  sessionId: string,
  kind: 'view' | 'procedure' | 'function',
  schemaName: string,
  objectName: string | null,
): Promise<EditorTabState> {
  const existing = tabs.find(
    (tb) =>
      tb.objectDdl &&
      tb.objectDdl.kind === kind &&
      tb.objectDdl.schema === schemaName &&
      tb.objectDdl.objectName === objectName,
  );
  if (existing) {
    activeTabId = existing.id;
    return existing;
  }

  let ddl = starterObjectDdl(kind, schemaName);
  if (objectName && sessionId) {
    try {
      ddl = await metaGetCreateDdl(sessionId, kind, schemaName, objectName);
    } catch {
      // fallback to starter template
    }
  }

  const labelKind = kind === 'view' ? 'VIEW' : kind === 'procedure' ? 'PROC' : 'FUNC';
  const title = objectName ? `${objectName} (${labelKind})` : `New ${labelKind}`;
  return createNewTab({
    title,
    sqlText: ddl,
    currentSchema: schemaName,
    objectDdl: { kind, schema: schemaName, objectName },
  });
}

export function selectTab(id: string): void {
  if (tabs.some((tb) => tb.id === id)) {
    activeTabId = id;
    scheduleAutosave();
    const tab = tabs.find((tb) => tb.id === id);
    if (tab?.filePath) {
      void checkExternalFileChange(tab);
    }
  }
}

export function cycleTab(direction: 1 | -1 = 1): void {
  if (tabs.length <= 1) return;
  const idx = tabs.findIndex((tb) => tb.id === activeTabId);
  const next = (idx + direction + tabs.length) % tabs.length;
  const target = tabs[next];
  if (target) selectTab(target.id);
}

export function reorderTabs(fromId: string, toId: string): void {
  if (fromId === toId) return;
  const fromIdx = tabs.findIndex((tb) => tb.id === fromId);
  const toIdx = tabs.findIndex((tb) => tb.id === toId);
  if (fromIdx < 0 || toIdx < 0) return;
  const copy = [...tabs];
  const [moved] = copy.splice(fromIdx, 1);
  if (!moved) return;
  copy.splice(toIdx, 0, moved);
  tabs = copy;
  scheduleAutosave();
}

export function updateTabContent(
  tabId: string,
  sqlText: string,
  cursorOffset: number,
  selectionText: string,
): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  tab.sqlText = sqlText;
  tab.cursorOffset = cursorOffset;
  tab.selectionText = selectionText;
  tab.isDirty = true;
  tab.errorDiagnostic = null;
  scheduleAutosave();
}

export function updateTabCursor(tabId: string, cursorOffset: number, selectionText: string): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  tab.cursorOffset = cursorOffset;
  tab.selectionText = selectionText;
  scheduleAutosave();
}

export function updateTabScroll(tabId: string, scrollTop: number): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  tab.scrollTop = scrollTop;
}

export function requestCloseTab(tabId: string): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  if (tab.inTransaction) {
    pendingPrompt = { kind: 'close-tx', tabId };
    return;
  }
  if (tab.isDirty) {
    pendingPrompt = { kind: 'close-dirty', tabId };
    return;
  }
  void forceCloseTab(tabId);
}

export async function forceCloseTab(tabId: string): Promise<void> {
  const sess = getActiveSession();
  const idx = tabs.findIndex((tb) => tb.id === tabId);
  if (idx < 0) return;
  tabs = tabs.filter((tb) => tb.id !== tabId);
  if (activeTabId === tabId) {
    activeTabId = tabs[Math.min(idx, tabs.length - 1)]?.id ?? '';
  }
  if (sess) {
    void closeTabSession(sess.session_id, tabId).catch(() => {});
  }
  void deleteEditorTab(tabId).catch(() => {});
  scheduleAutosave();
}

export function closeOtherTabs(keepId: string): void {
  const toClose = tabs.filter((tb) => tb.id !== keepId).map((tb) => tb.id);
  for (const id of toClose) {
    requestCloseTab(id);
  }
}

export function closeTabsToRight(anchorId: string): void {
  const idx = tabs.findIndex((tb) => tb.id === anchorId);
  if (idx < 0) return;
  const toClose = tabs.slice(idx + 1).map((tb) => tb.id);
  for (const id of toClose) {
    requestCloseTab(id);
  }
}

export function openRenameTabPrompt(tabId: string): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  pendingPrompt = { kind: 'rename', tabId, currentTitle: tab.title };
}

export function renameTab(tabId: string, newTitle: string): void {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return;
  const trimmed = newTitle.trim();
  if (!trimmed) return;
  tab.title = trimmed;
  scheduleAutosave();
}

function fileBaseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || 'query.sql';
}

export async function openSqlFileInTab(): Promise<void> {
  const selected = await openDialog({
    multiple: false,
    filters: [{ name: 'SQL Files', extensions: ['sql'] }],
  });
  if (!selected || typeof selected !== 'string') return;
  const existing = tabs.find((tb) => tb.filePath === selected);
  if (existing) {
    selectTab(existing.id);
    return;
  }
  const res = await readSqlFile(selected);
  if (res.encoding !== 'utf-8') {
    pushToast(
      `${t('editor.encodingNoticeTitle')}: ${t('editor.encodingNoticeDesc', { encoding: res.encoding })}`,
      'warning',
    );
  }
  createNewTab({
    title: fileBaseName(selected),
    sqlText: res.content,
    filePath: selected,
    fileModifiedMs: Number(res.modified_ms),
  });
}

export async function saveTabToFile(tabId: string, forceSaveAs = false): Promise<boolean> {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab) return false;

  let targetPath = forceSaveAs ? null : tab.filePath;
  if (!targetPath) {
    const suggested = tab.title.toLowerCase().endsWith('.sql') ? tab.title : `${tab.title}.sql`;
    const picked = await saveDialog({
      defaultPath: suggested,
      filters: [{ name: 'SQL Files', extensions: ['sql'] }],
    });
    if (!picked) return false;
    targetPath = picked.toLowerCase().endsWith('.sql') ? picked : `${picked}.sql`;
  }

  const modMs = await writeSqlFile(targetPath, tab.sqlText);
  tab.filePath = targetPath;
  tab.title = fileBaseName(targetPath);
  tab.fileModifiedMs = Number(modMs);
  tab.isDirty = false;
  await saveEditorTab(toRecord(tab, tabs.indexOf(tab))).catch(() => {});
  return true;
}

async function checkExternalFileChange(tab: EditorTabState): Promise<void> {
  if (!tab.filePath || tab.fileModifiedMs === 0) return;
  try {
    const st = await statSqlFile(tab.filePath);
    const curMs = Number(st.modified_ms);
    if (!st.exists || (curMs > 0 && curMs !== tab.fileModifiedMs)) {
      pendingPrompt = { kind: 'external-change', tabId: tab.id, modifiedMs: curMs };
    }
  } catch {
    // ignore stat errors
  }
}

export async function reloadTabFromDisk(tabId: string): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  if (!tab?.filePath) return;
  const res = await readSqlFile(tab.filePath);
  tab.sqlText = res.content;
  tab.fileModifiedMs = Number(res.modified_ms);
  tab.isDirty = false;
  scheduleAutosave();
}

export function getEffectiveRowLimit(tab: EditorTabState): number {
  const connId = tab.connectionId ?? getActiveSession()?.connection_id;
  if (connId) {
    const saved = getConnections().find((c) => c.id === connId);
    if (saved) return saved.row_limit;
  }
  return getAppSettings().query.default_row_limit;
}

export async function setConnectionRowLimitForTab(
  tab: EditorTabState,
  limit: number,
): Promise<void> {
  const connId = tab.connectionId ?? getActiveSession()?.connection_id;
  if (!connId) return;
  await updateConnectionRowLimit(connId, limit);
  const conn = getConnections().find((c) => c.id === connId);
  if (conn) conn.row_limit = limit;
}

export async function runTabQuery(
  tabId: string,
  mode: 'all' | 'selection' | 'current',
  explicitSql?: string,
): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  const sess = getActiveSession();
  if (!tab || !sess || tab.isRunning) return;

  const sqlToRun =
    explicitSql ??
    (mode === 'selection' && tab.selectionText.trim() ? tab.selectionText : tab.sqlText);
  if (!sqlToRun.trim()) return;

  tab.isRunning = true;
  tab.progress = null;
  tab.errorDiagnostic = null;

  try {
    const report = await executeSql(sess.session_id, tab.id, sqlToRun, {
      row_limit: getEffectiveRowLimit(tab),
      stop_on_error: tab.stopOnError,
      auto_commit: tab.autoCommit,
    });
    tab.lastReport = report;
    tab.inTransaction = report.in_transaction;
    if (report.active_schema) {
      tab.currentSchema = report.active_schema;
    }
    appendReportToOutput(sess.session_id, report);
    if (getAppSettings().ui.bottom_panel_collapsed) {
      void patchSettings({ ui: { bottom_panel_collapsed: false } });
    }
    const firstFailed = report.statements.find((s) => s.status === 'failed');
    if (firstFailed) {
      tab.errorDiagnostic = {
        line: firstFailed.error_line,
        message: firstFailed.error_message ?? 'SQL Error',
      };
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    pushToast(`${t('editor.execFailedTitle')}: ${msg}`, 'error');
  } finally {
    tab.isRunning = false;
  }
}

export async function stopTabQuery(tabId: string): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  const sess = getActiveSession();
  if (!tab || !sess || !tab.isRunning) return;
  await cancelTabQuery(sess.session_id, tab.id).catch(() => {});
}

export async function toggleTabAutocommit(tabId: string): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  const sess = getActiveSession();
  if (!tab) return;
  const next = !tab.autoCommit;
  if (sess) {
    await setTabAutocommit(sess.session_id, tab.id, next);
  }
  tab.autoCommit = next;
  if (next) tab.inTransaction = false;
}

export async function commitActiveTabTx(tabId: string): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  const sess = getActiveSession();
  if (!tab || !sess) return;
  await commitTab(sess.session_id, tab.id);
  tab.inTransaction = false;
}

export async function rollbackActiveTabTx(tabId: string): Promise<void> {
  const tab = tabs.find((tb) => tb.id === tabId);
  const sess = getActiveSession();
  if (!tab || !sess) return;
  await rollbackTab(sess.session_id, tab.id);
  tab.inTransaction = false;
}

export function applyRoutineReport(report: ExecutionReport): void {
  const sess = getActiveSession();
  if (sess) appendReportToOutput(sess.session_id, report);
  let target = getActiveTab();
  if (!target) {
    target = createNewTab({ title: 'Routine Result' });
  }
  target.lastReport = report;
  if (getAppSettings().ui.bottom_panel_collapsed) {
    void patchSettings({ ui: { bottom_panel_collapsed: false } });
  }
}

export async function initEditorSession(): Promise<() => void> {
  let unlistenProgress: () => void = () => {};
  try {
    unlistenProgress = await onQueryProgress((ev) => {
      const tab = tabs.find((tb) => tb.id === ev.tab_id);
      if (tab) tab.progress = ev;
    });
  } catch {
    // Non-Tauri test environment
  }

  if (getAppSettings().ui.restore_session) {
    try {
      const [savedTabs, ws] = await Promise.all([listEditorTabs(), getWorkspaceState()]);
      if (savedTabs.length > 0) {
        tabs = savedTabs.map((rec) => ({
          id: rec.id,
          connectionId: rec.connection_id,
          title: rec.title,
          filePath: rec.file_path,
          fileModifiedMs: 0,
          sqlText: rec.sql_text,
          cursorOffset: Number(rec.cursor_offset),
          selectionText: '',
          scrollTop: Number(rec.scroll_top),
          currentSchema: rec.current_schema,
          isDirty: rec.is_dirty,
          isRunning: false,
          inTransaction: false,
          autoCommit: true,
          stopOnError: true,
          lastReport: null,
          progress: null,
          errorDiagnostic: null,
        }));
        activeTabId =
          ws.active_tab_id && tabs.some((tb) => tb.id === ws.active_tab_id)
            ? ws.active_tab_id
            : (tabs[0]?.id ?? '');
      }
    } catch {
      // ignore in non-Tauri test env
    }
  }

  const onBeforeUnload = (): void => {
    void flushTabsToStore();
  };
  window.addEventListener('beforeunload', onBeforeUnload);

  return () => {
    unlistenProgress();
    window.removeEventListener('beforeunload', onBeforeUnload);
  };
}
