import { SvelteSet } from 'svelte/reactivity';
import { pushToast } from '../components';
import { translateError } from '../i18n/index.svelte';
import { cancelTask, normalizeAppError } from '../ipc/client';
import type { AppError } from '../ipc/bindings/AppError';
import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';
import type { ConnectionSecretsInput } from '../ipc/bindings/ConnectionSecretsInput';
import type { FolderRecord } from '../ipc/bindings/FolderRecord';
import type { SessionSummary } from '../ipc/bindings/SessionSummary';
import {
  connectSession,
  deleteConnection,
  deleteFolder,
  disconnectSession,
  duplicateConnection,
  listConnections,
  listFolders,
  listSessions,
  moveConnection,
  moveFolder,
  saveConnection,
  saveFolder,
  trustSshHostKey,
} from '../ipc/connections';

export interface ConnectProgressState {
  connectionId: string;
  taskId: string | null;
  percent: number;
  step: string;
}

export interface HostKeyPromptState {
  host: string;
  port: number;
  keyType: string;
  fingerprint: string;
  onTrust: () => Promise<void>;
}

let foldersState = $state<FolderRecord[]>([]);
let connectionsState = $state<ConnectionConfig[]>([]);
let sessionsState = $state<SessionSummary[]>([]);
let activeSessionId = $state<string | null>(null);
let connectProgress = $state<ConnectProgressState | null>(null);
let hostKeyPrompt = $state<HostKeyPromptState | null>(null);
const collapsedFolderIds = new SvelteSet<string>();

const COLLAPSED_STORAGE_KEY = 'qf_collapsed_folders_v1';

function isTauriRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__)
  );
}

export function loadCollapsedFolders(): void {
  if (typeof localStorage === 'undefined') return;
  try {
    const raw = localStorage.getItem(COLLAPSED_STORAGE_KEY);
    if (!raw) return;
    const ids = JSON.parse(raw) as unknown;
    if (Array.isArray(ids)) {
      collapsedFolderIds.clear();
      for (const id of ids) {
        if (typeof id === 'string') collapsedFolderIds.add(id);
      }
    }
  } catch {
    // ignore storage errors
  }
}

export function toggleFolderCollapsed(folderId: string): void {
  if (collapsedFolderIds.has(folderId)) {
    collapsedFolderIds.delete(folderId);
  } else {
    collapsedFolderIds.add(folderId);
  }
  if (typeof localStorage !== 'undefined') {
    localStorage.setItem(COLLAPSED_STORAGE_KEY, JSON.stringify(Array.from(collapsedFolderIds)));
  }
}

export function isFolderCollapsed(folderId: string): boolean {
  return collapsedFolderIds.has(folderId);
}

export function getFolders(): readonly FolderRecord[] {
  return foldersState;
}

export function getConnections(): readonly ConnectionConfig[] {
  return connectionsState;
}

export function getSessions(): readonly SessionSummary[] {
  return sessionsState;
}

export function getActiveSession(): SessionSummary | null {
  return sessionsState.find((s) => s.session_id === activeSessionId) ?? sessionsState[0] ?? null;
}

export function setActiveSession(sessionId: string): void {
  activeSessionId = sessionId;
}

export function getConnectProgress(): ConnectProgressState | null {
  return connectProgress;
}

export function getHostKeyPrompt(): HostKeyPromptState | null {
  return hostKeyPrompt;
}

export function dismissHostKeyPrompt(): void {
  hostKeyPrompt = null;
}

export async function refreshConnections(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const [folders, conns, sessions] = await Promise.all([
      listFolders(),
      listConnections(),
      listSessions(),
    ]);
    foldersState = folders;
    connectionsState = conns;
    sessionsState = sessions;
  } catch (err) {
    pushToast(translateError(normalizeAppError(err)), 'error');
  }
}

export async function createOrUpdateFolder(folder: FolderRecord): Promise<FolderRecord | null> {
  if (!isTauriRuntime()) {
    const next = { ...folder, id: folder.id || `folder-${Date.now()}` };
    foldersState = [...foldersState.filter((f) => f.id !== next.id), next];
    return next;
  }
  const saved = await saveFolder(folder);
  await refreshConnections();
  return saved;
}

export async function removeFolder(folderId: string, deleteConnections: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    foldersState = foldersState.filter((f) => f.id !== folderId);
    if (deleteConnections) {
      connectionsState = connectionsState.filter((c) => c.folder_id !== folderId);
    } else {
      connectionsState = connectionsState.map((c) =>
        c.folder_id === folderId ? { ...c, folder_id: null } : c,
      );
    }
    return;
  }
  await deleteFolder(folderId, deleteConnections);
  await refreshConnections();
}

export async function moveConnectionToFolder(
  id: string,
  folderId: string | null,
  sortOrder = 0,
): Promise<void> {
  if (!isTauriRuntime()) {
    connectionsState = connectionsState.map((c) =>
      c.id === id ? { ...c, folder_id: folderId, sort_order: BigInt(sortOrder) } : c,
    );
    return;
  }
  await moveConnection(id, folderId, sortOrder);
  await refreshConnections();
}

export async function moveFolderToParent(
  id: string,
  parentId: string | null,
  sortOrder = 0,
): Promise<void> {
  if (!isTauriRuntime()) {
    foldersState = foldersState.map((f) =>
      f.id === id ? { ...f, parent_id: parentId, sort_order: BigInt(sortOrder) } : f,
    );
    return;
  }
  await moveFolder(id, parentId, sortOrder);
  await refreshConnections();
}

export async function saveConnectionProfile(
  config: ConnectionConfig,
  secrets: ConnectionSecretsInput | null,
): Promise<ConnectionConfig> {
  if (!isTauriRuntime()) {
    const saved = { ...config, id: config.id || `conn-${Date.now()}` };
    connectionsState = [...connectionsState.filter((c) => c.id !== saved.id), saved];
    return saved;
  }
  const saved = await saveConnection({ config, secrets });
  await refreshConnections();
  return saved;
}

export async function removeConnection(id: string): Promise<void> {
  if (!isTauriRuntime()) {
    connectionsState = connectionsState.filter((c) => c.id !== id);
    return;
  }
  await deleteConnection(id);
  await refreshConnections();
}

export async function cloneConnection(id: string, copySecrets: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    const src = connectionsState.find((c) => c.id === id);
    if (src) {
      connectionsState = [
        ...connectionsState,
        { ...src, id: `conn-${Date.now()}`, name: `${src.name} (copy)` },
      ];
    }
    return;
  }
  await duplicateConnection(id, copySecrets);
  await refreshConnections();
}

export async function openConnectionSession(
  conn: ConnectionConfig,
  secrets: ConnectionSecretsInput | null = null,
): Promise<SessionSummary | null> {
  if (!isTauriRuntime()) {
    pushToast('Session connect requires Tauri desktop runtime', 'info');
    return null;
  }

  connectProgress = {
    connectionId: conn.id,
    taskId: null,
    percent: 5,
    step: 'preparing',
  };

  try {
    const summary = await connectSession(conn.id, secrets, (ev) => {
      if (ev.type === 'started') {
        connectProgress = {
          connectionId: conn.id,
          taskId: ev.id,
          percent: 5,
          step: 'starting',
        };
      } else if (ev.type === 'progress') {
        connectProgress = {
          connectionId: conn.id,
          taskId: ev.id,
          percent: ev.progress.percent ?? connectProgress?.percent ?? 10,
          step: ev.progress.phase || (connectProgress?.step ?? ''),
        };
      }
    });
    sessionsState = [...sessionsState.filter((s) => s.session_id !== summary.session_id), summary];
    activeSessionId = summary.session_id;
    pushToast(`${conn.name} connected`, 'success');
    return summary;
  } catch (err) {
    const appErr: AppError = normalizeAppError(err);
    if (appErr.code === 'Ssh.HostKeyUnknown' && conn.ssh) {
      hostKeyPrompt = {
        host: conn.ssh.host,
        port: conn.ssh.port,
        keyType: appErr.params.key_type ?? 'ssh-ed25519',
        fingerprint: appErr.params.fingerprint ?? '',
        onTrust: async () => {
          await trustSshHostKey(
            conn.ssh!.host,
            conn.ssh!.port,
            appErr.params.key_type ?? 'ssh-ed25519',
            appErr.params.fingerprint ?? '',
          );
          hostKeyPrompt = null;
          await openConnectionSession(conn, secrets);
        },
      };
    } else {
      pushToast(translateError(appErr), 'error');
    }
    return null;
  } finally {
    connectProgress = null;
  }
}

export async function cancelActiveConnect(): Promise<void> {
  if (connectProgress?.taskId) {
    await cancelTask(connectProgress.taskId);
  }
  connectProgress = null;
}

export async function closeSession(sessionId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await disconnectSession(sessionId);
  sessionsState = sessionsState.filter((s) => s.session_id !== sessionId);
  if (activeSessionId === sessionId) {
    activeSessionId = sessionsState[0]?.session_id ?? null;
  }
}
