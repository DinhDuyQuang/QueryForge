<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, ConfirmDialog, EmptyState, IconButton, Input, pushToast } from '../components';
  import { t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import {
    historyClear,
    historyDelete,
    historyFacets,
    historyList,
    type QueryHistoryFacets,
    type QueryHistoryRecord,
  } from '../ipc/history';

  interface Props {
    canOpenInEditor?: boolean;
    onOpenInEditor?: (sql: string, title?: string) => void;
  }

  let { canOpenInEditor = false, onOpenInEditor }: Props = $props();

  let records = $state<QueryHistoryRecord[]>([]);
  let facets = $state<QueryHistoryFacets>({ connections: [], schemas: [] });
  let selectedConnection = $state('');
  let selectedSchema = $state('');
  let search = $state('');
  let loading = $state(false);
  let expandedId = $state<string | null>(null);
  let confirmClearOpen = $state(false);

  async function loadAll(): Promise<void> {
    loading = true;
    try {
      const [f, list] = await Promise.all([
        historyFacets(selectedConnection || null),
        historyList({
          connection_name: selectedConnection || null,
          schema_name: selectedSchema || null,
          search: search.trim() || null,
        }),
      ]);
      facets = f;
      if (selectedSchema && !f.schemas.includes(selectedSchema)) {
        selectedSchema = '';
      }
      records = list;
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadAll();
  });

  async function handleConnectionChange(ev: Event): Promise<void> {
    selectedConnection = (ev.currentTarget as HTMLSelectElement).value;
    selectedSchema = '';
    await loadAll();
  }

  async function handleSchemaChange(ev: Event): Promise<void> {
    selectedSchema = (ev.currentTarget as HTMLSelectElement).value;
    await loadAll();
  }

  async function handleCopySql(sql: string): Promise<void> {
    try {
      await navigator.clipboard?.writeText(sql);
      pushToast(t('history.copied'), 'success');
    } catch {
      pushToast(t('history.copyFailed'), 'error');
    }
  }

  async function handleDelete(id: string): Promise<void> {
    try {
      await historyDelete(id);
      await loadAll();
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  async function handleClearAll(): Promise<void> {
    confirmClearOpen = false;
    try {
      await historyClear();
      selectedConnection = '';
      selectedSchema = '';
      await loadAll();
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  function formatTimestamp(raw: string): string {
    const ms = Number(raw);
    if (!Number.isFinite(ms) || ms <= 0) return raw;
    return new Date(ms).toLocaleString();
  }

  function sqlPreview(sql: string): string {
    const single = sql.replace(/\s+/g, ' ').trim();
    return single.length > 140 ? `${single.slice(0, 137)}...` : single;
  }
</script>

<div class="qf-history-workspace">
  <header class="qf-history-header">
    <div class="qf-history-title-group">
      <Icon name="history" size={18} />
      <h1 class="qf-history-title">{t('history.title')}</h1>
      <span class="qf-history-count">{records.length}</span>
    </div>
    <div class="qf-history-header-actions">
      <Button variant="ghost" size="sm" icon="refresh" onclick={() => void loadAll()}>
        {t('history.refresh')}
      </Button>
      <Button
        variant="danger"
        size="sm"
        icon="trash"
        disabled={records.length === 0 && !selectedConnection && !selectedSchema && !search}
        onclick={() => (confirmClearOpen = true)}
      >
        {t('history.clearAll')}
      </Button>
    </div>
  </header>

  <div class="qf-history-filters">
    <label class="qf-history-filter-field">
      <span>{t('history.filterConnection')}</span>
      <select
        class="qf-history-select"
        aria-label={t('history.filterConnection')}
        value={selectedConnection}
        onchange={handleConnectionChange}
      >
        <option value="">{t('history.allConnections')}</option>
        {#each facets.connections as conn (conn)}
          <option value={conn}>{conn}</option>
        {/each}
      </select>
    </label>

    <label class="qf-history-filter-field">
      <span>{t('history.filterSchema')}</span>
      <select
        class="qf-history-select"
        aria-label={t('history.filterSchema')}
        value={selectedSchema}
        onchange={handleSchemaChange}
      >
        <option value="">{t('history.allSchemas')}</option>
        {#each facets.schemas as schema (schema)}
          <option value={schema}>{schema}</option>
        {/each}
      </select>
    </label>

    <div class="qf-history-search">
      <Input
        bind:value={search}
        placeholder={t('history.searchPlaceholder')}
        oninput={() => void loadAll()}
      />
    </div>
  </div>

  <div class="qf-history-body">
    {#if loading && records.length === 0}
      <p class="qf-history-loading">{t('common.loading')}</p>
    {:else if records.length === 0}
      <EmptyState
        icon="history"
        title={t('history.emptyTitle')}
        description={t('history.emptyDesc')}
      />
    {:else}
      <div class="qf-history-table-wrap">
        <table class="qf-history-table">
          <thead>
            <tr>
              <th>{t('history.colTime')}</th>
              <th>{t('history.colConnection')}</th>
              <th>{t('history.colSchema')}</th>
              <th>{t('history.colSql')}</th>
              <th>{t('history.colStatus')}</th>
              <th class="is-num">{t('history.colRows')}</th>
              <th class="is-num">{t('history.colDuration')}</th>
              <th class="is-actions">{t('history.colActions')}</th>
            </tr>
          </thead>
          <tbody>
            {#each records as rec (rec.id)}
              <tr
                class="qf-history-row is-{rec.status}"
                onclick={() => (expandedId = expandedId === rec.id ? null : rec.id)}
              >
                <td class="qf-col-time">{formatTimestamp(rec.executed_at)}</td>
                <td class="qf-col-conn">{rec.connection_name}</td>
                <td class="qf-col-schema">{rec.schema_name ?? '—'}</td>
                <td class="qf-col-sql" title={rec.sql_text}>{sqlPreview(rec.sql_text)}</td>
                <td class="qf-col-status">
                  <span class="qf-status-pill is-{rec.status}">{rec.status}</span>
                </td>
                <td class="is-num">{Number(rec.row_count)}</td>
                <td class="is-num">{Number(rec.duration_ms)} ms</td>
                <td
                  class="is-actions"
                  onclick={(e) => {
                    e.stopPropagation();
                  }}
                >
                  <div class="qf-row-actions">
                    <IconButton
                      icon="copy"
                      label={t('history.copySql')}
                      size={14}
                      onclick={() => void handleCopySql(rec.sql_text)}
                    />
                    {#if canOpenInEditor && onOpenInEditor}
                      <IconButton
                        icon="file-sql"
                        label={t('history.openInEditor')}
                        size={14}
                        onclick={() => onOpenInEditor(rec.sql_text, 'History Query')}
                      />
                    {/if}
                    <IconButton
                      icon="trash"
                      label={t('history.deleteEntry')}
                      size={14}
                      onclick={() => void handleDelete(rec.id)}
                    />
                  </div>
                </td>
              </tr>
              {#if expandedId === rec.id}
                <tr class="qf-history-detail-row">
                  <td colspan="8">
                    <pre class="qf-history-full-sql">{rec.sql_text}</pre>
                    {#if rec.error_message}
                      <p class="qf-history-err">{rec.error_message}</p>
                    {/if}
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </div>
</div>

<ConfirmDialog
  bind:open={confirmClearOpen}
  title={t('history.clearTitle')}
  message={t('history.clearConfirm')}
  confirmLabel={t('history.clearAll')}
  cancelLabel={t('common.cancel')}
  danger
  onConfirm={handleClearAll}
/>

<style>
  .qf-history-workspace {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    background-color: var(--bg-app);
    color: var(--fg-default);
    overflow: hidden;
  }

  .qf-history-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--qf-space-3) var(--qf-space-5);
    background-color: var(--bg-elevated);
    border-bottom: var(--qf-border-width) solid var(--border);
    flex-shrink: 0;
  }

  .qf-history-title-group {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-history-title {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }

  .qf-history-count {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background-color: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
    color: var(--fg-muted);
  }

  .qf-history-header-actions {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-history-filters {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--qf-space-3);
    padding: var(--qf-space-3) var(--qf-space-5);
    background-color: var(--bg-panel);
    border-bottom: var(--qf-border-width) solid var(--border);
    flex-shrink: 0;
  }

  .qf-history-filter-field {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-history-select {
    background-color: var(--bg-app);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    padding: 4px 8px;
    font-size: 12px;
    min-width: 150px;
  }

  .qf-history-search {
    flex: 1;
    min-width: 220px;
  }

  .qf-history-body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .qf-history-loading {
    margin: auto;
    color: var(--fg-muted);
    font-size: 13px;
  }

  .qf-history-table-wrap {
    flex: 1;
    overflow: auto;
  }

  .qf-history-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  .qf-history-table th,
  .qf-history-table td {
    padding: 6px 10px;
    border-bottom: var(--qf-border-width) solid var(--border);
    text-align: left;
    vertical-align: middle;
  }

  .qf-history-table th {
    position: sticky;
    top: 0;
    background-color: var(--bg-elevated);
    color: var(--fg-muted);
    font-size: 11px;
    font-weight: 600;
    z-index: 1;
  }

  .qf-history-table th.is-num,
  .qf-history-table td.is-num {
    text-align: right;
    white-space: nowrap;
  }

  .qf-history-table th.is-actions,
  .qf-history-table td.is-actions {
    text-align: right;
    white-space: nowrap;
  }

  .qf-history-row {
    cursor: pointer;
  }

  .qf-history-row:hover {
    background-color: var(--bg-hover);
  }

  .qf-col-time {
    white-space: nowrap;
    color: var(--fg-muted);
    font-size: 11px;
  }

  .qf-col-conn {
    white-space: nowrap;
    font-weight: 500;
  }

  .qf-col-schema {
    white-space: nowrap;
    color: var(--fg-muted);
  }

  .qf-col-sql {
    max-width: 420px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-mono, monospace);
  }

  .qf-status-pill {
    display: inline-block;
    padding: 1px 6px;
    border-radius: var(--radius-control);
    font-size: 11px;
    font-weight: 600;
    border: var(--qf-border-width) solid var(--border);
  }

  .qf-status-pill.is-success {
    color: var(--success);
    border-color: var(--success);
  }

  .qf-status-pill.is-failed {
    color: var(--danger);
    border-color: var(--danger);
  }

  .qf-status-pill.is-cancelled {
    color: var(--warning);
    border-color: var(--warning);
  }

  .qf-row-actions {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }

  .qf-history-detail-row td {
    background-color: var(--bg-panel);
    padding: var(--qf-space-3) var(--qf-space-4);
  }

  .qf-history-full-sql {
    margin: 0;
    padding: var(--qf-space-3);
    background-color: var(--bg-app);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 12px;
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 220px;
    overflow: auto;
  }

  .qf-history-err {
    margin: var(--qf-space-2) 0 0;
    color: var(--danger);
    font-size: 12px;
  }
</style>
