import type { RoutineParamInfo } from '../ipc/bindings/RoutineParamInfo';

export function validateRoutineParam(
  param: RoutineParamInfo,
  rawValue: string,
  isNull: boolean,
): string | null {
  if (param.mode.toUpperCase() === 'OUT' || isNull) return null;

  const dt = param.data_type.toLowerCase();
  const val = rawValue.trim();

  if (
    dt === 'tinyint' ||
    dt === 'smallint' ||
    dt === 'mediumint' ||
    dt === 'int' ||
    dt === 'integer' ||
    dt === 'bigint'
  ) {
    if (!/^-?\d+$/.test(val)) return 'Must be an integer';
    try {
      const n = BigInt(val);
      const unsigned = param.dtd_identifier.toLowerCase().includes('unsigned');
      if (unsigned && n < 0n) return 'Unsigned integer cannot be negative';
      if (dt === 'tinyint') {
        const [min, max] = unsigned ? [0n, 255n] : [-128n, 127n];
        if (n < min || n > max) return `Range: ${min}..${max}`;
      } else if (dt === 'smallint') {
        const [min, max] = unsigned ? [0n, 65535n] : [-32768n, 32767n];
        if (n < min || n > max) return `Range: ${min}..${max}`;
      } else if (dt === 'int' || dt === 'integer') {
        const [min, max] = unsigned ? [0n, 4294967295n] : [-2147483648n, 2147483647n];
        if (n < min || n > max) return `Range: ${min}..${max}`;
      }
    } catch {
      return 'Invalid integer';
    }
    return null;
  }

  if (dt === 'decimal' || dt === 'numeric') {
    if (!/^-?\d+(\.\d+)?$/.test(val)) return 'Must be a valid decimal number';
    const [intPart = '', fracPart = ''] = val.replace(/^-/, '').split('.');
    const prec = Number(param.numeric_precision ?? 10);
    const scale = Number(param.numeric_scale ?? 2);
    if (fracPart.length > scale) return `At most ${scale} decimal places`;
    if (intPart.length + fracPart.length > prec) return `Exceeds precision (${prec})`;
    return null;
  }

  if (dt === 'float' || dt === 'double' || dt === 'real') {
    if (!val || Number.isNaN(Number(val))) return 'Must be a valid number';
    return null;
  }

  if (dt === 'char' || dt === 'varchar') {
    const maxLen = param.char_max_length !== null ? Number(param.char_max_length) : null;
    if (maxLen !== null && Array.from(rawValue).length > maxLen) {
      return `Exceeds max length (${maxLen} chars)`;
    }
    return null;
  }

  if (dt === 'date') {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(val);
    if (!m) return 'Expected YYYY-MM-DD';
    const y = Number(m[1]);
    const mo = Number(m[2]);
    const d = Number(m[3]);
    const dtObj = new Date(Date.UTC(y, mo - 1, d));
    if (
      dtObj.getUTCFullYear() !== y ||
      dtObj.getUTCMonth() !== mo - 1 ||
      dtObj.getUTCDate() !== d
    ) {
      return 'Invalid calendar date';
    }
    return null;
  }

  if (dt === 'datetime' || dt === 'timestamp') {
    if (!/^\d{4}-\d{2}-\d{2}[ T]\d{2}:\d{2}:\d{2}(\.\d{1,6})?$/.test(val)) {
      return 'Expected YYYY-MM-DD hh:mm:ss';
    }
    return null;
  }

  if (dt === 'time') {
    if (!/^-?\d{1,3}:\d{2}:\d{2}(\.\d{1,6})?$/.test(val)) return 'Expected hh:mm:ss';
    return null;
  }

  if (dt === 'year') {
    const y = Number(val);
    if (!/^\d{4}$/.test(val) || y < 1901 || y > 2155) return 'Year must be 1901..2155';
    return null;
  }

  if (dt === 'enum' && param.enum_values.length > 0) {
    if (!param.enum_values.includes(rawValue)) {
      return `Allowed: ${param.enum_values.join(', ')}`;
    }
    return null;
  }

  if (dt === 'json') {
    try {
      JSON.parse(rawValue);
      return null;
    } catch {
      return 'Invalid JSON';
    }
  }

  return null;
}
