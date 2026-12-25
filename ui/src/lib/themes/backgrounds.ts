import type { UiSettings } from '../ipc/bindings/UiSettings';

export type BackgroundPresetId = 'none' | 'grid' | 'dots' | 'waves' | 'mesh' | 'custom';

export const BACKGROUND_PRESETS: readonly BackgroundPresetId[] = [
  'none',
  'grid',
  'dots',
  'waves',
  'mesh',
];

const SVG_PATTERNS: Record<Exclude<BackgroundPresetId, 'none' | 'custom'>, string> = {
  grid: `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='32' height='32' viewBox='0 0 32 32'%3E%3Cpath d='M32 0H0v32' fill='none' stroke='%238899aa' stroke-opacity='0.35' stroke-width='1'/%3E%3C/svg%3E")`,
  dots: `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='20' height='20' viewBox='0 0 20 20'%3E%3Ccircle cx='2' cy='2' r='1.2' fill='%238899aa' fill-opacity='0.45'/%3E%3C/svg%3E")`,
  waves: `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='64' height='32' viewBox='0 0 64 32'%3E%3Cpath d='M0 16 Q16 4 32 16 T64 16' fill='none' stroke='%238899aa' stroke-opacity='0.35' stroke-width='1.2'/%3E%3C/svg%3E")`,
  mesh: `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='48' height='48' viewBox='0 0 48 48'%3E%3Cpath d='M0 24L24 0L48 24L24 48Z' fill='none' stroke='%238899aa' stroke-opacity='0.28' stroke-width='1'/%3E%3C/svg%3E")`,
};

export interface BackgroundStyleResult {
  backgroundImage: string;
  opacity: number;
  filter: string;
}

/**
 * Computes inline CSS properties for the optional decorative workspace/home background layer.
 */
export function getBackgroundStyle(
  ui: Pick<
    UiSettings,
    'background_preset' | 'background_custom_path' | 'background_opacity' | 'background_blur'
  >,
): BackgroundStyleResult {
  const opacity = Math.max(0, Math.min(30, ui.background_opacity)) / 100;
  const blur = Math.max(0, Math.min(20, ui.background_blur));

  if (ui.background_preset === 'none' || opacity === 0) {
    return { backgroundImage: 'none', opacity: 0, filter: 'none' };
  }

  if (ui.background_preset === 'custom' && ui.background_custom_path) {
    return {
      backgroundImage: `url("${ui.background_custom_path}")`,
      opacity,
      filter: blur > 0 ? `blur(${blur}px)` : 'none',
    };
  }

  const preset =
    ui.background_preset === 'dots' ||
    ui.background_preset === 'waves' ||
    ui.background_preset === 'mesh'
      ? ui.background_preset
      : 'grid';

  return {
    backgroundImage: SVG_PATTERNS[preset],
    opacity,
    filter: blur > 0 ? `blur(${blur}px)` : 'none',
  };
}
