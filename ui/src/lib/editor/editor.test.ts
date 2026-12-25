import { EditorSelection, EditorState, type Extension, type Transaction } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { describe, expect, it } from 'vitest';
import { buildCompletionsForContext, seedCompletionSnapshot } from './autocomplete';
import { duplicateLinesOrSelection } from './commands';
import { formatSql } from './formatter';
import { analyzeSqlContext, splitSql, statementAt, statementsInRange } from './sql-parser';

function runDup(
  docText: string,
  ranges: Array<{ anchor: number; head: number }>,
  extraExt: Extension[] = [],
): {
  doc: string;
  ranges: Array<{ anchor: number; head: number }>;
  lineBreak: string;
} {
  let state = EditorState.create({
    doc: docText,
    selection: EditorSelection.create(ranges.map((r) => EditorSelection.range(r.anchor, r.head))),
    extensions: [EditorState.allowMultipleSelections.of(true), ...extraExt],
  });
  const mockView = {
    get state() {
      return state;
    },
    dispatch(tr: Transaction) {
      state = tr.state;
    },
  } as unknown as EditorView;
  duplicateLinesOrSelection(mockView);
  return {
    doc: state.doc.toString(),
    ranges: state.selection.ranges.map((r) => ({ anchor: r.anchor, head: r.head })),
    lineBreak: state.lineBreak,
  };
}

describe('Ctrl+D duplicateLinesOrSelection (P5-T06)', () => {
  it('duplicates a middle line and keeps cursor column', () => {
    const res = runDup('SELECT 1;\nSELECT 2;\nSELECT 3;', [{ anchor: 13, head: 13 }]);
    expect(res.doc).toBe('SELECT 1;\nSELECT 2;\nSELECT 2;\nSELECT 3;');
    expect(res.ranges[0]).toEqual({ anchor: 23, head: 23 });
  });

  it('duplicates the last line without trailing newline', () => {
    const res = runDup('SELECT 1;\nSELECT 2', [{ anchor: 15, head: 15 }]);
    expect(res.doc).toBe('SELECT 1;\nSELECT 2\nSELECT 2');
    expect(res.ranges[0]).toEqual({ anchor: 24, head: 24 });
  });

  it('duplicates a multi-line selection', () => {
    const res = runDup('a\nb\nc\nd', [{ anchor: 2, head: 5 }]);
    expect(res.doc).toBe('a\nb\nc\nb\nc\nd');
    expect(res.ranges[0]).toEqual({ anchor: 6, head: 9 });
  });

  it('duplicates multiple cursors in one transaction', () => {
    const res = runDup('one\ntwo\nthree', [
      { anchor: 1, head: 1 },
      { anchor: 9, head: 9 },
    ]);
    expect(res.doc).toBe('one\none\ntwo\nthree\nthree');
    expect(res.ranges).toHaveLength(2);
    expect(res.ranges[0]).toEqual({ anchor: 5, head: 5 });
  });

  it('preserves CRLF line endings when document uses CRLF', () => {
    const res = runDup(
      'line1\r\nline2',
      [{ anchor: 2, head: 2 }],
      [EditorState.lineSeparator.of('\r\n')],
    );
    expect(res.lineBreak).toBe('\r\n');
    expect(res.doc).toBe('line1\nline1\nline2');
  });
});

describe('sql-parser DELIMITER splitter & context (P5-T03, P5-T09)', () => {
  it('handles DELIMITER $$ routines and statementAt cursor', () => {
    const sql =
      'SELECT 1;\nDELIMITER $$\nCREATE PROCEDURE p() BEGIN SELECT 2; END$$\nDELIMITER ;\nSELECT 3;';
    const stmts = splitSql(sql);
    expect(stmts).toHaveLength(3);
    expect(stmts[0]?.kind).toBe('Select');
    expect(stmts[1]?.kind).toBe('Create');
    expect(stmts[2]?.kind).toBe('Select');

    const atProc = statementAt(sql, sql.indexOf('SELECT 2'));
    expect(atProc?.kind).toBe('Create');
    expect(statementsInRange(sql, 0, sql.length)).toHaveLength(3);
  });

  it('detects Table, Column, Alias, Schema, and Routine scopes', () => {
    const c1 = analyzeSqlContext('SELECT * FROM ', 14);
    expect(c1.scope.type).toBe('Table');

    const c2 = analyzeSqlContext('SELECT u. FROM users u', 9);
    expect(c2.scope.type).toBe('Column');
    if (c2.scope.type === 'Column') {
      expect(c2.scope.qualifier).toBe('u');
      expect(c2.scope.tablesInScope[0]?.table).toBe('users');
    }

    expect(analyzeSqlContext('USE qf_', 7).scope.type).toBe('Schema');
    expect(analyzeSqlContext('CALL sp_', 8).scope.type).toBe('Routine');
  });
});

describe('SQL formatter (P5-T08)', () => {
  it('formats queries without altering token stream and handles invalid SQL safely', () => {
    const samples = [
      'select id,name from users where active=1 order by id desc',
      'insert into orders (user_id, total) values (1, 99.5)',
      'update users set name = "alice" where id = 5',
      'select u.id, count(*) from users u join orders o on o.user_id = u.id group by u.id',
    ];
    for (const s of samples) {
      const res = formatSql(s, { keywordCase: 'upper', tabWidth: 2 });
      expect(res.error).toBeNull();
      const normIn = s.replace(/\s+/g, '').toLowerCase();
      const normOut = res.formatted.replace(/\s+/g, '').toLowerCase();
      expect(normOut).toBe(normIn);
    }

    const bad = "SELECT 'unclosed";
    const errRes = formatSql(bad);
    expect(errRes.formatted).toBe(bad);
    expect(errRes.error).not.toBeNull();
  });
});

describe('Autocomplete ranking & metadata suggestions (P5-T09)', () => {
  it('ranks prefix matches and resolves aliased table columns', () => {
    const snap = {
      schemas: [
        {
          name: 'qf_test',
          charset: 'utf8mb4',
          collation: 'utf8mb4_unicode_ci',
          is_system: false,
        },
      ],
      tablesBySchema: new Map([
        [
          'qf_test',
          [
            {
              schema: 'qf_test',
              name: 'users',
              engine: 'InnoDB',
              estimated_rows: 10n,
              data_length: 16384n,
              index_length: 0n,
              comment: '',
              create_time: null,
              collation: 'utf8mb4_unicode_ci',
            },
          ],
        ],
      ]),
      viewsBySchema: new Map(),
      routinesBySchema: new Map(),
      columnsBySchema: new Map([
        [
          'qf_test',
          new Map([
            [
              'users',
              [
                {
                  table_name: 'users',
                  column_name: 'user_email',
                  column_type: 'varchar(255)',
                  column_key: 'UNI',
                },
                {
                  table_name: 'users',
                  column_name: 'id',
                  column_type: 'bigint',
                  column_key: 'PRI',
                },
              ],
            ],
          ]),
        ],
      ]),
    };

    seedCompletionSnapshot('sess-1', snap);
    const sql = 'SELECT u.us FROM users u';
    const res = buildCompletionsForContext(sql, 11, snap, 'qf_test', true);
    expect(res.options.some((o) => o.label === 'user_email')).toBe(true);
    expect(res.options.some((o) => o.label === 'id')).toBe(false);
  });

  it('ranks exact table match first and filters weak subsequence matches', () => {
    const snap = {
      schemas: [
        { name: 'bakery', charset: 'utf8mb4', collation: 'utf8mb4_0900_ai_ci', is_system: false },
      ],
      tablesBySchema: new Map([
        [
          'bakery',
          [
            {
              schema: 'bakery',
              name: 'AbpUserAccounts',
              engine: 'InnoDB',
              estimated_rows: 10n,
              data_length: 16384n,
              index_length: 0n,
              comment: null,
              create_time: null,
              collation: null,
            },
            {
              schema: 'bakery',
              name: 'AbpUserClaims',
              engine: 'InnoDB',
              estimated_rows: 10n,
              data_length: 16384n,
              index_length: 0n,
              comment: null,
              create_time: null,
              collation: null,
            },
            {
              schema: 'bakery',
              name: 'AbpUsers',
              engine: 'InnoDB',
              estimated_rows: 10n,
              data_length: 16384n,
              index_length: 0n,
              comment: null,
              create_time: null,
              collation: null,
            },
          ],
        ],
      ]),
      viewsBySchema: new Map(),
      routinesBySchema: new Map(),
      columnsBySchema: new Map(),
    };

    const sql = 'SELECT * FROM AbpUsers';
    const res = buildCompletionsForContext(sql, sql.length, snap, 'bakery', true);
    expect(res.options[0]?.label).toBe('AbpUsers');
    expect(res.options.some((o) => o.label === 'AbpUserAccounts')).toBe(false);
  });
});
