<script lang="ts">
  import { save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import { Button, ContextMenu, pushToast, type ContextMenuItem } from '../components';
  import { getLocale, t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { CellEdit } from '../ipc/bindings/CellEdit';
  import type { CellValue } from '../ipc/bindings/CellValue';
  import type { QuickExportFormat } from '../ipc/bindings/QuickExportFormat';
  import type { ResultSetData } from '../ipc/bindings/ResultSetData';
  import type { SortSpec } from '../ipc/bindings/SortSpec';
  import type { SourceTableMeta } from '../ipc/bindings/SourceTableMeta';
  import {
    resultApplyEdits,
    resultCountTotal,
    resultDetectSource,
    resultFetchPage,
    resultGenerateEditSql,
    resultGetRows,
    resultQuickExport,
    resultSort,
  } from '../ipc/results';
  import { getAppSettings } from '../settings/store.svelte';
  import {
    formatCellText,
    formatLocaleNumber,
    formatRowsCounter,
    isNumericColumn,
    serializeRowsCsv,
    serializeRowsJson,
    serializeRowsMarkdown,
    serializeRowsSqlInsert,
    serializeRowsTsv,
  } from './formatters';
  import ValueEditorDialog from './ValueEditorDialog.svelte';

  interface Props {
    sessionId: string;
    tabId: string;
    resultSet: ResultSetData;
    originalSql: string;
    durationMs: number;
    fetchMs: number;
    onOrderByServer?: (newSql: string) => void;
    onPageFetched?: (nextRs: ResultSetData) => void;
  }

  let {
    sessionId,
    tabId,
    resultSet,
    originalSql,
    durationMs,
    fetchMs,
    onOrderByServer,
    onPageFetched,
  }: Props = $props();

  const ROW_H = 26;
  const OVERSCAN = 10;

  const settings = $derived(getAppSettings());
  const locale = $derived(getLocale());

  let containerEl: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let viewportH = $state(260);
  let showTypes = $state(true);

  let rows = $state<CellValue[][]>([]);
  let sourceMeta = $state<SourceTableMeta | null>(null);
  let sortSpecs = $state<SortSpec[]>([]);
  let colWidths = new SvelteMap<number, number>();
  let colOrder = $state<number[]>([]);

  // Pagination state
  let pageOffset = $state(0);
  let totalRowsCount = $state<number | null>(null);
  let countingTotal = $state(false);
  let pageInput = $state('1');
  let filterText = $state<string | null>(null);

  // Selection & inline editing state
  let activeRow = $state(0);
  let activeCol = $state(0);
  let selectedRows = new SvelteSet<number>();
  let editingCell = $state<{ row: number; col: number } | null>(null);
  let editDraft = $state('');

  // Pending edits keyed by `${row}:${col}`
  let pendingUpdates = new SvelteMap<string, { value: CellValue; useDefault: boolean }>();
  let insertedRows = $state<CellValue[][]>([]);
  let deletedRows = new SvelteSet<number>();

  // Context menu & Value Editor
  let menuOpen = $state(false);
  let menuX = $state(0);
  let menuY = $state(0);
  let headerMenuOpen = $state(false);
  let headerMenuX = $state(0);
  let headerMenuY = $state(0);
  let headerMenuColIdx = $state<number | null>(null);
  let valueEditorOpen = $state(false);

  const pageSize = $derived(resultSet.applied_limit ?? 0);
  const canPaginate = $derived(pageSize > 0 && /^\s*(select|with)\b/i.test(originalSql));
  const hasOrderBy = $derived(/\border\s+by\b/i.test(originalSql));
  const editable = $derived(Boolean(sourceMeta?.editable));
  const hasPendingEdits = $derived(
    pendingUpdates.size > 0 || insertedRows.length > 0 || deletedRows.size > 0,
  );

  // Initialize from resultSet prop
  $effect(() => {
    const rs = resultSet;
    rows = rs.rows;
    colOrder = rs.columns.map((_, i) => i);
    sortSpecs = [];
    pendingUpdates.clear();
    insertedRows = [];
    deletedRows.clear();
    filterText = null;
    activeRow = 0;
    activeCol = 0;
    selectedRows.clear();

    if (sessionId && originalSql) {
      void resultDetectSource(sessionId, rs.columns, originalSql)
        .then((m) => (sourceMeta = m))
        .catch(() => (sourceMeta = null));
    }

    if (pageSize > 0 && rs.rows.length < pageSize && pageOffset === 0) {
      totalRowsCount = rs.rows.length;
      countingTotal = false;
    } else if (
      pageSize > 0 &&
      sessionId &&
      originalSql &&
      pageOffset === 0 &&
      totalRowsCount === null
    ) {
      void runCountTotal();
    }
  });

  async function runCountTotal(): Promise<void> {
    if (!sessionId || !originalSql) return;
    countingTotal = true;
    try {
      const cnt = await resultCountTotal(sessionId, originalSql, settings.grid.count_timeout_s);
      totalRowsCount = cnt !== null ? Number(cnt) : null;
    } catch {
      totalRowsCount = null;
    } finally {
      countingTotal = false;
    }
  }

  const displayRows = $derived.by(() => {
    const all = [
      ...rows.map((r, idx) => ({ row: r, origIdx: idx, isNew: false })),
      ...insertedRows.map((r, idx) => ({ row: r, origIdx: rows.length + idx, isNew: true })),
    ];
    if (!filterText) return all;
    const needle = filterText.toLowerCase();
    return all.filter((item) =>
      item.row.some((c) => formatCellText(c).toLowerCase().includes(needle)),
    );
  });

  const totalDisplay = $derived(displayRows.length);
  const startVis = $derived(Math.max(0, Math.floor(scrollTop / ROW_H) - OVERSCAN));
  const endVis = $derived(
    Math.min(totalDisplay, Math.ceil((scrollTop + viewportH) / ROW_H) + OVERSCAN),
  );
  const visibleSlice = $derived(displayRows.slice(startVis, endVis));

  function getColWidth(colIdx: number): number {
    return colWidths.get(colIdx) ?? 150;
  }

  function autoFitColumn(colIdx: number): void {
    const col = resultSet.columns[colIdx];
    let maxLen = col ? col.name.length : 8;
    for (const r of rows.slice(0, 200)) {
      const c = r[colIdx];
      if (c) maxLen = Math.max(maxLen, formatCellText(c).length);
    }
    colWidths.set(colIdx, Math.min(420, Math.max(70, maxLen * 8 + 24)));
  }

  function startColResize(ev: MouseEvent, colIdx: number): void {
    ev.stopPropagation();
    const startX = ev.clientX;
    const startW = getColWidth(colIdx);
    const onMove = (me: MouseEvent): void => {
      colWidths.set(colIdx, Math.max(60, startW + (me.clientX - startX)));
    };
    const onUp = (): void => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }

  async function handleSortClick(colIdx: number, shiftKey: boolean): Promise<void> {
    const existingIdx = sortSpecs.findIndex((s) => s.column_index === colIdx);
    let next: SortSpec[];
    if (!shiftKey) {
      if (existingIdx < 0) {
        next = [{ column_index: colIdx, descending: false }];
      } else if (!sortSpecs[existingIdx]?.descending) {
        next = [{ column_index: colIdx, descending: true }];
      } else {
        next = [];
      }
    } else {
      next = [...sortSpecs];
      if (existingIdx < 0) {
        next.push({ column_index: colIdx, descending: false });
      } else if (!next[existingIdx]?.descending) {
        next[existingIdx] = { column_index: colIdx, descending: true };
      } else {
        next.splice(existingIdx, 1);
      }
    }
    sortSpecs = next;
    try {
      await resultSort(resultSet.result_id, next);
      const slice = await resultGetRows(resultSet.result_id, 0, Math.max(rows.length, 1000));
      rows = slice.rows;
    } catch {
      // Fallback if result_id isn't in store (unit test)
    }
  }

  function sortOnServer(): void {
    if (!onOrderByServer || sortSpecs.length === 0) return;
    const clauses = sortSpecs
      .map((s) => {
        const col = resultSet.columns[s.column_index];
        return col ? `\`${col.name.replaceAll('`', '``')}\` ${s.descending ? 'DESC' : 'ASC'}` : '';
      })
      .filter(Boolean);
    if (clauses.length === 0) return;
    const clean = originalSql.trim().replace(/;+$/, '');
    onOrderByServer(`SELECT * FROM (${clean}) AS \`qf_s\` ORDER BY ${clauses.join(', ')}`);
  }

  async function goToPage(pageOneBased: number): Promise<void> {
    if (!canPaginate || pageSize <= 0) return;
    const totalPages =
      totalRowsCount !== null ? Math.max(1, Math.ceil(totalRowsCount / pageSize)) : 999999;
    const clamped = Math.max(1, Math.min(pageOneBased, totalPages));
    const nextOffset = (clamped - 1) * pageSize;
    try {
      const rep = await resultFetchPage(sessionId, tabId, originalSql, nextOffset, pageSize);
      const rs = rep.statements[0]?.result_sets[0];
      if (rs) {
        pageOffset = nextOffset;
        pageInput = String(clamped);
        rows = rs.rows;
        onPageFetched?.(rs);
      }
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  function getCellDisplay(origRowIdx: number, colIdx: number, baseRow: CellValue[]): CellValue {
    const pending = pendingUpdates.get(`${origRowIdx}:${colIdx}`);
    if (pending) return pending.value;
    return baseRow[colIdx] ?? { t: 'Null' };
  }

  function beginInlineEdit(origRowIdx: number, colIdx: number, current: CellValue): void {
    if (!editable) return;
    editingCell = { row: origRowIdx, col: colIdx };
    editDraft = current.t === 'Null' ? '' : String(current.v);
  }

  function commitInlineEdit(
    origRowIdx: number,
    colIdx: number,
    nextVal: CellValue,
    useDefault = false,
  ): void {
    if (origRowIdx >= rows.length) {
      const insIdx = origRowIdx - rows.length;
      const target = insertedRows[insIdx];
      if (target) target[colIdx] = nextVal;
    } else {
      pendingUpdates.set(`${origRowIdx}:${colIdx}`, { value: nextVal, useDefault });
    }
    editingCell = null;
  }

  async function handleApplyEdits(): Promise<void> {
    if (!hasPendingEdits || !sessionId) return;
    const updates: CellEdit[] = [];
    for (const [k, v] of pendingUpdates) {
      const [rStr, cStr] = k.split(':');
      updates.push({
        row_index: Number(rStr),
        column_index: Number(cStr),
        value: v.value,
        use_default: v.useDefault,
      });
    }
    try {
      const stmts = await resultGenerateEditSql(resultSet.result_id, {
        updates,
        inserted_rows: insertedRows,
        deleted_rows: Array.from(deletedRows),
      });
      const count = await resultApplyEdits(sessionId, tabId, stmts);
      pushToast(t('results.appliedCount', { count }), 'success');
      pendingUpdates.clear();
      insertedRows = [];
      deletedRows.clear();
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  function revertEdits(): void {
    pendingUpdates.clear();
    insertedRows = [];
    deletedRows.clear();
    editingCell = null;
  }

  async function handleQuickExport(fmt: QuickExportFormat): Promise<void> {
    const ext = fmt === 'csv' ? 'csv' : fmt === 'json' ? 'json' : 'sql';
    const picked = await saveDialog({
      defaultPath: `result.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    if (!picked) return;
    try {
      const n = await resultQuickExport(
        resultSet.result_id,
        fmt,
        picked,
        sourceMeta?.table ?? null,
      );
      pushToast(t('results.exportedRows', { count: n }), 'success');
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  function copySelectedRows(withHeader: boolean): void {
    const activeRowItem = displayRows[activeRow];
    const targetRows =
      selectedRows.size > 0
        ? Array.from(selectedRows)
            .sort((a, b) => a - b)
            .map((idx) => displayRows[idx]?.row)
            .filter((r): r is CellValue[] => Boolean(r))
        : activeRowItem
          ? [activeRowItem.row]
          : [];
    if (targetRows.length === 0) return;
    void navigator.clipboard?.writeText(
      serializeRowsTsv(resultSet.columns, targetRows, withHeader),
    );
  }

  function handleKeydown(ev: KeyboardEvent): void {
    if (editingCell) {
      if (ev.key === 'Escape') editingCell = null;
      return;
    }
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'a') {
      ev.preventDefault();
      selectedRows.clear();
      for (let i = 0; i < totalDisplay; i++) selectedRows.add(i);
      return;
    }
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'c') {
      ev.preventDefault();
      copySelectedRows(ev.shiftKey);
      return;
    }
    if (ev.key === 'ArrowDown') {
      ev.preventDefault();
      activeRow = Math.min(totalDisplay - 1, activeRow + 1);
    } else if (ev.key === 'ArrowUp') {
      ev.preventDefault();
      activeRow = Math.max(0, activeRow - 1);
    } else if (ev.key === 'ArrowRight') {
      ev.preventDefault();
      activeCol = Math.min(colOrder.length - 1, activeCol + 1);
    } else if (ev.key === 'ArrowLeft') {
      ev.preventDefault();
      activeCol = Math.max(0, activeCol - 1);
    } else if (ev.key === 'PageDown') {
      ev.preventDefault();
      activeRow = Math.min(totalDisplay - 1, activeRow + 15);
    } else if (ev.key === 'PageUp') {
      ev.preventDefault();
      activeRow = Math.max(0, activeRow - 15);
    } else if (ev.key === 'Home') {
      ev.preventDefault();
      activeCol = 0;
    } else if (ev.key === 'End') {
      ev.preventDefault();
      activeCol = Math.max(0, colOrder.length - 1);
    } else if (ev.key === 'F2' && editable) {
      const item = displayRows[activeRow];
      const colIdx = colOrder[activeCol] ?? 0;
      if (item)
        beginInlineEdit(item.origIdx, colIdx, getCellDisplay(item.origIdx, colIdx, item.row));
    }
  }

  function buildCellMenu(): ContextMenuItem[] {
    const item = displayRows[activeRow];
    const colIdx = colOrder[activeCol] ?? 0;
    const col = resultSet.columns[colIdx];
    const curVal = item
      ? getCellDisplay(item.origIdx, colIdx, item.row)
      : ({ t: 'Null' } as CellValue);
    const selRowsList =
      selectedRows.size > 0
        ? Array.from(selectedRows)
            .map((i) => displayRows[i]?.row)
            .filter((r): r is CellValue[] => Boolean(r))
        : item
          ? [item.row]
          : [];

    return [
      {
        id: 'edit-val',
        label: t('results.editValue'),
        action: () => (valueEditorOpen = true),
      },
      {
        id: 'set-null',
        label: t('results.setNull'),
        disabled: !editable || Boolean(col && !col.is_nullable),
        action: () => item && commitInlineEdit(item.origIdx, colIdx, { t: 'Null' }),
      },
      {
        id: 'set-empty',
        label: t('results.setEmpty'),
        disabled: !editable,
        action: () => item && commitInlineEdit(item.origIdx, colIdx, { t: 'Text', v: '' }),
      },
      {
        id: 'set-default',
        label: t('results.setDefault'),
        disabled: !editable,
        action: () => item && commitInlineEdit(item.origIdx, colIdx, { t: 'Null' }, true),
      },
      { id: 'sep1', label: '', separator: true },
      {
        id: 'copy-cell',
        label: t('results.copyCell'),
        action: () =>
          void navigator.clipboard?.writeText(curVal.t === 'Null' ? '' : String(curVal.v)),
      },
      {
        id: 'copy-tsv',
        label: t('results.copyRowTsv'),
        action: () => copySelectedRows(false),
      },
      {
        id: 'copy-csv',
        label: t('results.copyCsv'),
        action: () =>
          void navigator.clipboard?.writeText(serializeRowsCsv(resultSet.columns, selRowsList)),
      },
      {
        id: 'copy-json',
        label: t('results.copyJson'),
        action: () =>
          void navigator.clipboard?.writeText(serializeRowsJson(resultSet.columns, selRowsList)),
      },
      {
        id: 'copy-md',
        label: t('results.copyMarkdown'),
        action: () =>
          void navigator.clipboard?.writeText(
            serializeRowsMarkdown(resultSet.columns, selRowsList),
          ),
      },
      {
        id: 'copy-insert',
        label: t('results.copySqlInsert'),
        action: () =>
          void navigator.clipboard?.writeText(
            serializeRowsSqlInsert(
              sourceMeta?.table || 'table_name',
              resultSet.columns,
              selRowsList,
            ),
          ),
      },
      { id: 'sep2', label: '', separator: true },
      {
        id: 'filter-val',
        label: filterText ? t('results.clearFilter') : t('results.filterByValue'),
        action: () => {
          filterText = filterText ? null : curVal.t === 'Null' ? 'NULL' : String(curVal.v);
        },
      },
      {
        id: 'add-row',
        label: t('results.addRow'),
        disabled: !editable,
        action: () => {
          insertedRows = [...insertedRows, resultSet.columns.map(() => ({ t: 'Null' }))];
        },
      },
      {
        id: 'dup-row',
        label: t('results.duplicateRow'),
        disabled: !editable || !item,
        action: () => {
          if (item) insertedRows = [...insertedRows, [...item.row]];
        },
      },
      {
        id: 'del-row',
        label: t('results.deleteRow'),
        disabled: !editable || !item,
        danger: true,
        action: () => {
          if (item && !item.isNew) deletedRows.add(item.origIdx);
        },
      },
    ];
  }

  function buildHeaderMenu(): ContextMenuItem[] {
    const col = headerMenuColIdx !== null ? resultSet.columns[headerMenuColIdx] : null;
    if (!col) return [];
    return [
      {
        id: 'copy-col-name',
        label: t('results.copyColumnName'),
        icon: 'copy',
        action: () => {
          void navigator.clipboard?.writeText(col.name);
          pushToast(t('results.columnNameCopied', { name: col.name }), 'success');
        },
      },
    ];
  }

  const currentPageNum = $derived(pageSize > 0 ? Math.floor(pageOffset / pageSize) + 1 : 1);
  const totalPagesNum = $derived(
    pageSize > 0 && totalRowsCount !== null
      ? Math.max(1, Math.ceil(totalRowsCount / pageSize))
      : null,
  );
  const activeColMeta = $derived(resultSet.columns[colOrder[activeCol] ?? 0] ?? null);
  const activeCellValue = $derived.by(() => {
    const item = displayRows[activeRow];
    const cIdx = colOrder[activeCol] ?? 0;
    return item ? getCellDisplay(item.origIdx, cIdx, item.row) : ({ t: 'Null' } as CellValue);
  });
</script>

<div class="qf-grid-root" tabindex="0" role="grid" onkeydown={handleKeydown}>
  <!-- Grid Top Info / Edit Bar -->
  <div class="qf-grid-topbar">
    <div class="qf-grid-badges">
      {#if editable}
        <span class="qf-badge is-edit">{t('results.editable')}</span>
      {:else}
        <span class="qf-badge is-ro" title={sourceMeta?.read_only_reason ?? ''}>
          {t('results.readOnly')}
        </span>
      {/if}
      {#if canPaginate && !hasOrderBy}
        <span class="qf-warn-text">{t('results.noOrderByWarn')}</span>
      {/if}
      {#if canPaginate && sortSpecs.length > 0}
        <span class="qf-warn-text">{t('results.clientSortNote')}</span>
        {#if onOrderByServer}
          <button type="button" class="qf-link-btn" onclick={sortOnServer}>
            {t('results.sortOnServer')}
          </button>
        {/if}
      {/if}
      {#if filterText}
        <button type="button" class="qf-link-btn" onclick={() => (filterText = null)}>
          {t('results.clearFilter')} ({filterText})
        </button>
      {/if}
    </div>

    <div class="qf-grid-actions">
      {#if hasPendingEdits}
        <Button variant="primary" size="sm" onclick={handleApplyEdits}>{t('results.apply')}</Button>
        <Button variant="ghost" size="sm" onclick={revertEdits}>{t('results.revert')}</Button>
      {/if}
      <button type="button" class="qf-mini-btn" onclick={() => (showTypes = !showTypes)}>
        {showTypes ? t('results.hideTypes') : t('results.showTypes')}
      </button>
      <button type="button" class="qf-mini-btn" onclick={() => void handleQuickExport('csv')}
        >CSV</button
      >
      <button type="button" class="qf-mini-btn" onclick={() => void handleQuickExport('json')}
        >JSON</button
      >
      <button type="button" class="qf-mini-btn" onclick={() => void handleQuickExport('sql_insert')}
        >SQL</button
      >
    </div>
  </div>

  <!-- Virtualized Scroll Viewport -->
  <div
    class="qf-grid-scroll"
    bind:this={containerEl}
    bind:clientHeight={viewportH}
    onscroll={(e) => (scrollTop = (e.currentTarget as HTMLDivElement).scrollTop)}
  >
    <div class="qf-grid-header" style:min-width="max-content">
      {#if settings.grid.show_row_numbers}
        <div class="qf-hcell qf-rownum-col">#</div>
      {/if}
      {#each colOrder as colIdx (colIdx)}
        {#if resultSet.columns[colIdx]}
          <div
            class="qf-hcell"
            role="columnheader"
            tabindex="0"
            style:width={`${getColWidth(colIdx)}px`}
            title={`${resultSet.columns[colIdx].schema}.${resultSet.columns[colIdx].org_table || resultSet.columns[colIdx].table}.${resultSet.columns[colIdx].name} (${resultSet.columns[colIdx].column_type}, ${resultSet.columns[colIdx].is_nullable ? 'NULL' : 'NOT NULL'})`}
            onclick={(e) => void handleSortClick(colIdx, e.shiftKey)}
            onkeydown={(e) => e.key === 'Enter' && void handleSortClick(colIdx, e.shiftKey)}
            oncontextmenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              menuOpen = false;
              headerMenuColIdx = colIdx;
              headerMenuX = e.clientX;
              headerMenuY = e.clientY;
              headerMenuOpen = true;
            }}
          >
            <div class="qf-hcell-name">
              {#if resultSet.columns[colIdx].is_primary_key}
                <Icon name="pk" size={11} />
              {/if}
              <span>{resultSet.columns[colIdx].name}</span>
              {#if sortSpecs.find((s) => s.column_index === colIdx)}
                <span class="qf-sort-arrow">
                  {sortSpecs.find((s) => s.column_index === colIdx)?.descending ? '▼' : '▲'}
                </span>
              {/if}
            </div>
            {#if showTypes}
              <div class="qf-hcell-type">{resultSet.columns[colIdx].column_type}</div>
            {/if}
            <button
              type="button"
              class="qf-col-resizer"
              aria-label="Resize column"
              onmousedown={(e) => startColResize(e, colIdx)}
              ondblclick={(e) => {
                e.stopPropagation();
                autoFitColumn(colIdx);
              }}
            ></button>
          </div>
        {/if}
      {/each}
    </div>

    <div class="qf-grid-spacer" style:height={`${totalDisplay * ROW_H}px`}>
      <div class="qf-grid-window" style:transform={`translateY(${startVis * ROW_H}px)`}>
        {#each visibleSlice as item, vIdx (item.origIdx)}
          <div
            class="qf-row {selectedRows.has(startVis + vIdx) ? 'is-selected' : ''} {deletedRows.has(
              item.origIdx,
            )
              ? 'is-deleted'
              : ''} {item.isNew ? 'is-new' : ''}"
            style:height={`${ROW_H}px`}
          >
            {#if settings.grid.show_row_numbers}
              <button
                type="button"
                class="qf-cell qf-rownum-col"
                onclick={(e) => {
                  const visRowIdx = startVis + vIdx;
                  if (!e.ctrlKey && !e.metaKey) selectedRows.clear();
                  selectedRows.add(visRowIdx);
                  activeRow = visRowIdx;
                }}
              >
                {pageOffset + startVis + vIdx + 1}
              </button>
            {/if}
            {#each colOrder as colIdx, cPos (colIdx)}
              {#if resultSet.columns[colIdx]}
                <div
                  class="qf-cell {activeRow === startVis + vIdx && activeCol === cPos
                    ? 'is-active'
                    : ''} {pendingUpdates.has(`${item.origIdx}:${colIdx}`)
                    ? 'is-dirty'
                    : ''} {isNumericColumn(resultSet.columns[colIdx]) ? 'is-num' : ''}"
                  role="gridcell"
                  tabindex="-1"
                  style:width={`${getColWidth(colIdx)}px`}
                  title={formatCellText(getCellDisplay(item.origIdx, colIdx, item.row))}
                  onclick={() => {
                    activeRow = startVis + vIdx;
                    activeCol = cPos;
                  }}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') {
                      beginInlineEdit(
                        item.origIdx,
                        colIdx,
                        getCellDisplay(item.origIdx, colIdx, item.row),
                      );
                    }
                  }}
                  ondblclick={() =>
                    beginInlineEdit(
                      item.origIdx,
                      colIdx,
                      getCellDisplay(item.origIdx, colIdx, item.row),
                    )}
                  oncontextmenu={(e) => {
                    e.preventDefault();
                    headerMenuOpen = false;
                    activeRow = startVis + vIdx;
                    activeCol = cPos;
                    menuX = e.clientX;
                    menuY = e.clientY;
                    menuOpen = true;
                  }}
                >
                  {#if editingCell?.row === item.origIdx && editingCell?.col === colIdx}
                    <input
                      class="qf-inline-input"
                      bind:value={editDraft}
                      onblur={() =>
                        commitInlineEdit(item.origIdx, colIdx, { t: 'Text', v: editDraft })}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') {
                          commitInlineEdit(item.origIdx, colIdx, { t: 'Text', v: editDraft });
                        } else if (e.key === 'Escape') {
                          editingCell = null;
                        }
                      }}
                    />
                  {:else if getCellDisplay(item.origIdx, colIdx, item.row).t === 'Null'}
                    <span class="qf-null-badge">{settings.grid.null_display}</span>
                  {:else}
                    <span class="qf-cell-text">
                      {formatCellText(getCellDisplay(item.origIdx, colIdx, item.row))}
                    </span>
                  {/if}
                </div>
              {/if}
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>

  <!-- Pagination & Info Footer -->
  <div class="qf-grid-footer">
    <span class="qf-footer-info">
      {#if canPaginate}
        {formatRowsCounter(rows.length, totalRowsCount, countingTotal, locale)}
        {#if totalRowsCount === null && !countingTotal}
          <button type="button" class="qf-link-btn" onclick={() => void runCountTotal()}>
            {t('results.countBtn')}
          </button>
        {/if}
        · {t('app.rowLimitLabel', { limit: pageSize })}
      {:else}
        {formatLocaleNumber(rows.length, locale)} rows
      {/if}
      · {durationMs} ms (fetch {fetchMs} ms)
    </span>

    {#if canPaginate}
      <div class="qf-pager">
        <button
          type="button"
          class="qf-mini-btn"
          disabled={currentPageNum <= 1}
          onclick={() => void goToPage(1)}>|&lt;</button
        >
        <button
          type="button"
          class="qf-mini-btn"
          disabled={currentPageNum <= 1}
          onclick={() => void goToPage(currentPageNum - 1)}>&lt;</button
        >
        <span class="qf-page-label">
          Page
          <input
            class="qf-page-input"
            bind:value={pageInput}
            onkeydown={(e) => e.key === 'Enter' && void goToPage(Number(pageInput))}
          />
          {#if totalPagesNum !== null}/ {formatLocaleNumber(totalPagesNum, locale)}{/if}
        </span>
        <button
          type="button"
          class="qf-mini-btn"
          disabled={totalPagesNum !== null && currentPageNum >= totalPagesNum}
          onclick={() => void goToPage(currentPageNum + 1)}>&gt;</button
        >
        <button
          type="button"
          class="qf-mini-btn"
          disabled={totalPagesNum === null || currentPageNum >= totalPagesNum}
          onclick={() => totalPagesNum && void goToPage(totalPagesNum)}>&gt;|</button
        >
      </div>
    {/if}
  </div>
</div>

<ContextMenu
  open={menuOpen}
  x={menuX}
  y={menuY}
  items={buildCellMenu()}
  onClose={() => (menuOpen = false)}
/>

<ContextMenu
  open={headerMenuOpen}
  x={headerMenuX}
  y={headerMenuY}
  items={buildHeaderMenu()}
  onClose={() => (headerMenuOpen = false)}
/>

<ValueEditorDialog
  bind:open={valueEditorOpen}
  column={activeColMeta}
  value={activeCellValue}
  {editable}
  onApply={(nextVal) => {
    const item = displayRows[activeRow];
    const cIdx = colOrder[activeCol] ?? 0;
    if (item) commitInlineEdit(item.origIdx, cIdx, nextVal);
  }}
  onClose={() => (valueEditorOpen = false)}
/>

<style>
  .qf-grid-root {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    outline: none;
  }

  .qf-grid-topbar,
  .qf-grid-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 3px var(--qf-space-3);
    background-color: var(--bg-elevated);
    border-bottom: var(--qf-border-width) solid var(--border);
    font-size: 11px;
    flex-shrink: 0;
    gap: var(--qf-space-2);
  }

  .qf-grid-footer {
    border-bottom: none;
    border-top: var(--qf-border-width) solid var(--border);
    color: var(--fg-muted);
  }

  .qf-grid-badges,
  .qf-grid-actions,
  .qf-pager {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-badge {
    padding: 1px 6px;
    border-radius: 3px;
    font-weight: 600;
    font-size: 10px;
  }

  .qf-badge.is-edit {
    background-color: var(--accent-soft);
    color: var(--accent);
  }

  .qf-badge.is-ro {
    background-color: var(--bg-panel);
    color: var(--fg-muted);
  }

  .qf-warn-text {
    color: var(--warning);
  }

  .qf-link-btn,
  .qf-mini-btn {
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-panel);
    color: var(--fg-default);
    padding: 1px 6px;
    border-radius: var(--radius-control);
    font-size: 11px;
    cursor: pointer;
  }

  .qf-link-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    text-decoration: underline;
  }

  .qf-grid-scroll {
    flex: 1;
    overflow: auto;
    position: relative;
    background-color: var(--bg-app);
  }

  .qf-grid-header {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    background-color: var(--bg-elevated);
    border-bottom: var(--qf-border-width) solid var(--border);
  }

  .qf-hcell {
    position: relative;
    flex-shrink: 0;
    padding: 4px 8px;
    border-right: var(--qf-border-width) solid var(--border);
    cursor: pointer;
    user-select: none;
    box-sizing: border-box;
  }

  .qf-hcell-name {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-default);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-hcell-type {
    font-size: 10px;
    color: var(--fg-subtle);
  }

  .qf-sort-arrow {
    margin-left: auto;
    font-size: 10px;
    color: var(--accent);
  }

  .qf-col-resizer {
    position: absolute;
    right: 0;
    top: 0;
    bottom: 0;
    width: 5px;
    padding: 0;
    border: none;
    background: transparent;
    cursor: col-resize;
  }

  .qf-grid-spacer {
    position: relative;
    min-width: max-content;
  }

  .qf-grid-window {
    position: absolute;
    top: 0;
    left: 0;
  }

  .qf-row {
    display: flex;
    border-bottom: var(--qf-border-width) solid var(--border);
  }

  .qf-row.is-selected {
    background-color: var(--accent-soft);
  }

  .qf-row.is-deleted {
    text-decoration: line-through;
    opacity: 0.55;
  }

  .qf-row.is-new {
    background-color: var(--bg-hover);
  }

  .qf-cell {
    flex-shrink: 0;
    padding: 0 8px;
    border-right: var(--qf-border-width) solid var(--border);
    display: flex;
    align-items: center;
    font-size: 12px;
    font-family: var(--font-mono, monospace);
    overflow: hidden;
    box-sizing: border-box;
  }

  .qf-cell.is-num {
    justify-content: flex-end;
  }

  .qf-cell.is-active {
    outline: 1px solid var(--accent);
    outline-offset: -1px;
  }

  .qf-cell.is-dirty {
    background-color: var(--warning-soft, var(--accent-soft));
  }

  .qf-cell-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-null-badge {
    font-size: 10px;
    font-style: italic;
    color: var(--fg-subtle);
  }

  .qf-rownum-col {
    width: 48px;
    flex-shrink: 0;
    justify-content: center;
    color: var(--fg-subtle);
    background-color: var(--bg-panel);
    border: none;
    border-right: var(--qf-border-width) solid var(--border);
    cursor: pointer;
  }

  .qf-inline-input {
    width: 100%;
    height: 22px;
    border: none;
    background: var(--bg-app);
    color: var(--fg-default);
    font-family: inherit;
    font-size: inherit;
    outline: none;
  }

  .qf-page-input {
    width: 42px;
    text-align: center;
    background: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 11px;
  }
</style>
