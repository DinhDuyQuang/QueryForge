import type { UiSettings } from '../ipc/bindings/UiSettings';
import { pickContrastForeground, shiftHexBrightness } from './contrast';

export type DensityId = 'compact' | 'default' | 'comfortable';
export type CornerStyleId = 'sharp' | 'rounded';
export type SkinPresetId = 'compact-pro' | 'balanced' | 'comfort' | 'focus';

export interface AccentOption {
  id: string;
  label: string;
  hex: string;
}

export const ACCENT_PALETTE: readonly AccentOption[] = [
  { id: 'blue', label: 'Cobalt Blue', hex: '#2563eb' },
  { id: 'indigo', label: 'Indigo', hex: '#4f46e5' },
  { id: 'emerald', label: 'Emerald', hex: '#059669' },
  { id: 'teal', label: 'Teal', hex: '#0d9488' },
  { id: 'amber', label: 'Amber', hex: '#d97706' },
  { id: 'rose', label: 'Rose', hex: '#e11d48' },
  { id: 'violet', label: 'Violet', hex: '#7c3aed' },
  { id: 'slate', label: 'Slate', hex: '#475569' },
];

export interface SkinPreset {
  id: SkinPresetId;
  density: DensityId;
  corner_style: CornerStyleId;
  accent: string;
}

export const SKIN_PRESETS: readonly SkinPreset[] = [
  { id: 'compact-pro', density: 'compact', corner_style: 'rounded', accent: '#2563eb' },
  { id: 'balanced', density: 'default', corner_style: 'rounded', accent: '#2563eb' },
  { id: 'comfort', density: 'comfortable', corner_style: 'rounded', accent: '#0d9488' },
  { id: 'focus', density: 'compact', corner_style: 'sharp', accent: '#4f46e5' },
];

const DENSITY_TOKENS: Record<
  DensityId,
  { btnH: number; inputH: number; treeRowH: number; gridRowH: number; tabH: number }
> = {
  compact: { btnH: 26, inputH: 26, treeRowH: 22, gridRowH: 22, tabH: 28 },
  default: { btnH: 30, inputH: 30, treeRowH: 26, gridRowH: 26, tabH: 32 },
  comfortable: { btnH: 34, inputH: 34, treeRowH: 30, gridRowH: 30, tabH: 36 },
};

/**
 * Applies skin tokens (density, corner style, accent + computed foreground) onto the root element.
 */
export function applySkin(
  ui: Pick<UiSettings, 'skin' | 'density' | 'accent' | 'corner_style'>,
  target: HTMLElement | null = typeof document !== 'undefined' ? document.documentElement : null,
): void {
  if (!target) {
    return;
  }

  const densityKey: DensityId =
    ui.density === 'default' || ui.density === 'comfortable' ? ui.density : 'compact';
  const metrics = DENSITY_TOKENS[densityKey];

  target.setAttribute('data-density', densityKey);
  target.setAttribute('data-corners', ui.corner_style === 'sharp' ? 'sharp' : 'rounded');
  target.setAttribute('data-skin', ui.skin);

  target.style.setProperty('--btn-h', `${metrics.btnH}px`);
  target.style.setProperty('--input-h', `${metrics.inputH}px`);
  target.style.setProperty('--tree-row-h', `${metrics.treeRowH}px`);
  target.style.setProperty('--grid-row-h', `${metrics.gridRowH}px`);
  target.style.setProperty('--tab-h', `${metrics.tabH}px`);

  const radiusControl = ui.corner_style === 'sharp' ? '0px' : '4px';
  const radiusPanel = ui.corner_style === 'sharp' ? '0px' : '6px';
  target.style.setProperty('--radius-control', radiusControl);
  target.style.setProperty('--radius-panel', radiusPanel);

  if (/^#[0-9a-fA-F]{6}$/.test(ui.accent)) {
    target.style.setProperty('--accent', ui.accent);
    target.style.setProperty('--accent-hover', shiftHexBrightness(ui.accent, -18));
    target.style.setProperty('--fg-on-accent', pickContrastForeground(ui.accent));
  }
}
