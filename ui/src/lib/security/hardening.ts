export interface WebviewHardeningOptions {
  /** Whether running in production build (blocks F12 and Ctrl+Shift+I). */
  isProd?: boolean;
}

/**
 * Installs WebView security & desktop UX hardening:
 * - Blocks browser reload/print shortcuts (F5, Ctrl/Cmd+R, Ctrl/Cmd+Shift+R, Ctrl/Cmd+P)
 * - Blocks DevTools shortcuts in production (F12, Ctrl/Cmd+Shift+I)
 * - Disables native browser context menu outside `[data-native-contextmenu]`
 * - Prevents drag-and-drop file navigation on the window
 */
export function installWebviewHardening(options: WebviewHardeningOptions = {}): () => void {
  const isProd = options.isProd ?? import.meta.env.PROD;

  const onKeyDown = (event: KeyboardEvent): void => {
    const key = event.key.toLowerCase();
    const mod = event.ctrlKey || event.metaKey;

    const isReload = (event.key === 'F5' && !mod) || (mod && key === 'r');
    const isPrint = mod && key === 'p';
    const isDevTools = isProd && (event.key === 'F12' || (mod && event.shiftKey && key === 'i'));

    if (isReload || isPrint || isDevTools) {
      event.preventDefault();
      event.stopPropagation();
    }
  };

  const onContextMenu = (event: MouseEvent): void => {
    const target = event.target as HTMLElement | null;
    if (target?.closest?.('[data-native-contextmenu]')) {
      return;
    }
    event.preventDefault();
  };

  const onDragOver = (event: DragEvent): void => {
    event.preventDefault();
  };

  const onDrop = (event: DragEvent): void => {
    event.preventDefault();
  };

  window.addEventListener('keydown', onKeyDown, { capture: true });
  window.addEventListener('contextmenu', onContextMenu);
  window.addEventListener('dragover', onDragOver);
  window.addEventListener('drop', onDrop);

  return () => {
    window.removeEventListener('keydown', onKeyDown, { capture: true });
    window.removeEventListener('contextmenu', onContextMenu);
    window.removeEventListener('dragover', onDragOver);
    window.removeEventListener('drop', onDrop);
  };
}
