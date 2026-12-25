import { describe, expect, it } from 'vitest';
import { en } from './en';
import { ERROR_CATALOG_EN } from './errors.en';
import { ERROR_CATALOG_VI } from './errors.vi';
import { vi } from './vi';
import { formatNumber, getErrorExplanation, setLocale, t, translateError } from './index.svelte';

function collectKeys(obj: Record<string, unknown>, prefix = ''): string[] {
  const keys: string[] = [];
  for (const [k, v] of Object.entries(obj)) {
    const path = prefix ? `${prefix}.${k}` : k;
    if (typeof v === 'string') {
      keys.push(path);
    } else if (typeof v === 'object' && v !== null) {
      keys.push(...collectKeys(v as Record<string, unknown>, path));
    }
  }
  return keys.sort();
}

describe('i18n dictionaries & formatting', () => {
  it('has identical translation key sets in en and vi', () => {
    const enKeys = collectKeys(en as unknown as Record<string, unknown>);
    const viKeys = collectKeys(vi as unknown as Record<string, unknown>);
    expect(viKeys).toEqual(enKeys);
  });

  it('interpolates parameters and switches locales immediately', () => {
    setLocale('en');
    expect(t('app.rowLimitLabel', { limit: 1000 })).toBe('Limit 1000');

    setLocale('vi');
    expect(t('app.rowLimitLabel', { limit: 1000 })).toBe('Giới hạn 1000');
    setLocale('en');
  });

  it('formats numbers per locale (Intl)', () => {
    expect(formatNumber(9267, 'en')).toBe('9,267');
    expect(formatNumber(9267, 'vi')).toBe('9.267');
  });

  it('translates AppError codes', () => {
    setLocale('en');
    const msg = translateError({
      code: 'Auth.AccessDenied',
      source_kind: 'Auth',
      params: {},
      detail: 'user=root',
    });
    expect(msg).toContain('Access denied');
    expect(msg).toContain('user=root');

    const detailed = getErrorExplanation({
      code: 'Auth.AccessDenied',
      source_kind: 'Auth',
      params: {},
      detail: '1045',
    });
    expect(detailed.causes.length).toBeGreaterThan(0);
    expect(detailed.fixes.length).toBeGreaterThan(0);
  });

  it('has identical ErrorCode keys in errors.en and errors.vi', () => {
    const enCodes = Object.keys(ERROR_CATALOG_EN).sort();
    const viCodes = Object.keys(ERROR_CATALOG_VI).sort();
    expect(viCodes).toEqual(enCodes);
  });
});
