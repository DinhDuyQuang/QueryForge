<script lang="ts">
  import { ContextMenu, IconButton, type ContextMenuItem } from '../components';
  import { t } from '../i18n/index.svelte';
  import Icon from '../icons/Icon.svelte';
  import { getAppSettings, patchSettings } from '../settings/store.svelte';
  import { clearOutputEntries, getOutputEntries, type OutputLogEntry } from './output-store.svelte';

  interface Props {
    sessionId: string;
    onSelectErrorLine?: (line: number) => void;
    onClosePanel?: () => void;
  }

  let { sessionId, onSelectErrorLine, onClosePanel }: Props = $props();

  const entries = $derived(getOutputEntries(sessionId));
  const settings = $derived(getAppSettings());
  const pinned = $derived(settings.output.pinned);

  let menuOpen = $state(false);
  let menuX = $state(0);
  let menuY = $state(0);
  let selectedEntry = $state<OutputLogEntry | null>(null);

  function togglePin(): void {
    void patchSettings({ output: { pinned: !pinned } });
  }

  function openMenu(ev: MouseEvent, entry: OutputLogEntry): void {
    ev.preventDefault();
    selectedEntry = entry;
    menuX = ev.clientX;
    menuY = ev.clientY;
    menuOpen = true;
  }

  function buildMenuItems(): ContextMenuItem[] {
    return [
      {
        id: 'copy-action',
        label: t('results.copyAction'),
        action: () => {
          if (selectedEntry) void navigator.clipboard?.writeText(selectedEntry.action);
        },
      },
      {
        id: 'copy-msg',
        label: t('results.copyMessage'),
        action: () => {
          if (selectedEntry) void navigator.clipboard?.writeText(selectedEntry.message);
        },
      },
      {
        id: 'copy-row',
        label: t('results.copyRow'),
        action: () => {
          if (selectedEntry) {
            void navigator.clipboard?.writeText(
              `${selectedEntry.seq}\t${selectedEntry.time}\t${selectedEntry.action}\t${selectedEntry.message}\t${selectedEntry.durationMs}ms`,
            );
          }
        },
      },
      { id: 'sep', label: '', separator: true },
      {
        id: 'clear',
        label: t('results.clearOutput'),
        action: () => clearOutputEntries(sessionId),
      },
    ];
  }
</script>

<div class="qf-output-panel">
  <div class="qf-output-toolbar">
    <span class="qf-output-count">{entries.length} {t('results.entries')}</span>
    <div class="qf-output-actions">
      <IconButton
        icon="refresh"
        label={t('results.clearOutput')}
        size={14}
        onclick={() => clearOutputEntries(sessionId)}
      />
      <button
        type="button"
        class="qf-pin-btn {pinned ? 'is-pinned' : ''}"
        title={t('results.pinPanel')}
        onclick={togglePin}
      >
        <Icon name="pin" size={13} />
        <span>{pinned ? t('results.pinned') : t('results.pin')}</span>
      </button>
      {#if onClosePanel}
        <IconButton icon="close" label={t('common.close')} size={14} onclick={onClosePanel} />
      {/if}
    </div>
  </div>

  {#if entries.length === 0}
    <p class="qf-output-empty">{t('shell.bottomOutputEmpty')}</p>
  {:else}
    <div class="qf-output-table-wrap">
      <table class="qf-output-table">
        <thead>
          <tr>
            <th></th>
            <th>#</th>
            <th>Time</th>
            <th>Action</th>
            <th>Message</th>
            <th>Duration / Fetch</th>
          </tr>
        </thead>
        <tbody>
          {#each entries as row (row.seq)}
            <tr
              class="is-{row.status} {row.errorLine ? 'is-clickable' : ''}"
              onclick={() => {
                if (row.errorLine && onSelectErrorLine) onSelectErrorLine(row.errorLine);
              }}
              oncontextmenu={(e) => openMenu(e, row)}
            >
              <td class="qf-col-status">
                <Icon
                  name={row.status === 'success'
                    ? 'success'
                    : row.status === 'failed'
                      ? 'error'
                      : 'warning'}
                  size={13}
                />
              </td>
              <td>{row.seq}</td>
              <td class="qf-col-time">{row.time}</td>
              <td class="qf-col-action" title={row.action}>{row.action}</td>
              <td class="qf-col-msg">{row.message}</td>
              <td class="qf-col-dur">{row.durationMs} ms / {row.fetchMs} ms</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<ContextMenu
  open={menuOpen}
  x={menuX}
  y={menuY}
  items={buildMenuItems()}
  onClose={() => (menuOpen = false)}
/>

<style>
  .qf-output-panel {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-height: 0;
  }

  .qf-output-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 3px var(--qf-space-4);
    border-bottom: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
    font-size: 11px;
    color: var(--fg-muted);
    flex-shrink: 0;
  }

  .qf-output-actions {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-pin-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-panel);
    color: var(--fg-muted);
    padding: 2px 6px;
    border-radius: var(--radius-control);
    font-size: 11px;
    cursor: pointer;
  }

  .qf-pin-btn.is-pinned {
    color: var(--accent);
    border-color: var(--accent);
  }

  .qf-output-empty {
    margin: auto;
    color: var(--fg-muted);
    font-size: 12px;
  }

  .qf-output-table-wrap {
    flex: 1;
    overflow: auto;
  }

  .qf-output-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  .qf-output-table th,
  .qf-output-table td {
    padding: 4px 8px;
    border-bottom: var(--qf-border-width) solid var(--border);
    text-align: left;
    white-space: nowrap;
  }

  .qf-output-table th {
    position: sticky;
    top: 0;
    background-color: var(--bg-elevated);
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-col-action {
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: var(--font-mono, monospace);
  }

  .qf-col-msg {
    max-width: 460px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  tr.is-failed td.qf-col-status,
  tr.is-failed td.qf-col-msg {
    color: var(--danger);
  }

  tr.is-cancelled td.qf-col-status {
    color: var(--warning);
  }

  tr.is-success td.qf-col-status {
    color: var(--success);
  }

  tr.is-clickable {
    cursor: pointer;
  }

  tr.is-clickable:hover {
    background-color: var(--bg-hover);
  }
</style>
