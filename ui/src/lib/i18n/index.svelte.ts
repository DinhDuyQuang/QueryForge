import type { AppError } from '../ipc/bindings/AppError';
import { en, type TranslationDict } from './en';
import { ERROR_CATALOG_EN, type ErrorExplanation } from './errors.en';
import { ERROR_CATALOG_VI } from './errors.vi';
import { vi } from './vi';

export type LocaleId = 'en' | 'vi';

const DICTIONARIES: Record<LocaleId, TranslationDict> = {
  en,
  vi,
};

let currentLocale = $state<LocaleId>('en');

export function getLocale(): LocaleId {
  return currentLocale;
}

export function setLocale(next: string): LocaleId {
  currentLocale = next === 'vi' ? 'vi' : 'en';
  if (typeof document !== 'undefined') {
    document.documentElement.lang = currentLocale;
  }
  return currentLocale;
}

function resolvePath(dict: TranslationDict, key: string): string | undefined {
  if (key.startsWith('errors.')) {
    const code = key.slice('errors.'.length);
    return (dict.errors as Record<string, string>)[code];
  }
  const parts = key.split('.');
  let node: unknown = dict;
  for (const part of parts) {
    if (typeof node !== 'object' || node === null) {
      return undefined;
    }
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === 'string' ? node : undefined;
}

/**
 * Translates a dot-separated key in the active locale with `{param}` interpolation.
 */
export function t(key: string, params?: Record<string, string | number>): string {
  const dict = DICTIONARIES[currentLocale] ?? DICTIONARIES.en;
  let template = resolvePath(dict, key) ?? resolvePath(DICTIONARIES.en, key) ?? key;

  if (params) {
    for (const [paramKey, paramValue] of Object.entries(params)) {
      template = template.replaceAll(`{${paramKey}}`, String(paramValue));
    }
  }
  return template;
}

/**
 * Formats a number according to the active locale (e.g. `9,267` in EN vs `9.267` in VI).
 */
export function formatNumber(value: number, locale: LocaleId = currentLocale): string {
  const tag = locale === 'vi' ? 'vi-VN' : 'en-US';
  return new Intl.NumberFormat(tag).format(value);
}

/**
 * Formats a Date or timestamp according to the active locale.
 */
export function formatDate(
  value: Date | number | string,
  locale: LocaleId = currentLocale,
): string {
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const date = value instanceof Date ? value : new Date(value);
  const tag = locale === 'vi' ? 'vi-VN' : 'en-US';
  return new Intl.DateTimeFormat(tag, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  }).format(date);
}

/**
 * Translates a structured backend `AppError` into a localized user-facing message.
 */
export function translateError(err: AppError): string {
  const dict = DICTIONARIES[currentLocale] ?? DICTIONARIES.en;
  const errorsMap = dict.errors as Record<string, string>;
  const fallbackMap = DICTIONARIES.en.errors as Record<string, string>;
  let msg = errorsMap[err.code] ?? fallbackMap[err.code] ?? err.code;

  for (const [paramKey, paramValue] of Object.entries(err.params)) {
    msg = msg.replaceAll(`{${paramKey}}`, String(paramValue));
  }
  if (err.detail) {
    return `${msg} (${err.detail})`;
  }
  return msg;
}

export interface DetailedErrorInfo extends ErrorExplanation {
  code: AppError['code'];
  detail: string | null;
}

/**
 * Returns localized title, possible causes, and actionable fixes for any `AppError` (P3-T12).
 */
export function getErrorExplanation(err: AppError): DetailedErrorInfo {
  const catalog = currentLocale === 'vi' ? ERROR_CATALOG_VI : ERROR_CATALOG_EN;
  const entry = catalog[err.code] ?? ERROR_CATALOG_EN[err.code] ?? ERROR_CATALOG_EN.Internal;
  return {
    ...entry,
    code: err.code,
    detail: err.detail ?? null,
  };
}
