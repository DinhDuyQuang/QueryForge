import { afterEach, describe, expect, it } from 'vitest';
import { installWebviewHardening } from './hardening';

describe('installWebviewHardening', () => {
  let cleanup: (() => void) | null = null;

  afterEach(() => {
    cleanup?.();
    cleanup = null;
  });

  it('prevents F5, Ctrl+R, Ctrl+Shift+R, and Ctrl+P', () => {
    cleanup = installWebviewHardening({ isProd: false });

    const cases: KeyboardEventInit[] = [
      { key: 'F5' },
      { key: 'r', ctrlKey: true },
      { key: 'R', ctrlKey: true, shiftKey: true },
      { key: 'p', ctrlKey: true },
    ];

    for (const init of cases) {
      const ev = new KeyboardEvent('keydown', { ...init, cancelable: true });
      window.dispatchEvent(ev);
      expect(ev.defaultPrevented).toBe(true);
    }

    const ctrlF5 = new KeyboardEvent('keydown', { key: 'F5', ctrlKey: true, cancelable: true });
    window.dispatchEvent(ctrlF5);
    expect(ctrlF5.defaultPrevented).toBe(false);
  });

  it('blocks F12 and Ctrl+Shift+I only in production mode', () => {
    cleanup = installWebviewHardening({ isProd: false });
    const devF12 = new KeyboardEvent('keydown', { key: 'F12', cancelable: true });
    window.dispatchEvent(devF12);
    expect(devF12.defaultPrevented).toBe(false);
    cleanup();

    cleanup = installWebviewHardening({ isProd: true });
    const prodF12 = new KeyboardEvent('keydown', { key: 'F12', cancelable: true });
    const prodInspector = new KeyboardEvent('keydown', {
      key: 'I',
      ctrlKey: true,
      shiftKey: true,
      cancelable: true,
    });
    window.dispatchEvent(prodF12);
    window.dispatchEvent(prodInspector);
    expect(prodF12.defaultPrevented).toBe(true);
    expect(prodInspector.defaultPrevented).toBe(true);
  });

  it('blocks native context menu and drag-drop navigation', () => {
    cleanup = installWebviewHardening({ isProd: true });

    const ctxEv = new MouseEvent('contextmenu', { cancelable: true });
    window.dispatchEvent(ctxEv);
    expect(ctxEv.defaultPrevented).toBe(true);

    const dragEv = new Event('dragover', { cancelable: true });
    const dropEv = new Event('drop', { cancelable: true });
    window.dispatchEvent(dragEv);
    window.dispatchEvent(dropEv);
    expect(dragEv.defaultPrevented).toBe(true);
    expect(dropEv.defaultPrevented).toBe(true);
  });
});
