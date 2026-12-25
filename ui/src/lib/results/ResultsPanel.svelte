<script lang="ts">
  import { t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';
  import type { ResultSetData } from '../ipc/bindings/ResultSetData';
  import { resultRelease } from '../ipc/results';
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
    onOrderByServer?: (newSql: string) => void;
  }

  let { sessionId, tabId, report, onOrderByServer }: Props = $props();

  let resultTabs = $state<ResultTabItem[]>([]);
  let activeResultId = $state('');
  let lastSeenTaskId = '';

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

  function togglePin(id: string): void {
    resultTabs = resultTabs.map((rt) => (rt.id === id ? { ...rt, pinned: !rt.pinned } : rt));
  }
</script>

<div class="qf-results-panel">
  {#if resultTabs.length === 0}
    <p class="qf-results-empty">{t('shell.bottomResultsEmpty')}</p>
  {:else}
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
