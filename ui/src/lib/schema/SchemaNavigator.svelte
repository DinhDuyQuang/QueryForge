<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import {
    Checkbox,
    ContextMenu,
    EmptyState,
    IconButton,
    Input,
    pushToast,
    type ContextMenuItem,
  } from '../components';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { t } from '../i18n/index.svelte';
  import type { SessionSummary } from '../ipc/bindings/SessionSummary';
  import type { TableInfo } from '../ipc/bindings/TableInfo';
  import { metaGetCreateDdl } from '../ipc/meta';
  import { getAppSettings } from '../settings/store.svelte';
  import TableHoverCard from './TableHoverCard.svelte';
  import {
    buildObjectContextMenu,
    type NavigatorNodeKind,
    type ObjectMenuContext,
  } from './contextMenu';
  import {
    changeDefaultSchema,
    getCachedColumns,
    getCachedForeignKeys,
    getCachedIndexes,
    getCachedRoutines,
    getCachedSchemas,
    getCachedTables,
    getCachedTriggers,
    getCachedViews,
    getDefaultSchemaOverride,
    getShowSystemSchemas,
    loadSchemaObjects,
    loadSchemas,
    loadTableDetails,
    matchesWildcard,
    refreshSessionMeta,
    setShowSystemSchemas,
  } from './store.svelte';

  interface Props {
    session: SessionSummary | null;
    onOpenSqlQuery: (sql: string, title?: string) => void;
    onOpenSchemaInspector: (schema: string) => void;
    onCreateSchema: () => void;
    onAlterSchema: (schema: string) => void;
    onDropSchema: (schema: string) => void;
    onOpenTableInspector: (schema: string, table: string) => void;
    onCreateTable: (schema: string) => void;
    onAlterTable: (schema: string, table: string) => void;
    onOpenObjectEditor: (
      kind: 'view' | 'procedure' | 'function',
      schema: string,
      name: string | null,
    ) => void;
    onExecuteRoutine?: (kind: 'procedure' | 'function', schema: string, name: string) => void;
    onExportData?: (schema: string, tables: string[]) => void;
    onImportData?: (schema: string, table: string | null) => void;
    onReviewSql: (schema: string | null, statements: string[]) => void;
  }

  let {
    session,
    onOpenSqlQuery,
    onOpenSchemaInspector,
    onCreateSchema,
    onAlterSchema,
    onDropSchema,
    onOpenTableInspector,
    onCreateTable,
    onAlterTable,
    onOpenObjectEditor,
    onExecuteRoutine,
    onExportData,
    onImportData,
    onReviewSql,
  }: Props = $props();

  let filter = $state('');
  let filterSchemaOnly = $state<string | null>(null);
  let selectedKey = $state<string | null>(null);

  const expandedNodes = new SvelteSet<string>();

  let ctxOpen = $state(false);
  let ctxX = $state(0);
  let ctxY = $state(0);
  let ctxItems = $state<ContextMenuItem[]>([]);

  let hoverTable = $state<TableInfo | null>(null);
  let hoverX = $state(0);
  let hoverY = $state(0);
  let hoverLoading = $state(false);
  let hoverTimer: ReturnType<typeof setTimeout> | null = null;

  const settings = $derived(getAppSettings());
  const sessionId = $derived(session?.session_id ?? '');
  const defaultSchema = $derived(
    sessionId ? (getDefaultSchemaOverride(sessionId) ?? session?.default_schema ?? null) : null,
  );
  const schemas = $derived(
    sessionId
      ? getCachedSchemas(sessionId).filter((s) => !filterSchemaOnly || s.name === filterSchemaOnly)
      : [],
  );

  $effect(() => {
    if (sessionId) {
      void loadSchemas(sessionId);
    }
  });

  function toggleNode(key: string, onExpand?: () => void): void {
    if (expandedNodes.has(key)) {
      expandedNodes.delete(key);
    } else {
      expandedNodes.add(key);
      onExpand?.();
    }
  }

  function startTableHover(table: TableInfo, x: number, y: number): void {
    if (hoverTimer) clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      hoverTable = table;
      hoverX = Math.min(x + 14, window.innerWidth - 420);
      hoverY = Math.min(y + 12, window.innerHeight - 360);
      const cached = getCachedColumns(sessionId, table.schema, table.name);
      if (cached.length === 0) {
        hoverLoading = true;
        void loadTableDetails(sessionId, table.schema, table.name).finally(
          () => (hoverLoading = false),
        );
      } else {
        hoverLoading = false;
      }
    }, 400);
  }

  function clearTableHover(): void {
    if (hoverTimer) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    hoverTable = null;
  }

  async function handleCopyOrSend(
    target: 'clipboard' | 'editor',
    kind: 'name' | 'create' | 'select' | 'insert' | 'update' | 'delete' | 'call',
    ctx: ObjectMenuContext,
  ): Promise<void> {
    if (!sessionId || !ctx.name) return;
    const qS = `\`${ctx.schema.replaceAll('`', '``')}\``;
    const qN = `\`${ctx.name.replaceAll('`', '``')}\``;
    let text = ctx.name;

    if (kind === 'select') {
      text = `SELECT * FROM ${qS}.${qN} LIMIT ${settings.query.default_row_limit};`;
    } else if (kind === 'delete') {
      text = `DELETE FROM ${qS}.${qN} WHERE /* condition */;`;
    } else if (kind === 'insert' || kind === 'update') {
      await loadTableDetails(sessionId, ctx.schema, ctx.name);
      const cols = getCachedColumns(sessionId, ctx.schema, ctx.name).map((c) => c.name);
      if (kind === 'insert') {
        const colList = cols.map((c) => `\`${c.replaceAll('`', '``')}\``).join(', ');
        const valList = cols.map((c) => `:${c}`).join(', ');
        text = `INSERT INTO ${qS}.${qN} (${colList})\nVALUES (${valList});`;
      } else {
        const sets = cols.map((c) => `\`${c.replaceAll('`', '``')}\` = :${c}`).join(',\n  ');
        text = `UPDATE ${qS}.${qN}\nSET\n  ${sets}\nWHERE /* condition */;`;
      }
    } else if (kind === 'call') {
      text = ctx.kind === 'function' ? `SELECT ${qS}.${qN}();` : `CALL ${qS}.${qN}();`;
    } else if (kind === 'create') {
      const objKind =
        ctx.kind === 'view'
          ? 'view'
          : ctx.kind === 'procedure'
            ? 'procedure'
            : ctx.kind === 'function'
              ? 'function'
              : 'table';
      text = await metaGetCreateDdl(sessionId, objKind, ctx.schema, ctx.name);
    }

    if (target === 'clipboard') {
      void navigator.clipboard?.writeText(text);
      pushToast(t('schema.copiedToClipboard'), 'info');
    } else {
      onOpenSqlQuery(text, ctx.name);
      pushToast(t('schema.sentToEditor'), 'info');
    }
  }

  function openMenu(
    event: MouseEvent,
    kind: NavigatorNodeKind,
    schema: string,
    name?: string,
  ): void {
    event.preventDefault();
    event.stopPropagation();
    clearTableHover();
    const schemaInfo = schemas.find((s) => s.name === schema);

    const ctx: ObjectMenuContext = {
      kind,
      schema,
      name,
      isDefaultSchema: defaultSchema === schema,
      isSystemSchema: schemaInfo?.is_system ?? false,
      isMariaDb: session?.server_info?.is_mariadb ?? false,
      rowLimit: settings.query.default_row_limit,
    };

    ctxItems = buildObjectContextMenu(ctx, {
      onSetDefaultSchema: (s) => void changeDefaultSchema(sessionId, s),
      onFilterSchema: (s) => (filterSchemaOnly = filterSchemaOnly === s ? null : s),
      onOpenSchemaInspector,
      onCreateSchema,
      onAlterSchema,
      onDropSchema,
      onCreateTable,
      onCreateTableLike: (s, tbl) => {
        const qS = `\`${s.replaceAll('`', '``')}\``;
        const qOld = `\`${tbl.replaceAll('`', '``')}\``;
        const qNew = `\`${`${tbl}_copy`.replaceAll('`', '``')}\``;
        onReviewSql(s, [`CREATE TABLE ${qS}.${qNew} LIKE ${qS}.${qOld}`]);
      },
      onAlterTable,
      onOpenTableInspector,
      onExecuteRoutine,
      onExportData,
      onImportData,
      onSelectRows: (s, n) => {
        const sql = `SELECT * FROM \`${s.replaceAll('`', '``')}\`.\`${n.replaceAll('`', '``')}\` LIMIT ${settings.query.default_row_limit};`;
        onOpenSqlQuery(sql, n);
      },
      onMaintenance: (op, s, tbl) => {
        const kw =
          op === 'analyze'
            ? 'ANALYZE TABLE'
            : op === 'optimize'
              ? 'OPTIMIZE TABLE'
              : op === 'check'
                ? 'CHECK TABLE'
                : 'CHECKSUM TABLE';
        onReviewSql(s, [`${kw} \`${s.replaceAll('`', '``')}\`.\`${tbl.replaceAll('`', '``')}\``]);
      },
      onTruncateTable: (s, tbl) =>
        onReviewSql(s, [
          `TRUNCATE TABLE \`${s.replaceAll('`', '``')}\`.\`${tbl.replaceAll('`', '``')}\``,
        ]),
      onDropTable: (s, tbl) =>
        onReviewSql(s, [
          `DROP TABLE \`${s.replaceAll('`', '``')}\`.\`${tbl.replaceAll('`', '``')}\``,
        ]),
      onCreateView: (s) => onOpenObjectEditor('view', s, null),
      onAlterView: (s, v) => onOpenObjectEditor('view', s, v),
      onDropView: (s, v) =>
        onReviewSql(s, [`DROP VIEW \`${s.replaceAll('`', '``')}\`.\`${v.replaceAll('`', '``')}\``]),
      onCreateRoutine: (s, k) => onOpenObjectEditor(k, s, null),
      onAlterRoutine: (s, k, n) => onOpenObjectEditor(k, s, n),
      onDropRoutine: (s, k, n) => {
        const kw = k === 'procedure' ? 'PROCEDURE' : 'FUNCTION';
        onReviewSql(s, [
          `DROP ${kw} \`${s.replaceAll('`', '``')}\`.\`${n.replaceAll('`', '``')}\``,
        ]);
      },
      onCopyOrSend: (target, k, c) => void handleCopyOrSend(target, k, c),
      onRefresh: (s, tbl) => void refreshSessionMeta(sessionId, s, tbl ?? null),
    });

    ctxX = event.clientX;
    ctxY = event.clientY;
    ctxOpen = true;
  }

  function iconForColKey(colKey: string): IconName {
    if (colKey === 'PRI') return 'pk';
    if (colKey === 'UNI') return 'unique';
    if (colKey === 'MUL') return 'fk';
    return 'column';
  }

  function filteredTables(schemaName: string) {
    return getCachedTables(sessionId, schemaName).filter((x) => matchesWildcard(x.name, filter));
  }

  function filteredViews(schemaName: string) {
    return getCachedViews(sessionId, schemaName).filter((x) => matchesWildcard(x.name, filter));
  }

  function filteredProcs(schemaName: string) {
    return getCachedRoutines(sessionId, schemaName).filter(
      (r) => r.routine_type === 'PROCEDURE' && matchesWildcard(r.name, filter),
    );
  }

  function filteredFuncs(schemaName: string) {
    return getCachedRoutines(sessionId, schemaName).filter(
      (r) => r.routine_type === 'FUNCTION' && matchesWildcard(r.name, filter),
    );
  }
</script>

{#if !session}
  <EmptyState
    icon="schema"
    title={t('shell.navigatorEmptyTitle')}
    description={t('shell.navigatorEmptyDesc')}
  />
{:else}
  <div class="qf-nav">
    <div class="qf-nav-toolbar">
      <Input bind:value={filter} placeholder={t('schema.filterPlaceholder')} />
      <IconButton
        icon="refresh"
        label={t('schema.ctxRefreshAll')}
        size={14}
        onclick={() => void refreshSessionMeta(sessionId)}
      />
    </div>
    <div class="qf-nav-sub">
      <Checkbox
        checked={getShowSystemSchemas()}
        label={t('schema.showSystemSchemas')}
        onchange={(v) => setShowSystemSchemas(v)}
      />
    </div>

    <div class="qf-nav-tree" role="tree" tabindex="0" onmouseleave={clearTableHover}>
      {#each schemas as schema (schema.name)}
        <!-- Schema Node -->
        <div
          role="treeitem"
          aria-selected={selectedKey === `s:${schema.name}`}
          aria-expanded={expandedNodes.has(`s:${schema.name}`)}
          tabindex="0"
          class="qf-nav-row {defaultSchema === schema.name
            ? 'is-default-schema'
            : ''} {selectedKey === `s:${schema.name}` ? 'is-selected' : ''}"
          onclick={() => {
            selectedKey = `s:${schema.name}`;
            toggleNode(`s:${schema.name}`, () => void loadSchemaObjects(sessionId, schema.name));
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              toggleNode(`s:${schema.name}`, () => void loadSchemaObjects(sessionId, schema.name));
            }
          }}
          oncontextmenu={(e) => openMenu(e, 'schema', schema.name)}
        >
          <Icon
            name={expandedNodes.has(`s:${schema.name}`) ? 'chevron-down' : 'chevron-right'}
            size={12}
          />
          <Icon name="schema" size={14} />
          <span class="qf-nav-label">{schema.name}</span>
        </div>

        {#if expandedNodes.has(`s:${schema.name}`)}
          <!-- Tables Group -->
          <div
            role="treeitem"
            aria-selected={selectedKey === `gt:${schema.name}`}
            aria-expanded={expandedNodes.has(`gt:${schema.name}`)}
            tabindex="-1"
            class="qf-nav-row qf-indent-1"
            onclick={() => {
              selectedKey = `gt:${schema.name}`;
              toggleNode(`gt:${schema.name}`);
            }}
            onkeydown={() => {}}
            oncontextmenu={(e) => openMenu(e, 'group_tables', schema.name)}
          >
            <Icon
              name={expandedNodes.has(`gt:${schema.name}`) ? 'chevron-down' : 'chevron-right'}
              size={12}
            />
            <Icon name="table" size={14} />
            <span class="qf-nav-label"
              >{t('schema.groupTables')} ({filteredTables(schema.name).length})</span
            >
          </div>

          {#if expandedNodes.has(`gt:${schema.name}`)}
            {#each filteredTables(schema.name) as tbl (tbl.name)}
              <div
                role="treeitem"
                aria-selected={selectedKey === `t:${schema.name}.${tbl.name}`}
                aria-expanded={expandedNodes.has(`t:${schema.name}.${tbl.name}`)}
                tabindex="-1"
                class="qf-nav-row qf-indent-2 {selectedKey === `t:${schema.name}.${tbl.name}`
                  ? 'is-selected'
                  : ''}"
                onclick={() => {
                  selectedKey = `t:${schema.name}.${tbl.name}`;
                  toggleNode(
                    `t:${schema.name}.${tbl.name}`,
                    () => void loadTableDetails(sessionId, schema.name, tbl.name),
                  );
                }}
                ondblclick={() =>
                  onOpenSqlQuery(
                    `SELECT * FROM \`${schema.name.replaceAll('`', '``')}\`.\`${tbl.name.replaceAll('`', '``')}\` LIMIT ${settings.query.default_row_limit};`,
                    tbl.name,
                  )}
                onmouseenter={(e) => startTableHover(tbl, e.clientX, e.clientY)}
                onmouseleave={clearTableHover}
                onkeydown={(e) => {
                  if (e.key === 'F2') onAlterTable(schema.name, tbl.name);
                  if (e.key === 'Delete') {
                    onReviewSql(schema.name, [
                      `DROP TABLE \`${schema.name.replaceAll('`', '``')}\`.\`${tbl.name.replaceAll('`', '``')}\``,
                    ]);
                  }
                }}
                oncontextmenu={(e) => openMenu(e, 'table', schema.name, tbl.name)}
              >
                <Icon
                  name={expandedNodes.has(`t:${schema.name}.${tbl.name}`)
                    ? 'chevron-down'
                    : 'chevron-right'}
                  size={12}
                />
                <Icon name="table" size={14} />
                <span class="qf-nav-label">{tbl.name}</span>
              </div>

              {#if expandedNodes.has(`t:${schema.name}.${tbl.name}`)}
                {#each getCachedColumns(sessionId, schema.name, tbl.name) as col (col.name)}
                  <div class="qf-nav-row qf-indent-3" role="treeitem" aria-selected="false">
                    <Icon name={iconForColKey(col.column_key)} size={12} />
                    <span class="qf-nav-label">{col.name}</span>
                    <span class="qf-nav-meta">{col.column_type}</span>
                  </div>
                {/each}
                {#each getCachedIndexes(sessionId, schema.name, tbl.name) as idx (idx.name)}
                  <div class="qf-nav-row qf-indent-3" role="treeitem" aria-selected="false">
                    <Icon name="index" size={12} />
                    <span class="qf-nav-label">{idx.name}</span>
                  </div>
                {/each}
                {#each getCachedForeignKeys(sessionId, schema.name, tbl.name) as fk (fk.name)}
                  <div class="qf-nav-row qf-indent-3" role="treeitem" aria-selected="false">
                    <Icon name="fk" size={12} />
                    <span class="qf-nav-label">{fk.name}</span>
                  </div>
                {/each}
                {#each getCachedTriggers(sessionId, schema.name).filter((tr) => tr.table_name === tbl.name) as tr (tr.name)}
                  <div class="qf-nav-row qf-indent-3" role="treeitem" aria-selected="false">
                    <Icon name="trigger" size={12} />
                    <span class="qf-nav-label">{tr.name}</span>
                  </div>
                {/each}
              {/if}
            {/each}
          {/if}

          <!-- Views Group -->
          <div
            role="treeitem"
            aria-selected={selectedKey === `gv:${schema.name}`}
            aria-expanded={expandedNodes.has(`gv:${schema.name}`)}
            tabindex="-1"
            class="qf-nav-row qf-indent-1"
            onclick={() => {
              selectedKey = `gv:${schema.name}`;
              toggleNode(`gv:${schema.name}`);
            }}
            onkeydown={() => {}}
            oncontextmenu={(e) => openMenu(e, 'group_views', schema.name)}
          >
            <Icon
              name={expandedNodes.has(`gv:${schema.name}`) ? 'chevron-down' : 'chevron-right'}
              size={12}
            />
            <Icon name="view" size={14} />
            <span class="qf-nav-label"
              >{t('schema.groupViews')} ({filteredViews(schema.name).length})</span
            >
          </div>
          {#if expandedNodes.has(`gv:${schema.name}`)}
            {#each filteredViews(schema.name) as v (v.name)}
              <div
                role="treeitem"
                aria-selected={selectedKey === `v:${schema.name}.${v.name}`}
                tabindex="-1"
                class="qf-nav-row qf-indent-2"
                onclick={() => (selectedKey = `v:${schema.name}.${v.name}`)}
                onkeydown={() => {}}
                oncontextmenu={(e) => openMenu(e, 'view', schema.name, v.name)}
              >
                <Icon name="view" size={14} />
                <span class="qf-nav-label">{v.name}</span>
              </div>
            {/each}
          {/if}

          <!-- Stored Procedures Group -->
          <div
            role="treeitem"
            aria-selected={selectedKey === `gp:${schema.name}`}
            aria-expanded={expandedNodes.has(`gp:${schema.name}`)}
            tabindex="-1"
            class="qf-nav-row qf-indent-1"
            onclick={() => {
              selectedKey = `gp:${schema.name}`;
              toggleNode(`gp:${schema.name}`);
            }}
            onkeydown={() => {}}
            oncontextmenu={(e) => openMenu(e, 'group_procedures', schema.name)}
          >
            <Icon
              name={expandedNodes.has(`gp:${schema.name}`) ? 'chevron-down' : 'chevron-right'}
              size={12}
            />
            <Icon name="procedure" size={14} />
            <span class="qf-nav-label"
              >{t('schema.groupProcedures')} ({filteredProcs(schema.name).length})</span
            >
          </div>
          {#if expandedNodes.has(`gp:${schema.name}`)}
            {#each filteredProcs(schema.name) as p (p.name)}
              <div
                role="treeitem"
                aria-selected={selectedKey === `p:${schema.name}.${p.name}`}
                tabindex="-1"
                class="qf-nav-row qf-indent-2"
                onclick={() => (selectedKey = `p:${schema.name}.${p.name}`)}
                onkeydown={() => {}}
                oncontextmenu={(e) => openMenu(e, 'procedure', schema.name, p.name)}
              >
                <Icon name="procedure" size={14} />
                <span class="qf-nav-label">{p.name}</span>
              </div>
            {/each}
          {/if}

          <!-- Functions Group -->
          <div
            role="treeitem"
            aria-selected={selectedKey === `gf:${schema.name}`}
            aria-expanded={expandedNodes.has(`gf:${schema.name}`)}
            tabindex="-1"
            class="qf-nav-row qf-indent-1"
            onclick={() => {
              selectedKey = `gf:${schema.name}`;
              toggleNode(`gf:${schema.name}`);
            }}
            onkeydown={() => {}}
            oncontextmenu={(e) => openMenu(e, 'group_functions', schema.name)}
          >
            <Icon
              name={expandedNodes.has(`gf:${schema.name}`) ? 'chevron-down' : 'chevron-right'}
              size={12}
            />
            <Icon name="function" size={14} />
            <span class="qf-nav-label"
              >{t('schema.groupFunctions')} ({filteredFuncs(schema.name).length})</span
            >
          </div>
          {#if expandedNodes.has(`gf:${schema.name}`)}
            {#each filteredFuncs(schema.name) as fn (fn.name)}
              <div
                role="treeitem"
                aria-selected={selectedKey === `f:${schema.name}.${fn.name}`}
                tabindex="-1"
                class="qf-nav-row qf-indent-2"
                onclick={() => (selectedKey = `f:${schema.name}.${fn.name}`)}
                onkeydown={() => {}}
                oncontextmenu={(e) => openMenu(e, 'function', schema.name, fn.name)}
              >
                <Icon name="function" size={14} />
                <span class="qf-nav-label">{fn.name}</span>
              </div>
            {/each}
          {/if}
        {/if}
      {/each}
    </div>
  </div>
{/if}

{#if hoverTable}
  <TableHoverCard
    table={hoverTable}
    columns={getCachedColumns(sessionId, hoverTable.schema, hoverTable.name)}
    loading={hoverLoading}
    x={hoverX}
    y={hoverY}
  />
{/if}

<ContextMenu
  bind:open={ctxOpen}
  x={ctxX}
  y={ctxY}
  items={ctxItems}
  onClose={() => (ctxOpen = false)}
/>

<style>
  .qf-nav {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .qf-nav-toolbar {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-3);
  }

  .qf-nav-sub {
    padding: 0 var(--qf-space-3) var(--qf-space-2);
    font-size: 11px;
  }

  .qf-nav-tree {
    flex: 1;
    overflow-y: auto;
    padding-bottom: var(--qf-space-4);
  }

  .qf-nav-row {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    height: var(--tree-row-h);
    padding: 0 var(--qf-space-3);
    cursor: pointer;
    white-space: nowrap;
  }

  .qf-nav-row:hover {
    background: var(--bg-hover);
  }

  .qf-nav-row.is-selected {
    background: var(--selection);
  }

  .qf-nav-row.is-default-schema .qf-nav-label {
    font-weight: 700;
  }

  .qf-indent-1 {
    padding-left: 18px;
  }

  .qf-indent-2 {
    padding-left: 32px;
  }

  .qf-indent-3 {
    padding-left: 48px;
  }

  .qf-nav-label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .qf-nav-meta {
    font-size: 10px;
    color: var(--fg-muted);
    font-family: var(--editor-font-family);
  }
</style>
