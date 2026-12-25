<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import { formatNumber, t } from '../i18n/index.svelte';
  import type { ColumnInfo } from '../ipc/bindings/ColumnInfo';
  import type { TableInfo } from '../ipc/bindings/TableInfo';

  interface Props {
    table: TableInfo;
    columns: readonly ColumnInfo[];
    loading: boolean;
    x: number;
    y: number;
  }

  let { table, columns, loading, x, y }: Props = $props();

  const visibleCols = $derived(columns.slice(0, 30));
  const extraCount = $derived(Math.max(0, columns.length - 30));
</script>

<div class="qf-hover-card" style:left="{x}px" style:top="{y}px" role="tooltip">
  <header class="qf-hc-head">
    <Icon name="table" size={14} />
    <strong>{table.schema}.{table.name}</strong>
    <span class="qf-hc-meta">
      {t('schema.hoverEngine')}: {table.engine ?? '-'} • {t('schema.hoverRows')}:
      {table.estimated_rows !== null ? formatNumber(Number(table.estimated_rows)) : '-'}
    </span>
  </header>

  {#if loading}
    <div class="qf-hc-loading">{t('common.loading')}</div>
  {:else}
    <table class="qf-hc-table">
      <tbody>
        {#each visibleCols as col (col.name)}
          <tr>
            <td class="qf-hc-key">
              {#if col.column_key === 'PRI'}
                <Icon name="pk" size={11} />
              {:else if col.column_key === 'UNI'}
                <Icon name="unique" size={11} />
              {:else if col.column_key === 'MUL'}
                <Icon name="fk" size={11} />
              {/if}
            </td>
            <td class="qf-hc-name">{col.name}</td>
            <td class="qf-hc-type">{col.column_type}</td>
            <td class="qf-hc-null">{col.nullable ? 'NULL' : 'NOT NULL'}</td>
            <td class="qf-hc-extra">{col.default_expr ?? col.extra}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if extraCount > 0}
      <div class="qf-hc-more">{t('schema.hoverMoreCols', { count: extraCount })}</div>
    {/if}
  {/if}
</div>

<style>
  .qf-hover-card {
    position: fixed;
    z-index: var(--qf-z-tooltip);
    min-width: 380px;
    max-width: 540px;
    max-height: 400px;
    overflow-y: auto;
    padding: var(--qf-space-3);
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border-strong);
    border-radius: var(--radius-panel);
    box-shadow: var(--qf-shadow-lg);
    font-size: 11px;
    pointer-events: none;
  }

  .qf-hc-head {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding-bottom: var(--qf-space-2);
    border-bottom: var(--qf-border-width) solid var(--border);
    margin-bottom: var(--qf-space-2);
  }

  .qf-hc-meta {
    margin-left: auto;
    color: var(--fg-muted);
  }

  .qf-hc-loading,
  .qf-hc-more {
    padding: var(--qf-space-2);
    color: var(--fg-muted);
  }

  .qf-hc-table {
    width: 100%;
    border-collapse: collapse;
  }

  .qf-hc-table td {
    padding: 2px 4px;
    border-bottom: var(--qf-border-width) solid var(--border);
  }

  .qf-hc-key {
    width: 16px;
    color: var(--accent);
  }

  .qf-hc-name {
    font-weight: 600;
  }

  .qf-hc-type {
    font-family: var(--editor-font-family);
    color: var(--syntax-keyword);
  }

  .qf-hc-null,
  .qf-hc-extra {
    color: var(--fg-muted);
  }
</style>
