import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import {
  IpcError,
  getSettings,
  invokeCommand,
  normalizeAppError,
  ping,
  updateSettings,
} from './client';
import type { AppError } from './bindings/AppError';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(),
}));

describe('IPC client', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('normalizes structured AppError objects', () => {
    const raw: AppError = {
      code: 'Validation.OutOfRange',
      params: { field: 'ui.font_size' },
      detail: 'out of range',
      source_kind: 'Validation',
    };
    expect(normalizeAppError(raw)).toEqual(raw);
  });

  it('normalizes plain string errors into Internal AppError', () => {
    const normalized = normalizeAppError('unexpected failure');
    expect(normalized.code).toBe('Internal');
    expect(normalized.source_kind).toBe('Internal');
    expect(normalized.detail).toBe('unexpected failure');
  });

  it('wraps invoke calls and converts rejections to IpcError', async () => {
    const invokeMock = vi.mocked(invoke);
    invokeMock.mockResolvedValueOnce('QueryForge');
    await expect(ping()).resolves.toBe('QueryForge');

    const backendErr: AppError = {
      code: 'Store.Corrupted',
      params: {},
      detail: 'bad db',
      source_kind: 'Store',
    };
    invokeMock.mockRejectedValueOnce(backendErr);

    await expect(getSettings()).rejects.toBeInstanceOf(IpcError);

    invokeMock.mockResolvedValueOnce({} as never);
    await updateSettings({
      ui: {
        language: 'vi',
        theme: null,
        skin: null,
        font_family: null,
        font_size: null,
        density: null,
        accent: null,
        corner_style: null,
        background_preset: null,
        background_custom_path: null,
        background_opacity: null,
        background_blur: null,
        background_in_editor: null,
        restore_session: null,
        sidebar_width: null,
        sidebar_collapsed: null,
        bottom_panel_height: null,
        bottom_panel_collapsed: null,
      },
      editor: null,
      grid: null,
      query: null,
      output: null,
      security: null,
    });
    expect(invokeMock).toHaveBeenCalledWith('update_settings', {
      patch: expect.objectContaining({
        ui: expect.objectContaining({ language: 'vi' }),
      }),
    });
  });

  it('converts bigint fields to numbers while preserving non-plain instances', async () => {
    class MockChannel {
      onmessage: (() => void) | null = null;
    }
    const channel = new MockChannel();
    const invokeMock = vi.mocked(invoke);
    invokeMock.mockResolvedValueOnce({ ok: true } as never);

    await invokeCommand('test_connection', {
      topLevel: 42n,
      config: { sort_order: 0n, nested: [1n, { count: 7n }] },
      onEvent: channel,
    });

    const passedArgs = invokeMock.mock.calls[0]?.[1] as Record<string, unknown>;
    expect(() => JSON.stringify(passedArgs)).not.toThrow();
    expect(passedArgs.topLevel).toBe(42);
    expect(passedArgs.config).toEqual({ sort_order: 0, nested: [1, { count: 7 }] });
    expect(passedArgs.onEvent).toBe(channel);
  });
});
