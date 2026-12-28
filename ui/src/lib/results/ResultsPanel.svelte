<script lang="ts">
  import { Button } from '../components';
  import { t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';
  import type { QueryProgressEvent } from '../ipc/bindings/QueryProgressEvent';
  import type { ResultSetData } from '../ipc/bindings/ResultSetData';
  import { resultRelease } from '../ipc/results';
  import OutputPanel from './OutputPanel.svelte';
  import ResultGrid from './ResultGrid.svelte';

  interface ResultTabItem {
    id: string;
    label: string;
    resultSet: ResultSetData;
    originalSql: string;
    durationMs: number;
    fetchMs: number;
    pinned: boolean;
  }

  interface Props {
    sessionId: string;
    tabId: string;
    report: ExecutionReport | null;
    isRunning?: boolean;
    startedAt?: number | null;
    progress?: QueryProgressEvent | null;
    onStopQuery?: () => void;
    onSelectErrorLine?: (line: number) => void;
    onOrderByServer?: (newSql: string) => void;
  }

  let {
    sessionId,
    tabId,
    report,
    isRunning = false,
    startedAt = null,
    progress = null,
    onStopQuery,
    onSelectErrorLine,
    onOrderByServer,
  }: Props = $props();

  let resultTabs = $state<ResultTabItem[]>([]);
  let activeResultId = $state('');
  let lastSeenTaskId = '';
  let elapsedMs = $state(0);

  $effect(() => {
    if (!isRunning) {
      elapsedMs = 0;
      return;
    }
    const base = startedAt ?? Date.now();
    elapsedMs = Math.max(0, Date.now() - base);
    const timer = setInterval(() => {
      elapsedMs = Math.max(0, Date.now() - base);
    }, 100);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (!report || report.task_id === lastSeenTaskId) return;
    lastSeenTaskId = report.task_id;

    const pinnedTabs = resultTabs.filter((rt) => rt.pinned);
    const unpinnedIds = resultTabs.filter((rt) => !rt.pinned).map((rt) => rt.resultSet.result_id);
    if (unpinnedIds.length > 0) {
      void resultRelease(unpinnedIds).catch(() => {});
    }

    const nextTabs: ResultTabItem[] = [...pinnedTabs];
    let idx = 1;
    for (const stmt of report.statements) {
      for (const rs of stmt.result_sets) {
        const isOut = stmt.sql_preview.includes('@qf_out_');
        nextTabs.push({
          id: rs.result_id,
          label: isOut ? t('results.outParamsTab') : `${t('results.resultTab')} ${idx++}`,
          resultSet: rs,
          originalSql: stmt.sql_preview,
          durationMs: Number(stmt.duration_ms),
          fetchMs: Number(stmt.fetch_ms),
          pinned: false,
        });
      }
    }
    resultTabs = nextTabs;
    activeResultId = nextTabs[pinnedTabs.length]?.id ?? nextTabs[0]?.id ?? '';
  });

  const activeItem = $derived(resultTabs.find((rt) => rt.id === activeResultId) ?? null);
  const reportSummary = $derived.by(() => {
    if (!report) return null;
    const ms = Number(report.total_duration_ms);
    if (report.failed_count > 0) {
      return {
        kind: 'failed' as const,
        text: t('results.statusFailed', { count: report.failed_count, ms }),
      };
    }
    if (report.cancelled) {
      return {
        kind: 'cancelled' as const,
        text: t('results.statusCancelled', { ms }),
      };
    }
    const hasResultSets = report.statements.some((s) => s.result_sets.length > 0);
    if (hasResultSets) {
      const rows = report.statements.reduce(
        (acc, s) => acc + s.result_sets.reduce((rAcc, rs) => rAcc + rs.total_rows_fetched, 0),
        0,
      );
      return {
        kind: 'success' as const,
        text: t('results.statusSuccessRows', { rows, ms }),
      };
    }
    const affected = report.statements.reduce((acc, s) => acc + Number(s.rows_affected), 0);
    return {
      kind: 'success' as const,
      text: t('results.statusSuccessAffected', { rows: affected, ms }),
    };
  });

  function togglePin(id: string): void {
    resultTabs = resultTabs.map((rt) => (rt.id === id ? { ...rt, pinned: !rt.pinned } : rt));
  }
</script>

<div class="qf-results-panel">
  {#if isRunning}
    <div class="qf-results-running" role="status" aria-live="polite">
      <Icon name="loading" size={22} spin />
      <div class="qf-results-running-info">
        <strong>{t('editor.runningQuery')}</strong>
        <span class="qf-results-running-meta">
          {#if progress}
            {progress.total_statements > 1
              ? t('editor.progressBatch', {
                  current: progress.current_index + 1,
                  total: progress.total_statements,
                  pct: progress.percent,
                })
              : t('editor.progressSingle', {
                  phase: progress.phase,
                  rows: progress.rows_fetched,
                  ms: elapsedMs,
                })}
          {:else}
            {t('editor.elapsedMs', { ms: elapsedMs })}
          {/if}
        </span>
      </div>
      {#if onStopQuery}
        <Button variant="danger" size="sm" icon="stop" onclick={onStopQuery}>
          {t('editor.stop')}
        </Button>
      {/if}
    </div>
  {:else if report && (report.failed_count > 0 || report.cancelled)}
    {#if reportSummary}
      <div class="qf-exec-banner is-{reportSummary.kind}">
        <Icon name={reportSummary.kind === 'failed' ? 'error' : 'warning'} size={13} />
        <span>{reportSummary.text}</span>
      </div>
    {/if}
    <OutputPanel {sessionId} {onSelectErrorLine} />
  {:else if resultTabs.length > 0}
    {#if reportSummary}
      <div class="qf-exec-banner is-{reportSummary.kind}">
        <Icon name="success" size={13} />
        <span>{reportSummary.text}</span>
      </div>
    {/if}
    <div class="qf-rtabs-bar">
      {#each resultTabs as rt (rt.id)}
        <div
          class="qf-rtab {rt.id === activeResultId ? 'is-active' : ''}"
          role="tab"
          tabindex="0"
          onclick={() => (activeResultId = rt.id)}
          onkeydown={(e) => e.key === 'Enter' && (activeResultId = rt.id)}
        >
          <span>{rt.label}</span>
          <button
            type="button"
            class="qf-rtab-pin {rt.pinned ? 'is-pinned' : ''}"
            title={t('results.pin')}
            onclick={(e) => {
              e.stopPropagation();
              togglePin(rt.id);
            }}
          >
            <Icon name="pin" size={11} />
          </button>
        </div>
      {/each}
    </div>

    {#if activeItem}
      <ResultGrid
        {sessionId}
        {tabId}
        resultSet={activeItem.resultSet}
        originalSql={activeItem.originalSql}
        durationMs={activeItem.durationMs}
        fetchMs={activeItem.fetchMs}
        {onOrderByServer}
        onPageFetched={(nextRs) => {
          resultTabs = resultTabs.map((rt) =>
            rt.id === activeItem.id ? { ...rt, resultSet: nextRs } : rt,
          );
        }}
      />
    {/if}
  {:else if report}
    {#if reportSummary}
      <div class="qf-exec-banner is-{reportSummary.kind}">
        <Icon name="success" size={13} />
        <span>{reportSummary.text}</span>
      </div>
    {/if}
    <OutputPanel {sessionId} {onSelectErrorLine} />
  {:else}
    <p class="qf-results-empty">{t('shell.bottomResultsEmpty')}</p>
  {/if}
</div>

<style>
  .qf-results-panel {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .qf-results-empty {
    margin: auto;
    color: var(--fg-muted);
    font-size: 12px;
  }

  .qf-results-running {
    margin: auto;
    display: flex;
    align-items: center;
    gap: var(--qf-space-4);
    padding: var(--qf-space-4) var(--qf-space-5);
    border-radius: var(--radius-panel);
    border: var(--qf-border-width) solid var(--accent);
    background-color: var(--bg-elevated);
    color: var(--accent);
  }

  .qf-results-running-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--fg-default);
    font-size: 12px;
  }

  .qf-results-running-meta {
    color: var(--fg-muted);
    font-size: 11px;
  }

  .qf-exec-banner {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: 4px var(--qf-space-4);
    font-size: 12px;
    font-weight: 500;
    border-bottom: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
    flex-shrink: 0;
  }

  .qf-exec-banner.is-success {
    color: var(--success);
  }

  .qf-exec-banner.is-failed {
    color: var(--danger);
  }

  .qf-exec-banner.is-cancelled {
    color: var(--warning);
  }

  .qf-rtabs-bar {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 2px var(--qf-space-3);
    background-color: var(--bg-panel);
    border-bottom: var(--qf-border-width) solid var(--border);
    overflow-x: auto;
    flex-shrink: 0;
  }

  .qf-rtab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    font-size: 11px;
    color: var(--fg-muted);
    border-radius: var(--radius-control);
    cursor: pointer;
  }

  .qf-rtab.is-active {
    background-color: var(--bg-elevated);
    color: var(--fg-default);
    font-weight: 600;
  }

  .qf-rtab-pin {
    border: none;
    background: transparent;
    color: var(--fg-subtle);
    cursor: pointer;
    padding: 0;
  }

  .qf-rtab-pin.is-pinned {
    color: var(--accent);
  }
</style>
