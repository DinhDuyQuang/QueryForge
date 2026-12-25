<script lang="ts">
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { onDestroy } from 'svelte';
  import { Button, Dialog, Input, ProgressBar, pushToast } from '../components';
  import { t } from '../i18n/index.svelte';
  import type { ImportFormat } from '../ipc/bindings/ImportFormat';
  import type { ImportInsertMode } from '../ipc/bindings/ImportInsertMode';
  import type { ImportJobRequest } from '../ipc/bindings/ImportJobRequest';
  import type { ImportPreview } from '../ipc/bindings/ImportPreview';
  import type { ImportReport } from '../ipc/bindings/ImportReport';
  import type { TransferProgressEvent } from '../ipc/bindings/TransferProgressEvent';
  import { onTransferProgress, transferImport, transferPreviewImport } from '../ipc/transfer';
  import { getCachedTables } from '../schema/store.svelte';

  interface Props {
    open: boolean;
    sessionId: string;
    schemaName: string;
    initialTable?: string | null;
    onClose: () => void;
  }

  let { open = $bindable(), sessionId, schemaName, initialTable = null, onClose }: Props = $props();

  let step = $state<1 | 2 | 3>(1);
  let filePath = $state('');
  let format = $state<ImportFormat>('sql');
  let targetTable = $state('');
  let preview = $state<ImportPreview | null>(null);
  let insertMode = $state<ImportInsertMode>('insert');
  let stopOnError = $state(true);
  let disableFkChecks = $state(true);
  let disableUniqueChecks = $state(true);
  let singleTransaction = $state(false);
  let emptyAsNull = $state(false);
  let running = $state(false);
  let progress = $state<TransferProgressEvent | null>(null);
  let report = $state<ImportReport | null>(null);
  let unlisten: (() => void) | null = null;

  const availableTables = $derived(getCachedTables(sessionId, schemaName));

  $effect(() => {
    if (!open) return;
    step = 1;
    targetTable = initialTable ?? availableTables[0]?.name ?? '';
    preview = null;
    report = null;
    progress = null;
    running = false;
  });

  async function pickFile(): Promise<void> {
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: 'Data Files', extensions: ['sql', 'gz', 'csv', 'json', 'ndjson'] }],
    });
    if (!picked || typeof picked !== 'string') return;
    filePath = picked;
    try {
      const p = await transferPreviewImport(picked, null);
      preview = p;
      format = p.format;
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  async function runImport(): Promise<void> {
    if (!filePath) return;
    running = true;
    report = null;
    step = 3;
    if (!unlisten) {
      try {
        unlisten = await onTransferProgress((ev) => {
          if (ev.kind === 'import') progress = ev;
        });
      } catch {
        // non-Tauri env
      }
    }

    const req: ImportJobRequest = {
      session_id: sessionId,
      file_path: filePath,
      format,
      target_schema: schemaName,
      target_table: format === 'sql' ? null : targetTable || null,
      stop_on_error: stopOnError,
      disable_fk_checks: disableFkChecks,
      disable_unique_checks: disableUniqueChecks,
      single_transaction: singleTransaction,
      batch_rows: 1000,
      csv_delimiter: preview?.detected_delimiter || ',',
      csv_has_header: true,
      empty_as_null: emptyAsNull,
      trim_values: false,
      insert_mode: insertMode,
      mappings: [],
    };

    try {
      report = await transferImport(req);
      pushToast(t('transfer.importDone', { rows: Number(report.rows_imported) }), 'success');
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

<Dialog bind:open title={`${t('transfer.importTitle')} — ${schemaName}`} width="680px" {onClose}>
  {#if step === 1}
    <div class="qf-wiz-body">
      <div class="qf-wiz-row">
        <Input bind:value={filePath} placeholder="C:\path\to\data.sql / .csv / .json" />
        <Button variant="secondary" onclick={pickFile}>{t('transfer.browse')}</Button>
      </div>
      {#if preview}
        <p class="qf-meta">
          {t('transfer.detectedFormat')}: <strong>{preview.format.toUpperCase()}</strong>
          {#if preview.detected_delimiter}
            · Delimiter: <code>{preview.detected_delimiter}</code>{/if}
        </p>
        <div class="qf-prev-wrap">
          <table class="qf-prev-tbl">
            <thead>
              <tr>
                {#each preview.headers as h, hi (hi)}
                  <th>{h}</th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#each preview.sample_rows.slice(0, 12) as row, ri (ri)}
                <tr>
                  {#each row as cell, ci (ci)}
                    <td>{cell}</td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </div>
  {:else if step === 2}
    <div class="qf-wiz-body">
      {#if format !== 'sql'}
        <label class="qf-field">
          <span>{t('transfer.targetTable')}</span>
          <select class="qf-sel" bind:value={targetTable}>
            {#each availableTables as tbl (tbl.name)}
              <option value={tbl.name}>{tbl.name}</option>
            {/each}
          </select>
        </label>
        <label class="qf-field">
          <span>Insert Mode</span>
          <select class="qf-sel" bind:value={insertMode}>
            <option value="insert">INSERT</option>
            <option value="insert_ignore">INSERT IGNORE</option>
            <option value="replace">REPLACE</option>
            <option value="upsert">UPSERT (ON DUPLICATE KEY UPDATE)</option>
          </select>
        </label>
      {/if}
      <label><input type="checkbox" bind:checked={stopOnError} /> {t('editor.stopOnError')}</label>
      <label
        ><input type="checkbox" bind:checked={disableFkChecks} /> Disable FOREIGN_KEY_CHECKS (session
        only)</label
      >
      <label
        ><input type="checkbox" bind:checked={disableUniqueChecks} /> Disable UNIQUE_CHECKS (session only)</label
      >
      <label><input type="checkbox" bind:checked={singleTransaction} /> Single transaction</label>
      {#if format === 'csv'}
        <label><input type="checkbox" bind:checked={emptyAsNull} /> Empty string as NULL</label>
      {/if}
    </div>
  {:else}
    <div class="qf-wiz-body">
      {#if running}
        <ProgressBar
          value={progress?.percent ?? 5}
          label={progress?.current_object ?? t('transfer.running')}
        />
      {:else if report}
        <p>
          {t('transfer.importSummary', {
            rows: Number(report.rows_imported),
            failed: Number(report.rows_failed),
            ms: Number(report.duration_ms),
          })}
        </p>
        {#each report.errors.slice(0, 10) as err, ei (ei)}
          <p class="qf-err">{err}</p>
        {/each}
      {/if}
    </div>
  {/if}

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
    {#if step === 2}
      <Button variant="secondary" onclick={() => (step = 1)}>{t('common.back')}</Button>
    {/if}
    {#if step === 1}
      <Button variant="primary" disabled={!filePath} onclick={() => (step = 2)}>
        {t('common.next')}
      </Button>
    {:else if step === 2}
      <Button variant="primary" onclick={runImport}>{t('transfer.startImport')}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .qf-wiz-body {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    min-height: 220px;
  }

  .qf-wiz-row {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-meta {
    margin: 0;
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-prev-wrap {
    max-height: 180px;
    overflow: auto;
    border: var(--qf-border-width) solid var(--border);
  }

  .qf-prev-tbl {
    width: 100%;
    border-collapse: collapse;
    font-size: 11px;
  }

  .qf-prev-tbl th,
  .qf-prev-tbl td {
    padding: 3px 6px;
    border-bottom: var(--qf-border-width) solid var(--border);
    border-right: var(--qf-border-width) solid var(--border);
    white-space: nowrap;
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

  .qf-err {
    margin: 0;
    color: var(--danger);
    font-size: 11px;
  }
</style>
