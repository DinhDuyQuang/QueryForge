import type { EditorSettings } from '../ipc/bindings/EditorSettings';
import type { UiSettings } from '../ipc/bindings/UiSettings';

export interface FontPreset {
  id: string;
  label: string;
  stack: string;
}

export const UI_FONT_PRESETS: readonly FontPreset[] = [
  {
    id: 'inter',
    label: 'Inter (Default)',
    stack: "Inter, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif",
  },
  {
    id: 'system',
    label: 'System UI',
    stack: "system-ui, -apple-system, 'Segoe UI', Roboto, Ubuntu, sans-serif",
  },
];

export const CODE_FONT_PRESETS: readonly FontPreset[] = [
  {
    id: 'jetbrains-mono',
    label: 'JetBrains Mono',
    stack: "'JetBrains Mono', 'Fira Code', 'Cascadia Mono', Consolas, monospace",
  },
  {
    id: 'fira-code',
    label: 'Fira Code',
    stack: "'Fira Code', 'JetBrains Mono', 'Cascadia Mono', Consolas, monospace",
  },
  {
    id: 'cascadia-mono',
    label: 'Cascadia Mono',
    stack: "'Cascadia Mono', 'JetBrains Mono', Consolas, monospace",
  },
  {
    id: 'system-mono',
    label: 'System Monospace',
    stack: 'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace',
  },
];

/**
 * Applies UI and editor typography CSS variables immediately without reload.
 */
export function applyTypography(
  ui: Pick<UiSettings, 'font_family' | 'font_size'>,
  editor: Pick<EditorSettings, 'font_family' | 'font_size' | 'ligatures'>,
  target: HTMLElement | null = typeof document !== 'undefined' ? document.documentElement : null,
): void {
  if (!target) {
    return;
  }

  target.style.setProperty('--ui-font-family', ui.font_family);
  target.style.setProperty('--ui-font-size', `${ui.font_size}px`);
  target.style.setProperty('--editor-font-family', editor.font_family);
  target.style.setProperty('--editor-font-size', `${editor.font_size}px`);
  target.style.setProperty(
    '--editor-ligatures',
    editor.ligatures ? '"liga" 1, "calt" 1' : '"liga" 0, "calt" 0',
  );
}
