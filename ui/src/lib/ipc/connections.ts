import { Channel } from '@tauri-apps/api/core';
import { invokeCommand } from './client';
import type { ConnectionConfig } from './bindings/ConnectionConfig';
import type { ConnectionSecretsInput } from './bindings/ConnectionSecretsInput';
import type { FolderRecord } from './bindings/FolderRecord';
import type { SaveConnectionRequest } from './bindings/SaveConnectionRequest';
import type { SessionSummary } from './bindings/SessionSummary';
import type { TaskEvent } from './bindings/TaskEvent';
import type { TestReport } from './bindings/TestReport';

export function listFolders(): Promise<FolderRecord[]> {
  return invokeCommand<FolderRecord[]>('list_folders');
}

export function saveFolder(folder: FolderRecord): Promise<FolderRecord> {
  return invokeCommand<FolderRecord>('save_folder', { folder });
}

export function deleteFolder(folderId: string, deleteConnections: boolean): Promise<void> {
  return invokeCommand<void>('delete_folder', { folderId, deleteConnections });
}

export function moveFolder(id: string, parentId: string | null, sortOrder: number): Promise<void> {
  return invokeCommand<void>('move_folder', { id, parentId, sortOrder });
}

export function listConnections(): Promise<ConnectionConfig[]> {
  return invokeCommand<ConnectionConfig[]>('list_connections');
}

export function saveConnection(req: SaveConnectionRequest): Promise<ConnectionConfig> {
  return invokeCommand<ConnectionConfig>('save_connection', { req });
}

export function deleteConnection(id: string): Promise<void> {
  return invokeCommand<void>('delete_connection', { id });
}

export function duplicateConnection(id: string, copySecrets: boolean): Promise<ConnectionConfig> {
  return invokeCommand<ConnectionConfig>('duplicate_connection', { id, copySecrets });
}

export function moveConnection(
  id: string,
  folderId: string | null,
  sortOrder: number,
): Promise<void> {
  return invokeCommand<void>('move_connection', { id, folderId, sortOrder });
}

export function clearConnectionSecrets(id: string): Promise<void> {
  return invokeCommand<void>('clear_connection_secrets', { id });
}

export function trustSshHostKey(
  host: string,
  port: number,
  keyType: string,
  fingerprint: string,
): Promise<void> {
  return invokeCommand<void>('trust_ssh_host_key', { host, port, keyType, fingerprint });
}

export function testConnection(
  config: ConnectionConfig,
  secrets: ConnectionSecretsInput | null,
  onEvent: (event: TaskEvent) => void,
): Promise<TestReport> {
  const channel = new Channel<TaskEvent>();
  channel.onmessage = onEvent;
  return invokeCommand<TestReport>('test_connection', {
    config,
    secrets,
    onEvent: channel,
  });
}

export function connectSession(
  connectionId: string,
  secrets: ConnectionSecretsInput | null,
  onEvent: (event: TaskEvent) => void,
): Promise<SessionSummary> {
  const channel = new Channel<TaskEvent>();
  channel.onmessage = onEvent;
  return invokeCommand<SessionSummary>('connect_session', {
    connectionId,
    secrets,
    onEvent: channel,
  });
}

export function disconnectSession(sessionId: string): Promise<void> {
  return invokeCommand<void>('disconnect_session', { sessionId });
}

export function listSessions(): Promise<SessionSummary[]> {
  return invokeCommand<SessionSummary[]>('list_sessions');
}
