import { describe, expect, it } from 'vitest';
import { BUILTIN_THEMES } from './builtins';
import { contrastRatio, pickContrastForeground } from './contrast';
import { exportThemeJson, resolveTheme, validateThemeJson } from './manager';
import { getBackgroundStyle } from './backgrounds';

describe('Theme WCAG AA contrast & management', () => {
  it('ensures all 6 built-in themes meet WCAG AA contrast ratios', () => {
    expect(BUILTIN_THEMES).toHaveLength(6);

    for (const theme of BUILTIN_THEMES) {
      const { tokens } = theme;
      const surfaces = [tokens.bgApp, tokens.bgPanel, tokens.bgElevated];

      for (const surface of surfaces) {
        const defaultRatio = contrastRatio(tokens.fgDefault, surface);
        expect(
          defaultRatio,
          `${theme.id} fgDefault on ${surface} = ${defaultRatio.toFixed(2)}`,
        ).toBeGreaterThanOrEqual(4.5);

        const mutedRatio = contrastRatio(tokens.fgMuted, surface);
        expect(
          mutedRatio,
          `${theme.id} fgMuted on ${surface} = ${mutedRatio.toFixed(2)}`,
        ).toBeGreaterThanOrEqual(3.0);
      }

      const accentRatio = contrastRatio(tokens.fgOnAccent, tokens.accent);
      expect(
        accentRatio,
        `${theme.id} fgOnAccent on accent = ${accentRatio.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('picks high-contrast foreground for light and dark accents', () => {
    expect(pickContrastForeground('#2563eb')).toBe('#ffffff');
    expect(pickContrastForeground('#ffd60a')).toBe('#0b0f17');
  });

  it('validates, exports, and resolves custom theme JSON', () => {
    const base = BUILTIN_THEMES[0]!;
    const exported = exportThemeJson({ ...base, id: 'my-ocean', name: 'My Ocean' });
    const parsed = validateThemeJson(JSON.parse(exported));
    expect(parsed.id).toBe('custom:my-ocean');
    expect(resolveTheme('custom:my-ocean', [parsed]).name).toBe('My Ocean');

    expect(() => validateThemeJson({ id: 'bad' })).toThrow();
  });

  it('computes bounded background opacity and blur', () => {
    const style = getBackgroundStyle({
      background_preset: 'grid',
      background_custom_path: null,
      background_opacity: 80,
      background_blur: 30,
    });
    expect(style.opacity).toBe(0.3);
    expect(style.filter).toBe('blur(20px)');
  });
});
