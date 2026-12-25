import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  clearCommands,
  findKeybindingConflicts,
  installCommandShortcuts,
  normalizeKeybinding,
  registerCommands,
} from './registry.svelte';

afterEach(() => {
  clearCommands();
});

describe('Command & Shortcut Registry', () => {
  it('normalizes keybindings consistently', () => {
    expect(normalizeKeybinding('Ctrl+Shift+P')).toBe('mod+shift+p');
    expect(normalizeKeybinding('Shift+Ctrl+P')).toBe('mod+shift+p');
  });

  it('detects duplicate shortcuts in the same context but allows different contexts', () => {
    registerCommands([
      {
        id: 'cmd.a',
        labelKey: 'a',
        category: 'Test',
        keybinding: 'Ctrl+Enter',
        when: 'editor',
        handler: () => {},
      },
      {
        id: 'cmd.b',
        labelKey: 'b',
        category: 'Test',
        keybinding: 'Ctrl+Enter',
        when: 'grid',
        handler: () => {},
      },
    ]);
    expect(findKeybindingConflicts()).toHaveLength(0);

    registerCommands([
      {
        id: 'cmd.c',
        labelKey: 'c',
        category: 'Test',
        keybinding: 'Ctrl+Enter',
        when: 'editor',
        handler: () => {},
      },
    ]);
    const conflicts = findKeybindingConflicts();
    expect(conflicts).toHaveLength(1);
    expect(conflicts[0]?.commandIds).toEqual(['cmd.a', 'cmd.c']);
  });

  it('dispatches registered shortcuts on keydown', () => {
    const handler = vi.fn();
    registerCommands([
      {
        id: 'app.palette',
        labelKey: 'commands.openCommandPalette',
        category: 'App',
        keybinding: 'Ctrl+Shift+P',
        handler,
      },
    ]);
    const cleanup = installCommandShortcuts();
    const ev = new KeyboardEvent('keydown', {
      key: 'P',
      ctrlKey: true,
      shiftKey: true,
      cancelable: true,
    });
    window.dispatchEvent(ev);
    expect(handler).toHaveBeenCalledTimes(1);
    cleanup();
  });
});
