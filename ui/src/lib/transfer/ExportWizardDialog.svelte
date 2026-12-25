<script lang="ts">
  import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { onDestroy } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { Button, Dialog, Input, ProgressBar, pushToast } from '../components';
  import { t } from '../i18n/index.svelte';
  import type { ExportContentMode } from '../ipc/bindings/ExportContentMode';
  import type { ExportFormat } from '../ipc/bindings/ExportFormat';
  import type { ExportJobRequest } from '../ipc/bindings/ExportJobRequest';
  import type { ExportReport } from '../ipc/bindings/ExportReport';
  import type { TransferProgressEvent } from '../ipc/bindings/TransferProgressEvent';
  import { onTransferProgress, transferExport } from '../ipc/transfer';
  import { getCachedTables } from '../schema/store.svelte';

  interface Props {
    open: boolean;
    sessionId: string;
    schemaName: string;
    initialTables?: string[];
    onClose: () => void;
  }

  let { open = $bindable(), sessionId, schemaName, initialTables = [], onClose }: Props = $props();

  let step = $state<1 | 2 | 3 | 4>(1);
  let selectedTables = new SvelteSet<string>();
  let whereClause = $state('');
  let format = $state<ExportFormat>('sql');
  let contentMode = $state<ExportContentMode>('structure_and_data');
  let gzip = $state(false);
  let targetPath = $state('');
  let targetIsFolder = $state(false);

  let includeDrop = $state(true);
  let createSchema = $state(false);
  let includeViews = $state(true);
  let includeRoutines = $state(true);
  let includeTriggers = $state(true);
  let includeEvents = $state(true);
  let stripDefinerViews = $state(false);
  let stripDefinerRoutines = $state(false);
  let stripDefinerTriggers = $state(false);
  let stripDefinerEvents = $state(false);
  let csvDelimiter = $state(',');
  let csvBom = $state(false);
  let jsonPretty = $state(true);

  let running = $state(false);
  let progress = $state<TransferProgressEvent | null>(null);
  let report = $state<ExportReport | null>(null);
  let unlisten: (() => void) | null = null;

  const availableTables = $derived(getCachedTables(sessionId, schemaName));

  $effect(() => {
    if (!open) return;
    step = initialTables.length > 0 ? 2 : 1;
    selectedTables.clear();
    for (const tbl of initialTables) selectedTables.add(tbl);
    if (selectedTables.size === 0) {
      for (const tbl of availableTables) selectedTables.add(tbl.name);
    }
    whereClause = '';
    report = null;
    progress = null;
    running = false;
  });

  const cliPreview = $derived.by(() => {
    const parts = [`--schema=${schemaName}`, `--format=${format}`];
    if (selectedTables.size > 0 && selectedTables.size < availableTables.length) {
      parts.push(`--tables=${Array.from(selectedTables).join(',')}`);
    }
    if (gzip) parts.push('--gzip');
    if (format === 'sql') {
      if (!includeViews) parts.push('--no-views');
      if (includeRoutines) parts.push('--routines');
      if (includeTriggers) parts.push('--triggers');
      if (includeEvents) parts.push('--events');
      const s: string[] = [];
      if (stripDefinerViews) s.push('views');
      if (stripDefinerRoutines) s.push('procs');
      if (stripDefinerTriggers) s.push('triggers');
      if (stripDefinerEvents) s.push('events');
      if (s.length > 0) parts.push(`--strip-definer=${s.join(',')}`);
    }
    return parts.join(' ');
  });

  async function pickDestination(): Promise<void> {
    if (targetIsFolder) {
      const picked = await openDialog({ directory: true });
      if (picked && typeof picked === 'string') targetPath = picked;
    } else {
      const ext =
        format === 'sql'
          ? 'sql'
          : format === 'csv'
            ? 'csv'
            : format === 'ndjson'
              ? 'ndjson'
              : 'json';
      const fullExt = gzip ? `${ext}.gz` : ext;
      const picked = await saveDialog({
        defaultPath: `${schemaName}_${new Date().toISOString().slice(0, 10)}.${fullExt}`,
      });
      if (picked) targetPath = picked;
    }
  }

  async function runExport(): Promise<void> {
    if (!targetPath) {
      await pickDestination();
      if (!targetPath) return;
    }
    running = true;
    report = null;
    step = 4;
    if (!unlisten) {
      try {
        unlisten = await onTransferProgress((ev) => {
          if (ev.kind === 'export') progress = ev;
        });
      } catch {
        // non-Tauri env
      }
    }

    const req: ExportJobRequest = {
      session_id: sessionId,
      schema: schemaName,
      tables: Array.from(selectedTables),
      where_clause: whereClause.trim() || null,
      format,
      content_mode: contentMode,
      target: targetIsFolder
        ? { kind: 'folder', dir: targetPath, file_pattern: '{schema}_{table}' }
        : { kind: 'single_file', path: targetPath },
      gzip,
      sql_opts: {
        include_drop: includeDrop,
        create_schema: createSchema,
        insert_mode: 'INSERT',
        max_packet_bytes: 1024 * 1024,
        include_views: includeViews,
        include_routines: includeRoutines,
        include_triggers: includeTriggers,
        include_events: includeEvents,
        strip_definer_views: stripDefinerViews,
        strip_definer_routines: stripDefinerRoutines,
        strip_definer_triggers: stripDefinerTriggers,
        strip_definer_events: stripDefinerEvents,
      },
      csv_opts: {
        delimiter: csvDelimiter,
        quote_char: '"',
        include_header: true,
        line_ending: '\n',
        null_token: '',
        utf8_bom: csvBom,
      },
      json_opts: {
        pretty: jsonPretty,
        ndjson: format === 'ndjson',
        wrap_metadata: false,
      },
      continue_on_error: false,
    };

    try {
      report = await transferExport(req);
      pushToast(t('transfer.exportDone', { rows: Number(report.total_rows) }), 'success');
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      running = false;
    }
  }

  onDestroy(() => {
    unlisten?.();
  });
</script>

<Dialog bind:open title={`${t('transfer.exportTitle')} — ${schemaName}`} width="680px" {onClose}>
  <div class="qf-wiz-steps">
    <span class={step === 1 ? 'is-active' : ''}>1. {t('transfer.stepObjects')}</span>
    <span class={step === 2 ? 'is-active' : ''}>2. {t('transfer.stepOptions')}</span>
    <span class={step === 3 ? 'is-active' : ''}>3. {t('transfer.stepTarget')}</span>
    <span class={step === 4 ? 'is-active' : ''}>4. {t('transfer.stepRun')}</span>
  </div>

  {#if step === 1}
    <div class="qf-wiz-body">
      <div class="qf-wiz-row">
        <Button
          size="sm"
          variant="ghost"
          onclick={() => {
            selectedTables.clear();
            for (const tbl of availableTables) selectedTables.add(tbl.name);
          }}
        >
          {t('transfer.selectAll')}
        </Button>
        <Button size="sm" variant="ghost" onclick={() => selectedTables.clear()}>
          {t('transfer.selectNone')}
        </Button>
      </div>
      <div class="qf-tbl-checklist">
        {#each availableTables as tbl (tbl.name)}
          <label class="qf-chk-item">
            <input
              type="checkbox"
              checked={selectedTables.has(tbl.name)}
              onchange={(e) => {
                if ((e.currentTarget as HTMLInputElement).checked) selectedTables.add(tbl.name);
                else selectedTables.delete(tbl.name);
              }}
            />
            <span>{tbl.name}</span>
          </label>
        {/each}
      </div>
      {#if selectedTables.size === 1}
        <label class="qf-field">
          <span>WHERE (optional)</span>
          <Input bind:value={whereClause} placeholder="id > 0" />
        </label>
      {/if}
    </div>
  {:else if step === 2}
    <div class="qf-wiz-body">
      <div class="qf-wiz-row">
        <label class="qf-field">
          <span>{t('transfer.format')}</span>
          <select class="qf-sel" bind:value={format}>
            <option value="sql">SQL Dump (.sql)</option>
            <option value="csv">CSV (.csv)</option>
            <option value="json">JSON (.json)</option>
            <option value="ndjson">NDJSON (.ndjson)</option>
          </select>
        </label>
        {#if format === 'sql'}
          <label class="qf-field">
            <span>{t('transfer.content')}</span>
            <select class="qf-sel" bind:value={contentMode}>
              <option value="structure_and_data">Structure + Data</option>
              <option value="structure_only">Structure Only</option>
              <option value="data_only">Data Only</option>
            </select>
          </label>
        {/if}
      </div>

      {#if format === 'sql'}
        <div class="qf-opt-grid">
          <label><input type="checkbox" bind:checked={includeDrop} /> DROP IF EXISTS</label>
          <label><input type="checkbox" bind:checked={createSchema} /> CREATE SCHEMA</label>
          <label><input type="checkbox" bind:checked={includeViews} /> Export Views</label>
          <label
            ><input type="checkbox" bind:checked={stripDefinerViews} /> Strip DEFINER (Views)</label
          >
          <label><input type="checkbox" bind:checked={includeRoutines} /> Export Routines</label>
          <label
            ><input type="checkbox" bind:checked={stripDefinerRoutines} /> Strip DEFINER (Routines)</label
          >
          <label><input type="checkbox" bind:checked={includeTriggers} /> Export Triggers</label>
          <label
            ><input type="checkbox" bind:checked={stripDefinerTriggers} /> Strip DEFINER (Triggers)</label
          >
          <label><input type="checkbox" bind:checked={includeEvents} /> Export Events</label>
          <label
            ><input type="checkbox" bind:checked={stripDefinerEvents} /> Strip DEFINER (Events)</label
          >
        </div>
      {:else if format === 'csv'}
        <div class="qf-wiz-row">
          <label class="qf-field">
            <span>Delimiter</span>
            <select class="qf-sel" bind:value={csvDelimiter}>
              <option value=",">Comma (,)</option>
              <option value=";">Semicolon (;)</option>
              <option value="\t">Tab (\t)</option>
              <option value="|">Pipe (|)</option>
            </select>
          </label>
          <label><input type="checkbox" bind:checked={csvBom} /> UTF-8 BOM (Excel)</label>
        </div>
      {:else}
        <label><input type="checkbox" bind:checked={jsonPretty} /> Pretty print</label>
      {/if}

      <pre class="qf-cli-preview">{cliPreview}</pre>
    </div>
  {:else if step === 3}
    <div class="qf-wiz-body">
      {#if format !== 'sql'}
        <label
          ><input type="checkbox" bind:checked={targetIsFolder} />
          {t('transfer.oneFilePerTable')}</label
        >
      {/if}
      <label><input type="checkbox" bind:checked={gzip} /> Compress (.gz)</label>
      <div class="qf-wiz-row">
        <Input bind:value={targetPath} placeholder="C:\path\to\export.sql" />
        <Button variant="secondary" onclick={pickDestination}>{t('transfer.browse')}</Button>
      </div>
    </div>
  {:else}
    <div class="qf-wiz-body">
      {#if running}
        <ProgressBar
          value={progress?.percent ?? 5}
          label={progress?.current_object ?? t('transfer.running')}
        />
      {:else if report}
        <p class="qf-summary">
          {t('transfer.exportSummary', {
            rows: Number(report.total_rows),
            bytes: Number(report.total_bytes),
            ms: Number(report.duration_ms),
          })}
        </p>
        {#each report.warnings as w, wi (wi)}
          <p class="qf-warn">{w}</p>
        {/each}
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
    {#if step > 1 && step < 4}
      <Button variant="secondary" onclick={() => (step = (step - 1) as 1 | 2 | 3)}>
        {t('common.back')}
      </Button>
    {/if}
    {#if step < 3}
      <Button variant="primary" onclick={() => (step = (step + 1) as 2 | 3)}>
        {t('common.next')}
      </Button>
    {:else if step === 3}
      <Button variant="primary" onclick={runExport}>{t('transfer.startExport')}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .qf-wiz-steps {
    display: flex;
    gap: var(--qf-space-4);
    margin-bottom: var(--qf-space-3);
    font-size: 12px;
    color: var(--fg-muted);
    border-bottom: var(--qf-border-width) solid var(--border);
    padding-bottom: var(--qf-space-2);
  }

  .qf-wiz-steps span.is-active {
    color: var(--accent);
    font-weight: 600;
  }

  .qf-wiz-body {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    min-height: 220px;
  }

  .qf-wiz-row {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
  }

  .qf-tbl-checklist {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
    gap: 4px;
    max-height: 180px;
    overflow-y: auto;
    padding: var(--qf-space-2);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
  }

  .qf-chk-item {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }

  .qf-opt-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    font-size: 12px;
  }

  .qf-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
  }

  .qf-sel {
    background-color: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    padding: 4px 8px;
  }

  .qf-cli-preview {
    margin: 0;
    padding: var(--qf-space-2);
    background-color: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 11px;
    overflow-x: auto;
  }

  .qf-summary {
    font-size: 13px;
  }

  .qf-warn {
    color: var(--warning);
    font-size: 12px;
  }
</style>
