import type { CellValue } from '../ipc/bindings/CellValue';
import type { ColumnMeta } from '../ipc/bindings/ColumnMeta';

export function formatCellText(val: CellValue): string {
  if (val.t === 'Null') return 'NULL';
  if (val.t === 'Bytes') {
    const rawHex = val.v.startsWith('0x') ? val.v.slice(2).replace(/\.\.\.$/, '') : val.v;
    const approxBytes = Math.floor(rawHex.length / 2);
    if (approxBytes >= 1024) {
      return `BLOB (${(approxBytes / 1024).toFixed(1)} KB)`;
    }
    return `BLOB (${approxBytes} B)`;
  }
  return String(val.v);
}

export function isNumericColumn(col: ColumnMeta): boolean {
  const ct = col.column_type.toUpperCase();
  return (
    ct.includes('INT') ||
    ct === 'TINY' ||
    ct === 'SHORT' ||
    ct === 'LONG' ||
    ct === 'LONGLONG' ||
    ct === 'INT24' ||
    ct.includes('DECIMAL') ||
    ct === 'FLOAT' ||
    ct === 'DOUBLE'
  );
}

export function formatLocaleNumber(n: number, locale: 'en' | 'vi'): string {
  return new Intl.NumberFormat(locale === 'vi' ? 'vi-VN' : 'en-US').format(n);
}

export function formatRowsCounter(
  shown: number,
  total: number | null,
  counting: boolean,
  locale: 'en' | 'vi',
): string {
  const sStr = formatLocaleNumber(shown, locale);
  if (counting) return `${sStr} / … rows`;
  if (total === null) return `${sStr} / ? rows`;
  return `${sStr} / ${formatLocaleNumber(total, locale)} rows`;
}

export function cellToTsv(val: CellValue): string {
  if (val.t === 'Null') return '';
  return String(val.v).replace(/[\t\r\n]+/g, ' ');
}

export function serializeRowsTsv(
  columns: readonly ColumnMeta[],
  rows: readonly (readonly CellValue[])[],
  includeHeader: boolean,
): string {
  const lines: string[] = [];
  if (includeHeader) {
    lines.push(columns.map((c) => c.name).join('\t'));
  }
  for (const r of rows) {
    lines.push(r.map(cellToTsv).join('\t'));
  }
  return lines.join('\n');
}

export function serializeRowsCsv(
  columns: readonly ColumnMeta[],
  rows: readonly (readonly CellValue[])[],
): string {
  const esc = (s: string): string =>
    s.includes(',') || s.includes('"') || s.includes('\n') ? `"${s.replaceAll('"', '""')}"` : s;
  const lines = [columns.map((c) => esc(c.name)).join(',')];
  for (const r of rows) {
    lines.push(r.map((c) => (c.t === 'Null' ? '' : esc(String(c.v)))).join(','));
  }
  return lines.join('\n');
}

export function serializeRowsJson(
  columns: readonly ColumnMeta[],
  rows: readonly (readonly CellValue[])[],
): string {
  const objs = rows.map((r) => {
    const obj: Record<string, unknown> = {};
    columns.forEach((c, idx) => {
      const cell = r[idx];
      obj[c.name] = !cell || cell.t === 'Null' ? null : cell.v;
    });
    return obj;
  });
  return JSON.stringify(objs, null, 2);
}

export function serializeRowsMarkdown(
  columns: readonly ColumnMeta[],
  rows: readonly (readonly CellValue[])[],
): string {
  const header = `| ${columns.map((c) => c.name).join(' | ')} |`;
  const sep = `| ${columns.map(() => '---').join(' | ')} |`;
  const body = rows.map(
    (r) =>
      `| ${r.map((c) => (c.t === 'Null' ? 'NULL' : String(c.v).replaceAll('|', '\\|'))).join(' | ')} |`,
  );
  return [header, sep, ...body].join('\n');
}

export function serializeRowsSqlInsert(
  tableName: string,
  columns: readonly ColumnMeta[],
  rows: readonly (readonly CellValue[])[],
): string {
  const qTbl = `\`${tableName.replaceAll('`', '``')}\``;
  const colList = columns.map((c) => `\`${c.name.replaceAll('`', '``')}\``).join(', ');
  return rows
    .map((r) => {
      const vals = r.map((c) => {
        if (c.t === 'Null') return 'NULL';
        if (c.t === 'Int' || c.t === 'Uint' || c.t === 'Float') return String(c.v);
        if (c.t === 'Bytes') return `X'${c.v.replace(/^0x/, '').replace(/\.\.\.$/, '')}'`;
        return `'${String(c.v).replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`;
      });
      return `INSERT INTO ${qTbl} (${colList}) VALUES (${vals.join(', ')});`;
    })
    .join('\n');
}
