<script lang="ts">
  import { Button, Dialog, Tabs, type TabItem } from '../components';
  import { formatNumber, t } from '../i18n/index.svelte';
  import { metaGetCreateDdl } from '../ipc/meta';
  import {
    getCachedRoutines,
    getCachedSchemas,
    getCachedTables,
    getCachedTriggers,
    getCachedViews,
    loadSchemaObjects,
  } from './store.svelte';

  interface Props {
    open: boolean;
    sessionId: string;
    schemaName: string;
    onClose: () => void;
  }

  let { open = $bindable(), sessionId, schemaName, onClose }: Props = $props();
  let activeTab = $state('info');
  let createDdl = $state('');

  const schemaInfo = $derived(
    getCachedSchemas(sessionId).find((s) => s.name === schemaName) ?? null,
  );
  const tables = $derived(getCachedTables(sessionId, schemaName));
  const views = $derived(getCachedViews(sessionId, schemaName));
  const routines = $derived(getCachedRoutines(sessionId, schemaName));
  const triggers = $derived(getCachedTriggers(sessionId, schemaName));

  const totalBytes = $derived(
    tables.reduce(
      (acc, tbl) => acc + Number(tbl.data_length ?? 0n) + Number(tbl.index_length ?? 0n),
      0,
    ),
  );

  const tabItems: TabItem[] = [
    { id: 'info', label: 'Info' },
    { id: 'tables', label: 'Tables' },
    { id: 'views', label: 'Views' },
    { id: 'routines', label: 'Routines' },
    { id: 'triggers', label: 'Triggers' },
    { id: 'ddl', label: 'DDL' },
  ];

  $effect(() => {
    if (open && sessionId && schemaName) {
      activeTab = 'info';
      void loadSchemaObjects(sessionId, schemaName);
      void metaGetCreateDdl(sessionId, 'schema', schemaName, schemaName)
        .then((d) => (createDdl = d))
        .catch(() => (createDdl = ''));
    }
  });
</script>

<Dialog bind:open title="{t('schema.ctxSchemaInspector')}: {schemaName}" width="720px" {onClose}>
  <div class="qf-insp">
    <Tabs items={tabItems} activeId={activeTab} onSelect={(id) => (activeTab = id)} />
    <div class="qf-insp-body">
      {#if activeTab === 'info'}
        <dl class="qf-kv">
          <dt>{t('schema.schemaName')}</dt>
          <dd>{schemaName}</dd>
          <dt>{t('schema.charset')}</dt>
          <dd>{schemaInfo?.charset ?? '-'}</dd>
          <dt>{t('schema.collation')}</dt>
          <dd>{schemaInfo?.collation ?? '-'}</dd>
          <dt>Tables / Views / Routines</dt>
          <dd>{tables.length} / {views.length} / {routines.length}</dd>
          <dt>Total Size (bytes)</dt>
          <dd>{formatNumber(totalBytes)}</dd>
        </dl>
      {:else if activeTab === 'tables'}
        <table class="qf-insp-table">
          <thead>
            <tr><th>Name</th><th>Engine</th><th>Est. Rows</th><th>Data (B)</th></tr>
          </thead>
          <tbody>
            {#each tables as tbl (tbl.name)}
              <tr>
                <td>{tbl.name}</td>
                <td>{tbl.engine ?? '-'}</td>
                <td
                  >{tbl.estimated_rows !== null
                    ? formatNumber(Number(tbl.estimated_rows))
                    : '-'}</td
                >
                <td>{tbl.data_length !== null ? formatNumber(Number(tbl.data_length)) : '-'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'views'}
        <table class="qf-insp-table">
          <thead><tr><th>Name</th><th>Security</th><th>Updatable</th></tr></thead>
          <tbody>
            {#each views as v (v.name)}
              <tr
                ><td>{v.name}</td><td>{v.security_type ?? '-'}</td><td
                  >{v.is_updatable ? 'YES' : 'NO'}</td
                ></tr
              >
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'routines'}
        <table class="qf-insp-table">
          <thead><tr><th>Name</th><th>Type</th><th>Returns</th><th>Deterministic</th></tr></thead>
          <tbody>
            {#each routines as r (r.name)}
              <tr
                ><td>{r.name}</td><td>{r.routine_type}</td><td>{r.data_type ?? '-'}</td><td
                  >{r.is_deterministic ? 'YES' : 'NO'}</td
                ></tr
              >
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'triggers'}
        <table class="qf-insp-table">
          <thead><tr><th>Name</th><th>Table</th><th>Timing</th><th>Event</th></tr></thead>
          <tbody>
            {#each triggers as tr (tr.name)}
              <tr
                ><td>{tr.name}</td><td>{tr.table_name}</td><td>{tr.timing}</td><td>{tr.event}</td
                ></tr
              >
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
    max-height: 360px;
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
