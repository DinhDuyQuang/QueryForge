<script lang="ts">
  import { save } from '@tauri-apps/plugin-dialog';
  import { SvelteSet } from 'svelte/reactivity';
  import {
    Button,
    Checkbox,
    EmptyState,
    Input,
    NumberInput,
    Select,
    Wizard,
    pushToast,
    type WizardStep,
  } from '../components';
  import { getSessions } from '../connections/store.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { DiffItem } from '../ipc/bindings/DiffItem';
  import type { SchemaCompareReport } from '../ipc/bindings/SchemaCompareReport';
  import type { SchemaScriptPlan } from '../ipc/bindings/SchemaScriptPlan';
  import type { SchemaTransferReport } from '../ipc/bindings/SchemaTransferReport';
  import type { SchemaTransferRequest } from '../ipc/bindings/SchemaTransferRequest';
  import { normalizeAppError } from '../ipc/client';
  import { writeSqlFile } from '../ipc/editor';
  import { metaListSchemas } from '../ipc/meta';
  import {
    schemaTransferCompare,
    schemaTransferExecute,
    schemaTransferPreviewScript,
    schemaTransferVerify,
  } from '../ipc/schema-transfer';

  const sessions = $derived(getSessions());

  let stepIdx = $state(0);
  let sourceSessionId = $state('');
  let sourceSchemas = $state<string[]>([]);
  let sourceSchema = $state('');

  let targetSessionId = $state('');
  let targetSchemas = $state<string[]>([]);
  let targetSchema = $state('');

  let comparing = $state(false);
  let compareReport = $state<SchemaCompareReport | null>(null);
  let activeDiffItem = $state<DiffItem | null>(null);

  let selectedKeys = $state<string[]>([]);
  let includeData = $state(true);
  let tableDiffStrategy = $state<'alter_in_place' | 'drop_and_create'>('alter_in_place');
  let stripDefiner = $state(true);
  let disableFkChecks = $state(true);
  let truncateBeforeCopy = $state(false);
  let batchSize = $state(500);
  let stopOnError = $state(true);
  let dropTargetOnly = $state(false);

  let scriptPlan = $state<SchemaScriptPlan | null>(null);
  let executing = $state(false);
  let transferReport = $state<SchemaTransferReport | null>(null);
  let verifyResult = $state<[number, boolean] | null>(null);

  const steps: WizardStep[] = [
    { id: 'source', title: t('schemaTransfer.stepSource') },
    { id: 'target', title: t('schemaTransfer.stepTarget') },
    { id: 'compare', title: t('schemaTransfer.stepCompare') },
    { id: 'select', title: t('schemaTransfer.stepSelect') },
    { id: 'options', title: t('schemaTransfer.stepOptions') },
    { id: 'script', title: t('schemaTransfer.stepScript') },
    { id: 'run', title: t('schemaTransfer.stepExecute') },
    { id: 'report', title: t('schemaTransfer.stepReport') },
  ];

  function itemKey(item: { kind: string; name: string }): string {
    return `${item.kind}:${item.name}`;
  }

  $effect(() => {
    if (!sourceSessionId && sessions.length > 0) {
      sourceSessionId = sessions[0]?.session_id ?? '';
      targetSessionId = sessions[Math.min(1, sessions.length - 1)]?.session_id ?? sourceSessionId;
    }
  });

  async function loadSourceSchemas(sid: string): Promise<void> {
    sourceSessionId = sid;
    if (!sid) return;
    const list = await metaListSchemas(sid, false).catch(() => []);
    sourceSchemas = list.map((s) => s.name);
    if (!sourceSchemas.includes(sourceSchema)) {
      sourceSchema = sourceSchemas[0] ?? '';
    }
  }

  async function loadTargetSchemas(sid: string): Promise<void> {
    targetSessionId = sid;
    if (!sid) return;
    const list = await metaListSchemas(sid, false).catch(() => []);
    targetSchemas = list.map((s) => s.name);
    if (!targetSchema && sourceSchema) {
      targetSchema = sourceSchema;
    }
  }

  $effect(() => {
    if (sourceSessionId) void loadSourceSchemas(sourceSessionId);
  });

  $effect(() => {
    if (targetSessionId) void loadTargetSchemas(targetSessionId);
  });

  function buildRequest(): SchemaTransferRequest {
    const selSet = new SvelteSet(selectedKeys);
    const selected_objects = (compareReport?.items ?? [])
      .filter((i) => selSet.has(itemKey(i)))
      .map((i) => ({ kind: i.kind, name: i.name }));
    return {
      source_session_id: sourceSessionId,
      source_schema: sourceSchema,
      target_session_id: targetSessionId,
      target_schema: targetSchema.trim(),
      selected_objects,
      options: {
        include_data: includeData,
        table_diff_strategy: tableDiffStrategy,
        strip_definer: stripDefiner,
        disable_fk_checks: disableFkChecks,
        truncate_target_before_copy: truncateBeforeCopy,
        batch_size: batchSize,
        stop_on_error: stopOnError,
        drop_target_only: dropTargetOnly,
      },
    };
  }

  async function runCompare(): Promise<void> {
    if (!sourceSessionId || !sourceSchema || !targetSessionId || !targetSchema.trim()) return;
    comparing = true;
    try {
      const rep = await schemaTransferCompare({
        source_session_id: sourceSessionId,
        source_schema: sourceSchema,
        target_session_id: targetSessionId,
        target_schema: targetSchema.trim(),
        strip_definer: stripDefiner,
      });
      compareReport = rep;
      activeDiffItem = rep.items[0] ?? null;
      selectedKeys = rep.items
        .filter((i) => i.status === 'source_only' || i.status === 'different')
        .map(itemKey);
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      comparing = false;
    }
  }

  async function runPreviewScript(): Promise<void> {
    try {
      scriptPlan = await schemaTransferPreviewScript(buildRequest());
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  async function runExecute(): Promise<void> {
    executing = true;
    transferReport = null;
    verifyResult = null;
    try {
      transferReport = await schemaTransferExecute(buildRequest());
      stepIdx = 7;
      if (transferReport.success) {
        pushToast(t('schemaTransfer.doneSuccess'), 'success');
      } else {
        pushToast(t('schemaTransfer.doneWithErrors'), 'warning');
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      executing = false;
    }
  }

  async function runVerify(): Promise<void> {
    if (!transferReport) return;
    try {
      const tables = transferReport.table_stats.map((ts) => ts.table);
      verifyResult = await schemaTransferVerify(
        {
          source_session_id: sourceSessionId,
          source_schema: sourceSchema,
          target_session_id: targetSessionId,
          target_schema: targetSchema.trim(),
          strip_definer: stripDefiner,
        },
        tables,
      );
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  async function saveScriptToFile(): Promise<void> {
    if (!scriptPlan) return;
    const path = await save({
      defaultPath: `${sourceSchema}_to_${targetSchema}.sql`,
      filters: [{ name: 'SQL', extensions: ['sql'] }],
    });
    if (!path) return;
    await writeSqlFile(path, scriptPlan.statements.join(';\n\n') + ';');
    pushToast(t('schemaTransfer.scriptSaved'), 'success');
  }
  $effect(() => {
    if (stepIdx === 2 && !compareReport) void runCompare();
    if (stepIdx === 5) void runPreviewScript();
  });
</script>

<div class="qf-st-ws">
  {#if sessions.length === 0}
    <EmptyState
      icon="transfer"
      title={t('schemaTransfer.noSessionTitle')}
      description={t('schemaTransfer.noSessionDesc')}
    />
  {:else}
    <Wizard {steps} bind:currentStep={stepIdx} onFinish={() => void runExecute()}>
      {#snippet stepContent()}
        {#if stepIdx === 0}
          <div class="qf-st-form">
            <label class="qf-st-field">
              <span>{t('schemaTransfer.sourceConn')}</span>
              <Select
                value={sourceSessionId}
                options={sessions.map((s) => ({
                  value: s.session_id,
                  label: `${s.name} (${s.host}:${s.port})`,
                }))}
                onchange={(v) => void loadSourceSchemas(v)}
              />
            </label>
            <label class="qf-st-field">
              <span>{t('schemaTransfer.sourceSchema')}</span>
              <Select
                bind:value={sourceSchema}
                options={sourceSchemas.map((s) => ({ value: s, label: s }))}
              />
            </label>
          </div>
        {:else if stepIdx === 1}
          <div class="qf-st-form">
            <label class="qf-st-field">
              <span>{t('schemaTransfer.targetConn')}</span>
              <Select
                value={targetSessionId}
                options={sessions.map((s) => ({
                  value: s.session_id,
                  label: `${s.name} (${s.host}:${s.port})`,
                }))}
                onchange={(v) => void loadTargetSchemas(v)}
              />
            </label>
            <label class="qf-st-field">
              <span>{t('schemaTransfer.targetSchema')}</span>
              <Input bind:value={targetSchema} placeholder="target_schema" />
              {#if targetSchemas.length > 0}
                <div class="qf-st-chips">
                  {#each targetSchemas as ts (ts)}
                    <Button
                      variant="ghost"
                      size="sm"
                      onclick={() => {
                        targetSchema = ts;
                      }}
                    >
                      {ts}
                    </Button>
                  {/each}
                </div>
              {/if}
            </label>
          </div>
        {:else if stepIdx === 2}
          <div class="qf-st-compare">
            <div class="qf-st-bar">
              <Button
                variant="secondary"
                size="sm"
                loading={comparing}
                onclick={() => void runCompare()}
              >
                {t('schemaTransfer.recompare')}
              </Button>
              {#if compareReport}
                <span class="qf-muted">
                  {compareReport.items.length}
                  {t('schemaTransfer.objectsCompared')}
                </span>
              {/if}
            </div>
            {#if compareReport}
              <div class="qf-st-diff-grid">
                <ul class="qf-st-diff-list">
                  {#each compareReport.items as item (itemKey(item))}
                    <li>
                      <button
                        type="button"
                        class={`qf-diff-row status-${item.status} ${activeDiffItem && itemKey(activeDiffItem) === itemKey(item) ? 'is-active' : ''}`}
                        onclick={() => (activeDiffItem = item)}
                      >
                        <span class="qf-diff-kind">{item.kind}</span>
                        <span class="qf-diff-name">{item.name}</span>
                        <span class="qf-diff-status">{item.status}</span>
                      </button>
                    </li>
                  {/each}
                </ul>
                {#if activeDiffItem}
                  <div class="qf-st-side">
                    <div>
                      <h5>Source DDL</h5>
                      <pre>{activeDiffItem.source_ddl ?? '—'}</pre>
                    </div>
                    <div>
                      <h5>Target DDL</h5>
                      <pre>{activeDiffItem.target_ddl ?? '—'}</pre>
                    </div>
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {:else if stepIdx === 3}
          <div class="qf-st-select">
            {#if compareReport}
              {#each compareReport.items as item (itemKey(item))}
                <Checkbox
                  checked={selectedKeys.includes(itemKey(item))}
                  label={`[${item.kind}] ${item.name} (${item.status})`}
                  onchange={(c) => {
                    const k = itemKey(item);
                    if (c) selectedKeys = [...selectedKeys, k];
                    else selectedKeys = selectedKeys.filter((x) => x !== k);
                  }}
                />
              {/each}
            {/if}
          </div>
        {:else if stepIdx === 4}
          <div class="qf-st-form">
            <Checkbox bind:checked={includeData} label={t('schemaTransfer.optIncludeData')} />
            <label class="qf-st-field">
              <span>{t('schemaTransfer.optDiffStrategy')}</span>
              <Select
                bind:value={tableDiffStrategy}
                options={[
                  { value: 'alter_in_place', label: t('schemaTransfer.strategyKeepData') },
                  { value: 'drop_and_create', label: t('schemaTransfer.strategyDropCreate') },
                ]}
              />
            </label>
            {#if tableDiffStrategy === 'drop_and_create'}
              <div class="qf-st-danger">
                <Icon name="warning" size={14} />
                <span>{t('schemaTransfer.dropCreateWarn')}</span>
              </div>
            {/if}
            <Checkbox bind:checked={stripDefiner} label={t('schemaTransfer.optStripDefiner')} />
            <Checkbox bind:checked={disableFkChecks} label={t('schemaTransfer.optDisableFk')} />
            <Checkbox bind:checked={truncateBeforeCopy} label={t('schemaTransfer.optTruncate')} />
            <Checkbox bind:checked={stopOnError} label={t('schemaTransfer.optStopOnError')} />
            <label class="qf-st-field">
              <span>{t('schemaTransfer.optBatchSize')}</span>
              <NumberInput bind:value={batchSize} min={50} max={5000} />
            </label>
          </div>
        {:else if stepIdx === 5}
          <div class="qf-st-script">
            <div class="qf-st-bar">
              <Button variant="secondary" size="sm" onclick={() => void saveScriptToFile()}>
                {t('schemaTransfer.saveSql')}
              </Button>
              {#if scriptPlan && scriptPlan.dangerous_count > 0}
                <span class="qf-st-danger-txt">
                  {scriptPlan.dangerous_count} DROP statement(s)
                </span>
              {/if}
            </div>
            <textarea
              class="qf-st-sql"
              readonly
              rows={14}
              value={scriptPlan ? scriptPlan.statements.join(';\n\n') + ';' : ''}
            ></textarea>
          </div>
        {:else if stepIdx === 6}
          <div class="qf-st-form">
            <p class="qf-muted">{t('schemaTransfer.ddlNonTxNote')}</p>
            <Button variant="primary" loading={executing} onclick={() => void runExecute()}>
              {t('schemaTransfer.startTransfer')}
            </Button>
          </div>
        {:else}
          <div class="qf-st-report">
            {#if transferReport}
              <p>
                Created: <strong>{transferReport.created_count}</strong> · Dropped:
                <strong>{transferReport.dropped_count}</strong> · Elapsed:
                <strong>{transferReport.elapsed_ms} ms</strong>
              </p>
              {#if transferReport.errors.length > 0}
                <ul class="qf-st-errs">
                  {#each transferReport.errors as err, i (i)}
                    <li>{err}</li>
                  {/each}
                </ul>
              {/if}
              {#if transferReport.table_stats.length > 0}
                <table class="qf-st-table">
                  <thead>
                    <tr>
                      <th>Table</th>
                      <th>Source Rows</th>
                      <th>Copied Rows</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each transferReport.table_stats as ts (ts.table)}
                      <tr>
                        <td>{ts.table}</td>
                        <td>{ts.source_rows}</td>
                        <td>{ts.copied_rows}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              {/if}
              <div class="qf-st-bar">
                <Button variant="secondary" size="sm" onclick={() => void runVerify()}>
                  {t('schemaTransfer.verifyBtn')}
                </Button>
                {#if verifyResult}
                  <span>
                    Diffs: <strong>{verifyResult[0]}</strong> · Checksum Match:
                    <strong>{verifyResult[1] ? 'PASS' : 'MISMATCH'}</strong>
                  </span>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
      {/snippet}
    </Wizard>
  {/if}
</div>

<style>
  .qf-st-ws {
    height: 100%;
    padding: 16px;
    overflow: auto;
    background: var(--bg-base);
  }
  .qf-st-form,
  .qf-st-select {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 560px;
  }
  .qf-st-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }
  .qf-st-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .qf-st-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }
  .qf-st-diff-grid {
    display: grid;
    grid-template-columns: 280px 1fr;
    gap: 12px;
    max-height: 420px;
  }
  .qf-st-diff-list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
  }
  .qf-diff-row {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 6px;
    padding: 6px 8px;
    border: none;
    border-bottom: 1px solid var(--border-subtle);
    background: transparent;
    color: var(--text-primary);
    font-size: var(--text-xs);
    cursor: pointer;
    text-align: left;
  }
  .qf-diff-row.is-active {
    background: var(--bg-selected);
  }
  .qf-diff-kind,
  .qf-diff-status {
    color: var(--text-muted);
  }
  .qf-st-side {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    overflow: auto;
  }
  .qf-st-side h5 {
    margin: 0 0 4px;
    font-size: var(--text-xs);
  }
  .qf-st-side pre,
  .qf-st-sql {
    margin: 0;
    padding: 8px;
    background: var(--bg-surface);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: 11px;
    white-space: pre-wrap;
    width: 100%;
  }
  .qf-st-danger {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--status-warn-bg);
    border: 1px solid var(--status-error);
    color: var(--status-error);
    font-size: var(--text-xs);
  }
  .qf-st-danger-txt,
  .qf-st-errs {
    color: var(--status-error);
    font-size: var(--text-xs);
  }
  .qf-st-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
    margin: 8px 0;
  }
  .qf-st-table th,
  .qf-st-table td {
    text-align: left;
    padding: 5px 8px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .qf-muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
</style>
