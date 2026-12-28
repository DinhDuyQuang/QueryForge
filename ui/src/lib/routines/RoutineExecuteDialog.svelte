<script lang="ts">
  import { Button, Dialog, pushToast } from '../components';
  import { showQueryErrorDialog } from '../editor/tabs-store.svelte';
  import { getLocale, t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';
  import type { RoutineArgInput } from '../ipc/bindings/RoutineArgInput';
  import type { RoutineMetadata } from '../ipc/bindings/RoutineMetadata';
  import type { RoutineParamInfo } from '../ipc/bindings/RoutineParamInfo';
  import { routineExecute, routineGetMetadata } from '../ipc/routines';
  import { validateRoutineParam } from './validator';

  interface Props {
    open: boolean;
    sessionId: string;
    tabId: string;
    schemaName: string;
    routineName: string;
    routineType: 'PROCEDURE' | 'FUNCTION';
    onExecuted: (report: ExecutionReport) => void;
    onClose: () => void;
  }

  let {
    open = $bindable(),
    sessionId,
    tabId,
    schemaName,
    routineName,
    routineType,
    onExecuted,
    onClose,
  }: Props = $props();

  let meta = $state<RoutineMetadata | null>(null);
  let loading = $state(false);
  let running = $state(false);
  let elapsedMs = $state(0);
  let values = $state<Record<string, { value: string; isNull: boolean }>>({});
  let touched = $state<Record<string, boolean>>({});
  let attemptedSubmit = $state(false);
  const locale = $derived(getLocale());

  $effect(() => {
    if (!open || !sessionId || !schemaName || !routineName) return;
    loading = true;
    meta = null;
    touched = {};
    attemptedSubmit = false;
    elapsedMs = 0;
    void routineGetMetadata(sessionId, schemaName, routineName, routineType)
      .then((res) => {
        meta = res;
        const nextVals: Record<string, { value: string; isNull: boolean }> = {};
        for (const p of res.params) {
          nextVals[p.name] = { value: '', isNull: false };
        }
        values = nextVals;
      })
      .catch((err) => {
        pushToast(err instanceof Error ? err.message : String(err), 'error');
      })
      .finally(() => {
        loading = false;
      });
  });

  function formatPlaceholder(p: RoutineParamInfo): string {
    const fmt = locale === 'vi' ? p.format_hint_vi : p.format_hint_en;
    if (p.example) {
      return `${t('routines.exampleLabel')}: ${p.example}${fmt ? ` (${fmt})` : ''}`;
    }
    return fmt || '';
  }

  const errors = $derived.by(() => {
    const map: Record<string, string | null> = {};
    if (!meta) return map;
    for (const p of meta.params) {
      const entry = values[p.name] ?? { value: '', isNull: false };
      map[p.name] = validateRoutineParam(p, entry.value, entry.isNull);
    }
    return map;
  });

  const hasErrors = $derived(Object.values(errors).some((e) => e !== null));

  const sqlPreview = $derived.by(() => {
    if (!meta) return '';
    const args = meta.params.map((p) => {
      if (p.mode === 'OUT') return `@${p.name}`;
      const entry = values[p.name];
      if (entry?.isNull) return 'NULL';
      return JSON.stringify(entry?.value ?? '');
    });
    return meta.routine_type === 'FUNCTION'
      ? `SELECT \`${schemaName}\`.\`${routineName}\`(${args.join(', ')}) AS result;`
      : `CALL \`${schemaName}\`.\`${routineName}\`(${args.join(', ')});`;
  });

  async function handleExecute(): Promise<void> {
    attemptedSubmit = true;
    if (!meta || hasErrors || running) return;
    running = true;
    elapsedMs = 0;
    const started = Date.now();
    const timer = setInterval(() => {
      elapsedMs = Date.now() - started;
    }, 100);
    try {
      const args: RoutineArgInput[] = meta.params.map((p) => {
        const entry = values[p.name] ?? { value: '', isNull: false };
        return {
          name: p.name,
          mode: p.mode,
          value: entry.isNull ? null : entry.value,
          is_null: entry.isNull,
          data_type: p.data_type,
        };
      });
      const report = await routineExecute(
        sessionId,
        tabId || 'routine-tab',
        schemaName,
        routineName,
        routineType,
        args,
      );
      onExecuted(report);
      onClose();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showQueryErrorDialog({
        title: t('editor.execFailedTitle'),
        items: [{ code: null, line: null, message: msg, sqlPreview: sqlPreview }],
      });
      pushToast(msg, 'error');
    } finally {
      clearInterval(timer);
      running = false;
    }
  }
  function getEntry(name: string): { value: string; isNull: boolean } {
    return values[name] ?? { value: '', isNull: false };
  }
</script>

<Dialog
  bind:open
  title={`${t('routines.executeTitle')} — ${schemaName}.${routineName}`}
  width="460px"
  {onClose}
>
  {#if loading}
    <p class="qf-rt-status">{t('common.loading')}</p>
  {:else if meta}
    {#if running}
      <div class="qf-rt-running" role="status" aria-live="polite">
        <Icon name="loading" size={14} spin />
        <span>{t('routines.running')} ({elapsedMs} ms)</span>
      </div>
    {/if}
    {#if meta.params.length === 0}
      <p class="qf-rt-status">{t('routines.noParams')}</p>
    {:else}
      <div class="qf-rt-list">
        {#each meta.params as p (p.ordinal_position)}
          <div class="qf-rt-row">
            <div class="qf-rt-head">
              <span class="qf-rt-badge">{p.mode}</span>
              <strong>{p.name}</strong>
              <code class="qf-rt-type">{p.dtd_identifier}</code>
              {#if p.mode !== 'OUT'}
                <label class="qf-rt-null">
                  <input
                    type="checkbox"
                    disabled={running}
                    checked={getEntry(p.name).isNull}
                    onchange={(e) => {
                      const cur = getEntry(p.name);
                      touched[p.name] = true;
                      values[p.name] = {
                        ...cur,
                        isNull: (e.currentTarget as HTMLInputElement).checked,
                      };
                    }}
                  />
                  <span>NULL</span>
                </label>
              {/if}
            </div>
            <p class="qf-rt-desc">
              <span class="qf-rt-fmt">{locale === 'vi' ? p.format_hint_vi : p.format_hint_en}</span>
              {#if p.example && p.mode !== 'OUT'}
                <span class="qf-rt-ex-hint"
                  >· {t('routines.exampleLabel')}: <code>{p.example}</code></span
                >
              {/if}
            </p>
            {#if p.mode !== 'OUT'}
              {#if p.enum_values.length > 0 && p.data_type === 'enum'}
                <select
                  class="qf-rt-input {(touched[p.name] || attemptedSubmit) && errors[p.name]
                    ? 'is-invalid'
                    : ''}"
                  disabled={running || getEntry(p.name).isNull}
                  value={getEntry(p.name).value}
                  onchange={(e) => {
                    const cur = getEntry(p.name);
                    touched[p.name] = true;
                    values[p.name] = {
                      ...cur,
                      value: (e.currentTarget as HTMLSelectElement).value,
                    };
                  }}
                >
                  <option value="">-- {t('routines.selectValue')} --</option>
                  {#each p.enum_values as opt (opt)}
                    <option value={opt}>{opt}</option>
                  {/each}
                </select>
              {:else}
                <input
                  class="qf-rt-input {(touched[p.name] || attemptedSubmit) && errors[p.name]
                    ? 'is-invalid'
                    : ''}"
                  type="text"
                  placeholder={formatPlaceholder(p)}
                  disabled={running || getEntry(p.name).isNull}
                  value={getEntry(p.name).value}
                  oninput={(e) => {
                    const cur = getEntry(p.name);
                    touched[p.name] = true;
                    values[p.name] = {
                      ...cur,
                      value: (e.currentTarget as HTMLInputElement).value,
                    };
                  }}
                  onblur={() => {
                    touched[p.name] = true;
                  }}
                />
              {/if}
              {#if (touched[p.name] || attemptedSubmit) && errors[p.name]}
                <span class="qf-rt-err">{errors[p.name]}</span>
              {/if}
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <pre class="qf-rt-preview">{sqlPreview}</pre>
  {/if}

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
    <Button
      variant="primary"
      icon="execute"
      loading={running}
      disabled={!meta || running}
      onclick={handleExecute}
    >
      {running ? t('routines.runningShort') : t('editor.execute')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-rt-status {
    color: var(--fg-muted);
    font-size: 13px;
  }

  .qf-rt-list {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    max-height: 360px;
    overflow-y: auto;
    margin-bottom: var(--qf-space-3);
  }

  .qf-rt-row {
    padding: var(--qf-space-3);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background-color: var(--bg-panel);
  }

  .qf-rt-head {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    font-size: 13px;
  }

  .qf-rt-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 3px;
    background-color: var(--accent-soft);
    color: var(--accent);
  }

  .qf-rt-type {
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-rt-null {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-rt-desc {
    margin: 4px 0 6px;
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-rt-running {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-2) var(--qf-space-3);
    margin-bottom: var(--qf-space-3);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--accent);
    background-color: var(--accent-soft);
    color: var(--accent);
    font-size: 12px;
    font-weight: 600;
  }

  .qf-rt-ex-hint {
    margin-left: 4px;
    color: var(--fg-subtle);
  }

  .qf-rt-input {
    width: 100%;
    box-sizing: border-box;
    padding: 5px 8px;
    background-color: var(--bg-app);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 12px;
  }

  .qf-rt-input.is-invalid {
    border-color: var(--danger);
  }

  .qf-rt-err {
    display: block;
    margin-top: 3px;
    color: var(--danger);
    font-size: 11px;
  }

  .qf-rt-preview {
    margin: 0;
    padding: var(--qf-space-3);
    background-color: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 11px;
    overflow-x: auto;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
