/**
 * Parses a #RRGGBB or #RGB hex string into RGB components (0..255).
 */
export function parseHex(hex: string): [number, number, number] {
  const clean = hex.trim().replace(/^#/, '');
  if (clean.length === 3) {
    const r = parseInt((clean[0] ?? '0') + (clean[0] ?? '0'), 16);
    const g = parseInt((clean[1] ?? '0') + (clean[1] ?? '0'), 16);
    const b = parseInt((clean[2] ?? '0') + (clean[2] ?? '0'), 16);
    return [r, g, b];
  }
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return [r, g, b];
}

function linearizeChannel(channel: number): number {
  const srgb = channel / 255;
  return srgb <= 0.03928 ? srgb / 12.92 : Math.pow((srgb + 0.055) / 1.055, 2.4);
}

/**
 * Computes WCAG 2.1 relative luminance for a hex color.
 */
export function relativeLuminance(hex: string): number {
  const [r, g, b] = parseHex(hex);
  return 0.2126 * linearizeChannel(r) + 0.7152 * linearizeChannel(g) + 0.0722 * linearizeChannel(b);
}

/**
 * Computes WCAG 2.1 contrast ratio between two hex colors (1..21).
 */
export function contrastRatio(hexA: string, hexB: string): number {
  const lumA = relativeLuminance(hexA);
  const lumB = relativeLuminance(hexB);
  const lighter = Math.max(lumA, lumB);
  const darker = Math.min(lumA, lumB);
  return (lighter + 0.05) / (darker + 0.05);
}

/**
 * Picks either white (#ffffff) or dark slate (#0b0f17) for highest contrast on `bgHex`.
 */
export function pickContrastForeground(bgHex: string): string {
  const whiteRatio = contrastRatio('#ffffff', bgHex);
  const darkRatio = contrastRatio('#0b0f17', bgHex);
  return whiteRatio >= darkRatio ? '#ffffff' : '#0b0f17';
}

/**
 * Adjusts hex brightness by `delta` (-255..255) for hover states.
 */
export function shiftHexBrightness(hex: string, delta: number): string {
  const [r, g, b] = parseHex(hex);
  const clamp = (n: number) => Math.max(0, Math.min(255, Math.round(n)));
  const toHex = (n: number) => clamp(n).toString(16).padStart(2, '0');
  return `#${toHex(r + delta)}${toHex(g + delta)}${toHex(b + delta)}`;
}
