<script lang="ts">
  import { Button, Dialog, Switch, pushToast } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { DdlExecReport } from '../ipc/bindings/DdlExecReport';
  import { normalizeAppError } from '../ipc/client';
  import { ddlExecuteScript } from '../ipc/meta';

  interface Props {
    open: boolean;
    sessionId: string;
    schema: string | null;
    statements: readonly string[];
    onClose: () => void;
    onApplied?: (report: DdlExecReport) => void;
  }

  let { open = $bindable(), sessionId, schema, statements, onClose, onApplied }: Props = $props();

  let allowEdit = $state(false);
  let editedText = $state('');
  let applying = $state(false);
  let report = $state<DdlExecReport | null>(null);

  $effect(() => {
    if (open) {
      editedText = statements.join(';\n\n') + (statements.length > 0 ? ';' : '');
      allowEdit = false;
      applying = false;
      report = null;
    }
  });

  const activeStatements = $derived(
    allowEdit
      ? editedText
          .split(';')
          .map((s) => s.trim())
          .filter(Boolean)
      : [...statements],
  );

  const isDangerous = $derived(
    activeStatements.some((s) => {
      const u = s.trimStart().toUpperCase();
      return u.startsWith('DROP ') || u.startsWith('TRUNCATE ');
    }),
  );

  function copySql(): void {
    void navigator.clipboard?.writeText(editedText);
    pushToast(t('schema.copiedToClipboard'), 'info');
  }

  async function apply(): Promise<void> {
    if (activeStatements.length === 0) return;
    applying = true;
    report = null;
    try {
      const res = await ddlExecuteScript(sessionId, schema, activeStatements);
      report = res;
      if (res.success) {
        pushToast(t('schema.reviewSuccess'), 'success');
        onApplied?.(res);
      } else {
        pushToast(t('schema.reviewFailed'), 'error');
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      applying = false;
    }
  }
</script>

<Dialog bind:open title={t('schema.reviewTitle')} width="680px" {onClose}>
  <div class="qf-review">
    <div class="qf-review-notice">
      <Icon name="info" size={14} />
      <span>{t('schema.reviewAutoCommitWarn')}</span>
    </div>

    {#if isDangerous}
      <div class="qf-review-danger">
        <Icon name="warning" size={14} />
        <span>{t('schema.reviewDangerWarn')}</span>
      </div>
    {/if}

    <div class="qf-review-toolbar">
      <Switch bind:checked={allowEdit} label={t('schema.reviewAllowEdit')} />
      <Button variant="ghost" size="sm" icon="copy" onclick={copySql}>
        {t('schema.ctxCopySub')}
      </Button>
    </div>

    <textarea class="qf-review-sql" readonly={!allowEdit} bind:value={editedText} rows={12}
    ></textarea>

    {#if report}
      <ul class="qf-review-results">
        {#each report.results as r (r.index)}
          <li class="qf-review-step {r.success ? 'is-ok' : 'is-fail'}">
            <Icon name={r.success ? 'success' : 'error'} size={14} />
            <span class="qf-step-sql">{r.sql}</span>
            <span class="qf-step-ms">{r.duration_ms} ms</span>
            {#if r.error}
              <span class="qf-step-err">{translateError(r.error)}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
    <Button
      variant={isDangerous ? 'danger' : 'primary'}
      loading={applying}
      disabled={activeStatements.length === 0 || Boolean(report?.success)}
      onclick={() => void apply()}
    >
      {t('schema.reviewApply')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-review {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-review-notice,
  .qf-review-danger {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-3);
    border-radius: var(--radius-control);
    font-size: 12px;
  }

  .qf-review-notice {
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    color: var(--fg-muted);
  }

  .qf-review-danger {
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--danger);
    color: var(--danger);
    font-weight: 600;
  }

  .qf-review-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .qf-review-sql {
    width: 100%;
    padding: var(--qf-space-3);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-app);
    color: var(--fg-default);
    font-family: var(--editor-font-family);
    font-size: var(--editor-font-size);
    resize: vertical;
  }

  .qf-review-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
    max-height: 160px;
    overflow-y: auto;
  }

  .qf-review-step {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-2);
    border-radius: var(--radius-control);
    background: var(--bg-elevated);
    font-size: 11px;
  }

  .qf-review-step.is-ok {
    color: var(--success);
  }

  .qf-review-step.is-fail {
    color: var(--danger);
  }

  .qf-step-sql {
    flex: 1;
    font-family: var(--editor-font-family);
    color: var(--fg-default);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-step-ms {
    color: var(--fg-muted);
  }

  .qf-step-err {
    width: 100%;
    color: var(--danger);
  }
</style>
