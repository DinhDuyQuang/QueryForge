import type { Settings } from '../ipc/bindings/Settings';
import type { SettingsPatch } from '../ipc/bindings/SettingsPatch';
import { getSettings, onSettingsChanged, updateSettings } from '../ipc/client';
import { setLocale } from '../i18n/index.svelte';
import { applyTheme } from '../themes/manager';
import { applySkin } from '../themes/skins';
import { applyTypography } from '../themes/fonts';
import type { ThemeDefinition } from '../themes/types';
import { pushToast } from '../components/toast-store.svelte';

export interface PartialSettingsPatch {
  ui?: Partial<Settings['ui']>;
  editor?: Partial<Settings['editor']>;
  grid?: Partial<Settings['grid']>;
  query?: Partial<Settings['query']>;
  output?: Partial<Settings['output']>;
  security?: Partial<Settings['security']>;
}

export const DEFAULT_SETTINGS: Settings = {
  schema_version: 1,
  ui: {
    language: 'en',
    theme: 'queryforge-dark',
    skin: 'compact-pro',
    font_family: 'Inter, system-ui, -apple-system, Segoe UI, sans-serif',
    font_size: 13,
    density: 'compact',
    accent: '#3b82f6',
    corner_style: 'rounded',
    background_preset: 'grid',
    background_custom_path: null,
    background_opacity: 12,
    background_blur: 0,
    background_in_editor: false,
    restore_session: true,
    sidebar_width: 260,
    sidebar_collapsed: false,
    bottom_panel_height: 220,
    bottom_panel_collapsed: false,
  },
  editor: {
    font_family: 'JetBrains Mono, Fira Code, Cascadia Mono, Consolas, monospace',
    font_size: 13,
    tab_size: 2,
    word_wrap: false,
    line_numbers: true,
    ligatures: true,
    autocomplete: true,
    uppercase_keywords: false,
  },
  grid: {
    show_row_numbers: true,
    auto_count_total: true,
    count_timeout_s: 10,
    null_display: 'NULL',
    date_format: 'iso',
  },
  query: {
    default_row_limit: 1000,
    stop_on_error: true,
  },
  output: {
    pinned: false,
  },
  security: {
    secret_backend: 'auto',
  },
};

let settingsState = $state<Settings>(structuredClone(DEFAULT_SETTINGS));
let customThemesState = $state<ThemeDefinition[]>([]);

export function getAppSettings(): Settings {
  return settingsState;
}

export function getCustomThemes(): readonly ThemeDefinition[] {
  return customThemesState;
}

export function addCustomTheme(theme: ThemeDefinition): void {
  customThemesState = [...customThemesState.filter((t) => t.id !== theme.id), theme];
}

export function applyAllAppearance(next: Settings): void {
  setLocale(next.ui.language);
  applyTheme(next.ui.theme, customThemesState);
  applySkin(next.ui);
  applyTypography(next.ui, next.editor);
}

function mergeLocal(current: Settings, patch: PartialSettingsPatch): Settings {
  return {
    ...current,
    ui: { ...current.ui, ...(patch.ui ?? {}) },
    editor: { ...current.editor, ...(patch.editor ?? {}) },
    grid: { ...current.grid, ...(patch.grid ?? {}) },
    query: { ...current.query, ...(patch.query ?? {}) },
    output: { ...current.output, ...(patch.output ?? {}) },
    security: { ...current.security, ...(patch.security ?? {}) },
  };
}

function toWirePatch(patch: PartialSettingsPatch): SettingsPatch {
  return {
    ui: patch.ui
      ? {
          language: patch.ui.language ?? null,
          theme: patch.ui.theme ?? null,
          skin: patch.ui.skin ?? null,
          font_family: patch.ui.font_family ?? null,
          font_size: patch.ui.font_size ?? null,
          density: patch.ui.density ?? null,
          accent: patch.ui.accent ?? null,
          corner_style: patch.ui.corner_style ?? null,
          background_preset: patch.ui.background_preset ?? null,
          background_custom_path:
            patch.ui.background_custom_path !== undefined ? patch.ui.background_custom_path : null,
          background_opacity: patch.ui.background_opacity ?? null,
          background_blur: patch.ui.background_blur ?? null,
          background_in_editor: patch.ui.background_in_editor ?? null,
          restore_session: patch.ui.restore_session ?? null,
          sidebar_width: patch.ui.sidebar_width ?? null,
          sidebar_collapsed: patch.ui.sidebar_collapsed ?? null,
          bottom_panel_height: patch.ui.bottom_panel_height ?? null,
          bottom_panel_collapsed: patch.ui.bottom_panel_collapsed ?? null,
        }
      : null,
    editor: patch.editor
      ? {
          font_family: patch.editor.font_family ?? null,
          font_size: patch.editor.font_size ?? null,
          tab_size: patch.editor.tab_size ?? null,
          word_wrap: patch.editor.word_wrap ?? null,
          line_numbers: patch.editor.line_numbers ?? null,
          ligatures: patch.editor.ligatures ?? null,
          autocomplete: patch.editor.autocomplete ?? null,
          uppercase_keywords: patch.editor.uppercase_keywords ?? null,
        }
      : null,
    grid: patch.grid
      ? {
          show_row_numbers: patch.grid.show_row_numbers ?? null,
          auto_count_total: patch.grid.auto_count_total ?? null,
          count_timeout_s: patch.grid.count_timeout_s ?? null,
          null_display: patch.grid.null_display ?? null,
          date_format: patch.grid.date_format ?? null,
        }
      : null,
    query: patch.query
      ? {
          default_row_limit: patch.query.default_row_limit ?? null,
          stop_on_error: patch.query.stop_on_error ?? null,
        }
      : null,
    output: patch.output
      ? {
          pinned: patch.output.pinned ?? null,
        }
      : null,
    security: patch.security
      ? {
          secret_backend: patch.security.secret_backend ?? null,
        }
      : null,
  };
}

/**
 * Initializes settings from Tauri backend (with safe fallback in browser/test mode)
 * and subscribes to `settings-changed` events.
 */
export async function initSettings(): Promise<() => void> {
  applyAllAppearance(settingsState);

  const isTauri =
    typeof window !== 'undefined' &&
    Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__);

  if (!isTauri) {
    return () => {};
  }

  try {
    const loaded = await getSettings();
    settingsState = loaded;
    applyAllAppearance(loaded);
  } catch {
    // Keep default settings if backend is unreachable
  }

  try {
    const unlisten = await onSettingsChanged((updated) => {
      settingsState = updated;
      applyAllAppearance(updated);
    });
    return unlisten;
  } catch {
    return () => {};
  }
}

/**
 * Applies a settings patch immediately and persists it to the backend.
 */
export async function patchSettings(patch: PartialSettingsPatch): Promise<void> {
  const previous = settingsState;
  const optimistic = mergeLocal(previous, patch);
  settingsState = optimistic;
  applyAllAppearance(optimistic);

  const isTauri =
    typeof window !== 'undefined' &&
    Boolean((window as unknown as Record<string, unknown>).__TAURI_INTERNALS__);

  if (!isTauri) {
    return;
  }

  try {
    const saved = await updateSettings(toWirePatch(patch));
    settingsState = saved;
    applyAllAppearance(saved);
  } catch (err) {
    settingsState = previous;
    applyAllAppearance(previous);
    pushToast(err instanceof Error ? err.message : 'Failed to save settings', 'error');
  }
}

export type SettingsGroupKey = 'ui' | 'editor' | 'grid' | 'query' | 'security';

export async function resetSettingsSection(group: SettingsGroupKey): Promise<void> {
  const d = DEFAULT_SETTINGS;
  if (group === 'ui') {
    await patchSettings({ ui: { ...d.ui } });
  } else if (group === 'editor') {
    await patchSettings({ editor: { ...d.editor } });
  } else if (group === 'grid') {
    await patchSettings({ grid: { ...d.grid } });
  } else if (group === 'query') {
    await patchSettings({ query: { ...d.query } });
  } else if (group === 'security') {
    await patchSettings({ security: { ...d.security } });
  }
}
