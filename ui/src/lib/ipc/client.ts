import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppError } from './bindings/AppError';
import type { Settings } from './bindings/Settings';
import type { SettingsPatch } from './bindings/SettingsPatch';
import type { TaskSummary } from './bindings/TaskSummary';

/**
 * Typed error wrapper thrown by `invokeCommand` containing a normalized `AppError`.
 */
export class IpcError extends Error {
  readonly appError: AppError;

  constructor(appError: AppError) {
    super(appError.detail ? `${appError.code}: ${appError.detail}` : appError.code);
    this.name = 'IpcError';
    this.appError = appError;
  }
}

/**
 * Type guard checking whether an unknown error matches the backend `AppError` shape.
 */
export function isAppError(value: unknown): value is AppError {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.code === 'string' &&
    typeof candidate.source_kind === 'string' &&
    typeof candidate.params === 'object' &&
    candidate.params !== null
  );
}

/**
 * Normalizes any thrown Tauri IPC error into a structured `AppError`.
 */
export function normalizeAppError(err: unknown): AppError {
  if (err instanceof IpcError) {
    return err.appError;
  }
  if (isAppError(err)) {
    return err;
  }
  if (typeof err === 'string') {
    try {
      const parsed: unknown = JSON.parse(err);
      if (isAppError(parsed)) {
        return parsed;
      }
    } catch {
      // Plain error string from Tauri/webview
    }
    return {
      code: 'Internal',
      params: {},
      detail: err,
      source_kind: 'Internal',
    };
  }
  if (err instanceof Error) {
    return {
      code: 'Internal',
      params: {},
      detail: err.message,
      source_kind: 'Internal',
    };
  }
  return {
    code: 'Internal',
    params: {},
    detail: 'Unknown IPC error',
    source_kind: 'Internal',
  };
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

/**
 * Recursively converts JS `bigint` values to JSON-safe `number` inside plain objects and arrays,
 * while preserving non-plain class instances (e.g. Tauri `Channel`, `Uint8Array`).
 */
export function sanitizeIpcValue(value: unknown): unknown {
  if (typeof value === 'bigint') {
    return Number(value);
  }
  if (Array.isArray(value)) {
    return value.map(sanitizeIpcValue);
  }
  if (isPlainObject(value)) {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value)) {
      out[k] = sanitizeIpcValue(v);
    }
    return out;
  }
  return value;
}

/**
 * Invokes a Tauri command and normalizes any rejected error into `IpcError`.
 */
export async function invokeCommand<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const safeArgs = args ? (sanitizeIpcValue(args) as Record<string, unknown>) : undefined;
    return await invoke<T>(cmd, safeArgs);
  } catch (err) {
    throw new IpcError(normalizeAppError(err));
  }
}

export function ping(): Promise<string> {
  return invokeCommand<string>('ping');
}

export function getLogDir(): Promise<string> {
  return invokeCommand<string>('get_log_dir');
}

export function getSettings(): Promise<Settings> {
  return invokeCommand<Settings>('get_settings');
}

export function updateSettings(patch: SettingsPatch): Promise<Settings> {
  return invokeCommand<Settings>('update_settings', { patch });
}

export function listTasks(): Promise<TaskSummary[]> {
  return invokeCommand<TaskSummary[]>('list_tasks');
}

export function cancelTask(taskId: string): Promise<void> {
  return invokeCommand<void>('cancel_task', { taskId });
}

export function onSettingsChanged(handler: (settings: Settings) => void): Promise<UnlistenFn> {
  return listen<Settings>('settings-changed', (event) => handler(event.payload));
}
