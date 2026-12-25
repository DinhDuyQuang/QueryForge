import { describe, expect, it } from 'vitest';
import type { ColumnMeta } from '../ipc/bindings/ColumnMeta';
import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';
import type { RoutineParamInfo } from '../ipc/bindings/RoutineParamInfo';
import { validateRoutineParam } from '../routines/validator';
import {
  formatCellText,
  formatRowsCounter,
  serializeRowsCsv,
  serializeRowsJson,
  serializeRowsMarkdown,
  serializeRowsSqlInsert,
  serializeRowsTsv,
} from './formatters';
import {
  appendReportToOutput,
  clearOutputEntries,
  getOutputEntries,
  OUTPUT_MAX_ENTRIES,
} from './output-store.svelte';

const COLS: ColumnMeta[] = [
  {
    name: 'id',
    org_name: 'id',
    table: 'users',
    org_table: 'users',
    schema: 'qf_test',
    column_type: 'LONG',
    is_nullable: false,
    is_primary_key: true,
    is_auto_increment: true,
    is_unsigned: false,
    is_binary: false,
    max_length: 11,
  },
  {
    name: 'name',
    org_name: 'name',
    table: 'users',
    org_table: 'users',
    schema: 'qf_test',
    column_type: 'VAR_STRING',
    is_nullable: true,
    is_primary_key: false,
    is_auto_increment: false,
    is_unsigned: false,
    is_binary: false,
    max_length: 100,
  },
];

describe('Result formatters & serializers (P6-T02, P6-T06, P6-T07)', () => {
  it('formats rows counter in EN and VI locales ("100 / 9,267" vs "100 / 9.267")', () => {
    expect(formatRowsCounter(100, 9267, false, 'en')).toBe('100 / 9,267 rows');
    expect(formatRowsCounter(100, 9267, false, 'vi')).toBe('100 / 9.267 rows');
    expect(formatRowsCounter(100, null, true, 'en')).toBe('100 / … rows');
    expect(formatRowsCounter(100, null, false, 'en')).toBe('100 / ? rows');
  });

  it('formats BLOB size and NULL cells', () => {
    expect(formatCellText({ t: 'Null' })).toBe('NULL');
    expect(formatCellText({ t: 'Bytes', v: '0x48656C6C6F' })).toBe('BLOB (5 B)');
  });

  it('serializes TSV, CSV, JSON, Markdown, and SQL INSERT', () => {
    const rows = [
      [
        { t: 'Int', v: '1' },
        { t: 'Text', v: "O'Reilly, Inc" },
      ],
      [{ t: 'Int', v: '2' }, { t: 'Null' }],
    ] as const;

    expect(serializeRowsTsv(COLS, rows, true)).toBe("id\tname\n1\tO'Reilly, Inc\n2\t");
    expect(serializeRowsCsv(COLS, rows)).toBe('id,name\n1,"O\'Reilly, Inc"\n2,');
    expect(JSON.parse(serializeRowsJson(COLS, rows))).toEqual([
      { id: '1', name: "O'Reilly, Inc" },
      { id: '2', name: null },
    ]);
    expect(serializeRowsMarkdown(COLS, rows)).toContain('| id | name |');
    expect(serializeRowsSqlInsert('users', COLS, rows)).toContain(
      "INSERT INTO `users` (`id`, `name`) VALUES (1, 'O\\'Reilly, Inc');",
    );
  });
});

describe('Output ring buffer (P6-T10)', () => {
  it('caps entries at 5000 per session', () => {
    clearOutputEntries('s-ring');
    const stmts = Array.from({ length: 120 }, (_, i) => ({
      index: i,
      sql_preview: `SELECT ${i}`,
      kind: 'SELECT',
      status: 'success' as const,
      duration_ms: 1n,
      fetch_ms: 0n,
      rows_affected: 0n,
      last_insert_id: 0n,
      warnings_count: 0,
      warnings: [],
      result_sets: [],
      error_message: null,
      error_code: null,
      error_line: null,
      in_transaction: false,
      cancel_notice: null,
    }));
    const rep: ExecutionReport = {
      task_id: 't1',
      tab_id: 'tab1',
      statements: stmts,
      total_duration_ms: 10n,
      completed_count: 120,
      failed_count: 0,
      cancelled: false,
      in_transaction: false,
      active_schema: null,
    };
    for (let k = 0; k < 45; k++) {
      appendReportToOutput('s-ring', rep);
    }
    expect(getOutputEntries('s-ring')).toHaveLength(OUTPUT_MAX_ENTRIES);
  });
});

describe('Routine parameter validator (P7-T03)', () => {
  function param(overrides: Partial<RoutineParamInfo>): RoutineParamInfo {
    return {
      ordinal_position: 1,
      mode: 'IN',
      name: 'p',
      data_type: 'int',
      dtd_identifier: 'int',
      char_max_length: null,
      numeric_precision: null,
      numeric_scale: null,
      datetime_precision: null,
      enum_values: [],
      description_en: '',
      description_vi: '',
      format_hint_en: '',
      format_hint_vi: '',
      example: '',
      ...overrides,
    };
  }

  it('validates integers, decimals, dates (including leap years), enums, and JSON', () => {
    expect(
      validateRoutineParam(
        param({ data_type: 'tinyint', dtd_identifier: 'tinyint unsigned' }),
        '-1',
        false,
      ),
    ).not.toBeNull();
    expect(
      validateRoutineParam(
        param({ data_type: 'tinyint', dtd_identifier: 'tinyint unsigned' }),
        '255',
        false,
      ),
    ).toBeNull();
    expect(
      validateRoutineParam(
        param({ data_type: 'decimal', numeric_precision: 5n, numeric_scale: 2n }),
        '123.45',
        false,
      ),
    ).toBeNull();
    expect(
      validateRoutineParam(
        param({ data_type: 'decimal', numeric_precision: 5n, numeric_scale: 2n }),
        '123.456',
        false,
      ),
    ).not.toBeNull();
    expect(validateRoutineParam(param({ data_type: 'date' }), '2024-02-29', false)).toBeNull();
    expect(validateRoutineParam(param({ data_type: 'date' }), '2025-02-29', false)).not.toBeNull();
    expect(
      validateRoutineParam(param({ data_type: 'enum', enum_values: ['a', 'b'] }), 'c', false),
    ).not.toBeNull();
    expect(validateRoutineParam(param({ data_type: 'json' }), '{"a":1}', false)).toBeNull();
    expect(validateRoutineParam(param({ data_type: 'json' }), '{bad', false)).not.toBeNull();
  });
});
