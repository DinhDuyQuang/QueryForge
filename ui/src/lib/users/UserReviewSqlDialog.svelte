<script lang="ts">
  import { Button, Dialog, pushToast } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { UserApplyReport } from '../ipc/bindings/UserApplyReport';
  import type { UserSqlPlan } from '../ipc/bindings/UserSqlPlan';
  import { normalizeAppError } from '../ipc/client';

  interface Props {
    open: boolean;
    plan: UserSqlPlan | null;
    onClose: () => void;
    onExecute: () => Promise<UserApplyReport>;
    onApplied: () => Promise<void> | void;
  }

  let { open = $bindable(), plan, onClose, onExecute, onApplied }: Props = $props();

  let applying = $state(false);
  let report = $state<UserApplyReport | null>(null);

  $effect(() => {
    if (open) {
      applying = false;
      report = null;
    }
  });

  const sqlText = $derived(
    plan && plan.statements.length > 0 ? plan.statements.join(';\n\n') + ';' : '',
  );

  const isDangerous = $derived(
    (plan?.statements ?? []).some((s) => {
      const u = s.trimStart().toUpperCase();
      return u.startsWith('DROP ') || u.startsWith('REVOKE ALL');
    }),
  );

  function copySql(): void {
    void navigator.clipboard?.writeText(sqlText);
    pushToast(t('schema.copiedToClipboard'), 'info');
  }

  async function apply(): Promise<void> {
    if (!plan || plan.statements.length === 0) return;
    applying = true;
    report = null;
    try {
      const res = await onExecute();
      report = res;
      if (res.success) {
        pushToast(t('users.applySuccess'), 'success');
        await onApplied();
      } else if (res.partial_applied) {
        pushToast(t('users.applyPartialWarn'), 'warning');
        await onApplied();
      } else {
        pushToast(t('users.applyFailed'), 'error');
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      applying = false;
    }
  }
</script>

<Dialog bind:open title={t('users.reviewTitle')} width="680px" {onClose}>
  <div class="qf-ureview">
    <div class="qf-ureview-notice">
      <Icon name="info" size={14} />
      <span>{t('users.reviewNonTxNotice')}</span>
    </div>

    {#if plan?.warnings.length}
      {#each plan.warnings as warn (warn)}
        <div class="qf-ureview-warn">
          <Icon name="warning" size={14} />
          <span>{warn}</span>
        </div>
      {/each}
    {/if}

    <div class="qf-ureview-bar">
      <span class="qf-muted">{t('users.reviewRedactedHint')}</span>
      <Button variant="ghost" size="sm" icon="copy" onclick={copySql}>
        {t('schema.ctxCopySub')}
      </Button>
    </div>

    <textarea class="qf-ureview-sql" readonly value={sqlText} rows={10}></textarea>

    {#if report}
      {#if report.partial_applied}
        <div class="qf-ureview-warn">
          <Icon name="warning" size={14} />
          <span>{t('users.applyPartialWarn')}</span>
        </div>
      {/if}
      <ul class="qf-ureview-results">
        {#each report.results as r (r.index)}
          <li class="qf-ureview-step {r.success ? 'is-ok' : 'is-fail'}">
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
      disabled={!plan || plan.statements.length === 0 || (report?.success ?? false)}
      onclick={() => void apply()}
    >
      {t('schema.reviewApply')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-ureview {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .qf-ureview-notice,
  .qf-ureview-warn {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
  }
  .qf-ureview-notice {
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    color: var(--text-secondary);
  }
  .qf-ureview-warn {
    background: var(--status-warn-bg);
    border: 1px solid var(--status-warn);
    color: var(--status-warn);
  }
  .qf-ureview-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .qf-muted {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .qf-ureview-sql {
    width: 100%;
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    background: var(--bg-base);
    color: var(--text-primary);
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 8px;
    resize: vertical;
  }
  .qf-ureview-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-height: 180px;
    overflow-y: auto;
  }
  .qf-ureview-step {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    gap: 4px 8px;
    align-items: center;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    font-size: var(--text-xs);
    background: var(--bg-elevated);
  }
  .qf-ureview-step.is-ok {
    color: var(--status-ok);
  }
  .qf-ureview-step.is-fail {
    color: var(--status-error);
  }
  .qf-step-sql {
    font-family: var(--font-mono);
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qf-step-ms {
    color: var(--text-muted);
  }
  .qf-step-err {
    grid-column: 2 / -1;
    color: var(--status-error);
  }
</style>
