<script lang="ts">
  import { Button, Dialog, Tabs, type TabItem } from '../components';
  import { formatNumber, t } from '../i18n/index.svelte';
  import { metaGetCreateDdl } from '../ipc/meta';
  import {
    getCachedColumns,
    getCachedForeignKeys,
    getCachedIndexes,
    getCachedTables,
    getCachedTriggers,
    loadTableDetails,
  } from './store.svelte';

  interface Props {
    open: boolean;
    sessionId: string;
    schemaName: string;
    tableName: string;
    onClose: () => void;
  }

  let { open = $bindable(), sessionId, schemaName, tableName, onClose }: Props = $props();
  let activeTab = $state('info');
  let createDdl = $state('');

  const tableInfo = $derived(
    getCachedTables(sessionId, schemaName).find((tbl) => tbl.name === tableName) ?? null,
  );
  const columns = $derived(getCachedColumns(sessionId, schemaName, tableName));
  const indexes = $derived(getCachedIndexes(sessionId, schemaName, tableName));
  const fks = $derived(getCachedForeignKeys(sessionId, schemaName, tableName));
  const triggers = $derived(
    getCachedTriggers(sessionId, schemaName).filter((tr) => tr.table_name === tableName),
  );

  const tabItems: TabItem[] = [
    { id: 'info', label: 'Info' },
    { id: 'columns', label: 'Columns' },
    { id: 'indexes', label: 'Indexes' },
    { id: 'fks', label: 'Foreign Keys' },
    { id: 'triggers', label: 'Triggers' },
    { id: 'ddl', label: 'DDL' },
  ];

  $effect(() => {
    if (open && sessionId && schemaName && tableName) {
      activeTab = 'info';
      void loadTableDetails(sessionId, schemaName, tableName);
      void metaGetCreateDdl(sessionId, 'table', schemaName, tableName)
        .then((d) => (createDdl = d))
        .catch(() => (createDdl = ''));
    }
  });
</script>

<Dialog
  bind:open
  title="{t('schema.ctxTableInspector')}: {schemaName}.{tableName}"
  width="760px"
  {onClose}
>
  <div class="qf-insp">
    <Tabs items={tabItems} activeId={activeTab} onSelect={(id) => (activeTab = id)} />
    <div class="qf-insp-body">
      {#if activeTab === 'info'}
        <dl class="qf-kv">
          <dt>{t('schema.tableName')}</dt>
          <dd>{schemaName}.{tableName}</dd>
          <dt>Engine</dt>
          <dd>{tableInfo?.engine ?? '-'}</dd>
          <dt>Est. Rows</dt>
          <dd>
            {tableInfo?.estimated_rows !== null && tableInfo?.estimated_rows !== undefined
              ? formatNumber(Number(tableInfo.estimated_rows))
              : '-'}
          </dd>
          <dt>Data / Index Length</dt>
          <dd>
            {tableInfo?.data_length !== null && tableInfo?.data_length !== undefined
              ? formatNumber(Number(tableInfo.data_length))
              : '-'} B /
            {tableInfo?.index_length !== null && tableInfo?.index_length !== undefined
              ? formatNumber(Number(tableInfo.index_length))
              : '-'} B
          </dd>
          <dt>Collation</dt>
          <dd>{tableInfo?.collation ?? '-'}</dd>
          <dt>Comment</dt>
          <dd>{tableInfo?.comment ?? '-'}</dd>
        </dl>
      {:else if activeTab === 'columns'}
        <table class="qf-insp-table">
          <thead>
            <tr
              ><th>#</th><th>Name</th><th>Type</th><th>Null</th><th>Key</th><th>Default</th><th
                >Extra</th
              ></tr
            >
          </thead>
          <tbody>
            {#each columns as col (col.name)}
              <tr>
                <td>{col.ordinal_position}</td>
                <td><strong>{col.name}</strong></td>
                <td><code>{col.column_type}</code></td>
                <td>{col.nullable ? 'YES' : 'NO'}</td>
                <td>{col.column_key}</td>
                <td>{col.default_expr ?? ''}</td>
                <td>{col.extra}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'indexes'}
        <table class="qf-insp-table">
          <thead>
            <tr><th>Name</th><th>Type</th><th>Unique</th><th>Visible</th><th>Columns</th></tr>
          </thead>
          <tbody>
            {#each indexes as idx (idx.name)}
              <tr>
                <td><strong>{idx.name}</strong></td>
                <td>{idx.index_type}</td>
                <td>{idx.non_unique ? 'NO' : 'YES'}</td>
                <td>{idx.visible ? 'YES' : 'NO'}</td>
                <td>{idx.columns.map((c) => c.column).join(', ')}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'fks'}
        <table class="qf-insp-table">
          <thead>
            <tr
              ><th>Name</th><th>Columns</th><th>References</th><th>ON UPDATE</th><th>ON DELETE</th
              ></tr
            >
          </thead>
          <tbody>
            {#each fks as fk (fk.name)}
              <tr>
                <td><strong>{fk.name}</strong></td>
                <td>{fk.columns.join(', ')}</td>
                <td>{fk.ref_schema}.{fk.ref_table} ({fk.ref_columns.join(', ')})</td>
                <td>{fk.update_rule}</td>
                <td>{fk.delete_rule}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'triggers'}
        <table class="qf-insp-table">
          <thead><tr><th>Name</th><th>Timing</th><th>Event</th></tr></thead>
          <tbody>
            {#each triggers as tr (tr.name)}
              <tr><td>{tr.name}</td><td>{tr.timing}</td><td>{tr.event}</td></tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <pre class="qf-ddl-pre">{createDdl}</pre>
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <Button variant="primary" onclick={onClose}>{t('common.close')}</Button>
  {/snippet}
</Dialog>

<style>
  .qf-insp {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-insp-body {
    max-height: 380px;
    overflow: auto;
  }

  .qf-kv {
    display: grid;
    grid-template-columns: 180px 1fr;
    gap: var(--qf-space-2);
    margin: 0;
  }

  .qf-kv dt {
    color: var(--fg-muted);
    font-weight: 600;
  }

  .qf-kv dd {
    margin: 0;
  }

  .qf-insp-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  .qf-insp-table th,
  .qf-insp-table td {
    padding: var(--qf-space-2);
    border-bottom: var(--qf-border-width) solid var(--border);
    text-align: left;
  }

  .qf-ddl-pre {
    margin: 0;
    padding: var(--qf-space-3);
    background: var(--bg-app);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-family: var(--editor-font-family);
    font-size: 12px;
    white-space: pre-wrap;
  }
</style>
