import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from '@codemirror/autocomplete';
import { getLocale } from '../i18n/index.svelte';
import type { BulkColumnEntry } from '../ipc/bindings/BulkColumnEntry';
import type { RoutineInfo } from '../ipc/bindings/RoutineInfo';
import type { SchemaInfo } from '../ipc/bindings/SchemaInfo';
import type { TableInfo } from '../ipc/bindings/TableInfo';
import type { ViewInfo } from '../ipc/bindings/ViewInfo';
import {
  metaListColumnsBulk,
  metaListRoutines,
  metaListSchemas,
  metaListTables,
  metaListViews,
} from '../ipc/meta';
import { MYSQL_FUNCTIONS, MYSQL_KEYWORDS, SQL_SNIPPETS as CATALOG_SNIPPETS } from './mysql-catalog';
import { SQL_SNIPPETS as TEMPLATE_SNIPPETS } from './snippets';
import { analyzeSqlContext, type TableRef } from './sql-parser';

export interface SessionMetaSnapshot {
  schemas: SchemaInfo[];
  tablesBySchema: Map<string, TableInfo[]>;
  viewsBySchema: Map<string, ViewInfo[]>;
  routinesBySchema: Map<string, RoutineInfo[]>;
  columnsBySchema: Map<string, Map<string, BulkColumnEntry[]>>;
}

const sessionCache = new Map<string, SessionMetaSnapshot>();
const recentUsage = new Map<string, number>();

export function recordCompletionUsage(label: string): void {
  const key = label.toLowerCase();
  recentUsage.set(key, (recentUsage.get(key) ?? 0) + 1);
}

export function invalidateCompletionCache(sessionId?: string): void {
  if (sessionId) {
    sessionCache.delete(sessionId);
  } else {
    sessionCache.clear();
  }
}

export function lookupCachedColumn(
  sessionId: string,
  schema: string | null,
  word: string,
): { table: string; columnType: string; nullable: boolean } | null {
  if (!sessionId || !schema) return null;
  const snap = sessionCache.get(sessionId);
  const byTable = snap?.columnsBySchema.get(schema);
  if (!byTable) return null;
  const lower = word.toLowerCase();
  for (const [table, cols] of byTable.entries()) {
    const found = cols.find((c) => c.column_name.toLowerCase() === lower);
    if (found) {
      return {
        table,
        columnType: found.column_type,
        nullable: true,
      };
    }
  }
  return null;
}

export function seedCompletionSnapshot(sessionId: string, snapshot: SessionMetaSnapshot): void {
  sessionCache.set(sessionId, snapshot);
}

async function ensureSchemaLoaded(
  sessionId: string,
  schema: string | null,
): Promise<SessionMetaSnapshot | null> {
  if (!sessionId) return null;
  let snap = sessionCache.get(sessionId);
  if (!snap) {
    snap = {
      schemas: [],
      tablesBySchema: new Map(),
      viewsBySchema: new Map(),
      routinesBySchema: new Map(),
      columnsBySchema: new Map(),
    };
    sessionCache.set(sessionId, snap);
  }

  if (snap.schemas.length === 0) {
    try {
      snap.schemas = await metaListSchemas(sessionId, false);
    } catch {
      return snap;
    }
  }

  if (schema) {
    if (!snap.tablesBySchema.has(schema)) {
      try {
        const [tables, views, routines, cols] = await Promise.all([
          metaListTables(sessionId, schema),
          metaListViews(sessionId, schema),
          metaListRoutines(sessionId, schema),
          metaListColumnsBulk(sessionId, schema),
        ]);
        snap.tablesBySchema.set(schema, tables);
        snap.viewsBySchema.set(schema, views);
        snap.routinesBySchema.set(schema, routines);
        const byTable = new Map<string, BulkColumnEntry[]>();
        for (const c of cols) {
          const list = byTable.get(c.table_name) ?? [];
          list.push(c);
          byTable.set(c.table_name, list);
        }
        snap.columnsBySchema.set(schema, byTable);
      } catch {
        // Best-effort offline/disconnected guard
      }
    }
  }

  return snap;
}

function fuzzyScore(candidate: string, prefix: string): number | null {
  if (!prefix) return 50;
  const c = candidate.toLowerCase();
  const p = prefix.toLowerCase();
  if (c === p) return 100;
  if (c.startsWith(p)) return 85;
  if (c.includes(p)) return 60;

  // Subsequence fuzzy match
  let pi = 0;
  for (let ci = 0; ci < c.length && pi < p.length; ci++) {
    if (c[ci] === p[pi]) pi++;
  }
  if (pi === p.length) return 30;
  return null;
}

function scoreBoost(label: string, base: number): number {
  const freq = recentUsage.get(label.toLowerCase()) ?? 0;
  return base + Math.min(freq * 2, 14);
}

function resolveTableColumns(
  snap: SessionMetaSnapshot,
  defaultSchema: string | null,
  ref: TableRef,
): BulkColumnEntry[] {
  const schema = ref.schema ?? defaultSchema;
  if (schema) {
    const byTbl = snap.columnsBySchema.get(schema);
    if (byTbl) {
      for (const [tblName, cols] of byTbl) {
        if (tblName.toLowerCase() === ref.table.toLowerCase()) return cols;
      }
    }
  }
  for (const byTbl of snap.columnsBySchema.values()) {
    for (const [tblName, cols] of byTbl) {
      if (tblName.toLowerCase() === ref.table.toLowerCase()) return cols;
    }
  }
  return [];
}

export function buildCompletionsForContext(
  sql: string,
  cursor: number,
  snap: SessionMetaSnapshot | null,
  defaultSchema: string | null,
  uppercaseKeywords: boolean,
): { from: number; options: Completion[] } {
  const ctx = analyzeSqlContext(sql, cursor);
  const lang = getLocale();
  const rawOptions: { opt: Completion; match: number; boost: number }[] = [];
  const seen = new Set<string>();

  const pushOpt = (opt: Completion, baseScore: number): void => {
    const key = `${opt.type ?? ''}:${opt.label}`;
    if (seen.has(key)) return;
    const match = fuzzyScore(opt.label, ctx.prefix);
    if (match === null) return;
    seen.add(key);
    const boost = scoreBoost(opt.label, baseScore + match - 50);
    rawOptions.push({
      opt: { ...opt, boost },
      match,
      boost,
    });
  };

  if (snap) {
    if (ctx.scope.type === 'Schema') {
      for (const s of snap.schemas) {
        pushOpt(
          {
            label: s.name,
            type: 'namespace',
            detail: s.charset,
          },
          40,
        );
      }
    } else if (ctx.scope.type === 'Routine') {
      const targetSchema = defaultSchema;
      const routines = targetSchema ? (snap.routinesBySchema.get(targetSchema) ?? []) : [];
      for (const r of routines) {
        pushOpt(
          {
            label: r.name,
            type: 'function',
            detail: r.routine_type,
            apply: `${r.name}()`,
          },
          40,
        );
      }
    } else if (ctx.scope.type === 'Table') {
      const targetSchema = ctx.scope.schemaPrefix ?? defaultSchema;
      if (targetSchema) {
        for (const tbl of snap.tablesBySchema.get(targetSchema) ?? []) {
          pushOpt({ label: tbl.name, type: 'class', detail: 'TABLE' }, 45);
        }
        for (const v of snap.viewsBySchema.get(targetSchema) ?? []) {
          pushOpt({ label: v.name, type: 'interface', detail: 'VIEW' }, 40);
        }
      }
      if (!ctx.scope.schemaPrefix) {
        for (const s of snap.schemas) {
          pushOpt({ label: `${s.name}.`, type: 'namespace', detail: 'SCHEMA' }, 20);
        }
      }
    } else if (ctx.scope.type === 'Column') {
      const { qualifier, tablesInScope } = ctx.scope;
      const matchingRefs = qualifier
        ? tablesInScope.filter(
            (t) =>
              (t.alias && t.alias.toLowerCase() === qualifier.toLowerCase()) ||
              t.table.toLowerCase() === qualifier.toLowerCase(),
          )
        : tablesInScope;

      const refsToSearch =
        matchingRefs.length > 0
          ? matchingRefs
          : qualifier
            ? [{ schema: null, table: qualifier, alias: null }]
            : [];

      for (const ref of refsToSearch) {
        const cols = resolveTableColumns(snap, defaultSchema, ref);
        for (const c of cols) {
          pushOpt(
            {
              label: c.column_name,
              type: 'property',
              detail: c.column_key ? `${c.column_type} (${c.column_key})` : c.column_type,
              info: `${ref.table}.${c.column_name}`,
            },
            50,
          );
        }
      }

      if (!qualifier) {
        for (const ref of tablesInScope) {
          const label = ref.alias ?? ref.table;
          pushOpt({ label, type: 'variable', detail: ref.table }, 25);
        }
      }
    }
  }

  if (ctx.scope.type === 'General' || (ctx.scope.type === 'Column' && !ctx.scope.qualifier)) {
    for (const fn of MYSQL_FUNCTIONS) {
      pushOpt(
        {
          label: uppercaseKeywords ? fn.name : fn.name.toLowerCase(),
          type: 'function',
          detail: fn.signature,
          info: lang === 'vi' ? fn.vi : fn.en,
          apply: `${uppercaseKeywords ? fn.name : fn.name.toLowerCase()}(`,
        },
        12,
      );
    }
    for (const kw of MYSQL_KEYWORDS) {
      pushOpt(
        {
          label: uppercaseKeywords ? kw : kw.toLowerCase(),
          type: 'keyword',
        },
        5,
      );
    }
    for (const snip of TEMPLATE_SNIPPETS) {
      pushOpt(snip, 18);
    }
    for (const sn of CATALOG_SNIPPETS) {
      pushOpt(
        {
          label: sn.trigger,
          type: 'text',
          detail: sn.label,
          info: lang === 'vi' ? sn.vi : sn.en,
          apply: sn.template,
        },
        15,
      );
    }
  }

  const hasStrongMatch = ctx.prefix.length >= 2 && rawOptions.some((r) => r.match >= 60);
  const filtered = hasStrongMatch ? rawOptions.filter((r) => r.match >= 60) : rawOptions;
  filtered.sort((a, b) => b.boost - a.boost || a.opt.label.localeCompare(b.opt.label));

  return { from: ctx.replaceStart, options: filtered.map((r) => r.opt) };
}

export interface SqlAutocompleteConfig {
  getSessionId: () => string;
  getSchema: () => string | null;
  getEnabled: () => boolean;
  getUppercaseKeywords: () => boolean;
}

export function createSqlAutocompleteExtension(cfg: SqlAutocompleteConfig) {
  const source = async (context: CompletionContext): Promise<CompletionResult | null> => {
    if (!cfg.getEnabled() && !context.explicit) return null;

    const docText = context.state.doc.toString();
    const sqlCtx = analyzeSqlContext(docText, context.pos);
    const allowEmptyPrefix = sqlCtx.scope.type === 'Table' || sqlCtx.scope.type === 'Schema';
    if (
      !context.explicit &&
      !allowEmptyPrefix &&
      sqlCtx.prefix.length < 1 &&
      !docText.slice(0, context.pos).endsWith('.')
    ) {
      return null;
    }

    const sessionId = cfg.getSessionId();
    const schema =
      sqlCtx.scope.type === 'Table' && sqlCtx.scope.schemaPrefix
        ? sqlCtx.scope.schemaPrefix
        : cfg.getSchema();
    const snap = sessionId ? await ensureSchemaLoaded(sessionId, schema) : null;

    const { from, options } = buildCompletionsForContext(
      docText,
      context.pos,
      snap,
      cfg.getSchema(),
      cfg.getUppercaseKeywords(),
    );
    if (options.length === 0) return null;

    return {
      from,
      options,
      filter: false,
    };
  };

  return autocompletion({
    override: [source],
    activateOnTyping: true,
    activateOnTypingDelay: 50,
    icons: true,
  });
}
