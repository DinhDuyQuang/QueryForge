import { BUILTIN_THEME_MAP, BUILTIN_THEMES } from './builtins';
import type { ThemeDefinition, ThemeTokens } from './types';

const TOKEN_CSS_VAR_MAP: Record<keyof ThemeTokens, string> = {
  bgApp: '--bg-app',
  bgPanel: '--bg-panel',
  bgElevated: '--bg-elevated',
  bgHover: '--bg-hover',
  bgActive: '--bg-active',
  fgDefault: '--fg-default',
  fgMuted: '--fg-muted',
  fgOnAccent: '--fg-on-accent',
  border: '--border',
  borderStrong: '--border-strong',
  accent: '--accent',
  accentHover: '--accent-hover',
  danger: '--danger',
  warning: '--warning',
  success: '--success',
  info: '--info',
  selection: '--selection',
  gridRowAlt: '--grid-row-alt',
  syntaxKeyword: '--syntax-keyword',
  syntaxIdentifier: '--syntax-identifier',
  syntaxString: '--syntax-string',
  syntaxNumber: '--syntax-number',
  syntaxComment: '--syntax-comment',
  syntaxOperator: '--syntax-operator',
  syntaxFunction: '--syntax-function',
  syntaxVariable: '--syntax-variable',
};

const REQUIRED_TOKEN_KEYS = Object.keys(TOKEN_CSS_VAR_MAP) as Array<keyof ThemeTokens>;

/**
 * Resolves `system` or a theme ID to a concrete `ThemeDefinition`.
 */
export function resolveTheme(
  themeId: string,
  customThemes: readonly ThemeDefinition[] = [],
): ThemeDefinition {
  if (themeId === 'system') {
    const prefersDark =
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches;
    const fallbackId = prefersDark ? 'queryforge-dark' : 'queryforge-light';
    return BUILTIN_THEME_MAP.get(fallbackId) ?? BUILTIN_THEMES[0]!;
  }

  const builtin = BUILTIN_THEME_MAP.get(themeId);
  if (builtin) {
    return builtin;
  }

  const custom = customThemes.find((t) => t.id === themeId);
  if (custom) {
    return custom;
  }

  return BUILTIN_THEMES[0]!;
}

/**
 * Applies a theme to `document.documentElement` (`data-theme` + CSS custom properties).
 */
export function applyTheme(
  themeId: string,
  customThemes: readonly ThemeDefinition[] = [],
  target: HTMLElement | null = typeof document !== 'undefined' ? document.documentElement : null,
): ThemeDefinition {
  const theme = resolveTheme(themeId, customThemes);
  if (!target) {
    return theme;
  }

  target.setAttribute('data-theme', theme.id);
  target.setAttribute('data-appearance', theme.appearance);
  target.style.colorScheme = theme.appearance;

  for (const key of REQUIRED_TOKEN_KEYS) {
    target.style.setProperty(TOKEN_CSS_VAR_MAP[key], theme.tokens[key]);
  }

  return theme;
}

/**
 * Validates an imported JSON theme object. Throws a descriptive error if invalid.
 */
export function validateThemeJson(raw: unknown): ThemeDefinition {
  if (typeof raw !== 'object' || raw === null) {
    throw new Error('Theme JSON must be an object');
  }
  const obj = raw as Record<string, unknown>;
  if (typeof obj.id !== 'string' || obj.id.trim().length === 0) {
    throw new Error('Theme requires a non-empty string "id"');
  }
  if (typeof obj.name !== 'string' || obj.name.trim().length === 0) {
    throw new Error('Theme requires a non-empty string "name"');
  }
  if (obj.appearance !== 'dark' && obj.appearance !== 'light') {
    throw new Error('Theme "appearance" must be "dark" or "light"');
  }
  if (typeof obj.tokens !== 'object' || obj.tokens === null) {
    throw new Error('Theme requires a "tokens" object');
  }

  const rawTokens = obj.tokens as Record<string, unknown>;
  const validatedTokens = {} as Record<keyof ThemeTokens, string>;

  for (const key of REQUIRED_TOKEN_KEYS) {
    const val = rawTokens[key];
    if (typeof val !== 'string' || val.trim().length === 0) {
      throw new Error(`Missing or invalid theme token "${key}"`);
    }
    validatedTokens[key] = val.trim();
  }

  return {
    id: obj.id.trim().startsWith('custom:') ? obj.id.trim() : `custom:${obj.id.trim()}`,
    name: obj.name.trim(),
    appearance: obj.appearance,
    tokens: validatedTokens as ThemeTokens,
  };
}

/**
 * Serializes a theme to formatted JSON for export.
 */
export function exportThemeJson(theme: ThemeDefinition): string {
  return JSON.stringify(theme, null, 2);
}
