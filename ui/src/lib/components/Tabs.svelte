<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';

  export interface TabItem {
    id: string;
    label: string;
    icon?: IconName;
    closable?: boolean;
    dirty?: boolean;
  }

  interface Props {
    items: readonly TabItem[];
    activeId: string;
    onSelect: (id: string) => void;
    onClose?: (id: string) => void;
  }

  let { items, activeId, onSelect, onClose }: Props = $props();
</script>

<div class="qf-tabs" role="tablist">
  {#each items as item (item.id)}
    <div class="qf-tab {item.id === activeId ? 'is-active' : ''}" role="presentation">
      <button
        type="button"
        role="tab"
        aria-selected={item.id === activeId}
        class="qf-tab-btn"
        onclick={() => onSelect(item.id)}
      >
        {#if item.icon}
          <Icon name={item.icon} size={14} />
        {/if}
        <span class="qf-tab-label">{item.label}</span>
        {#if item.dirty}
          <span class="qf-tab-dirty" aria-hidden="true">•</span>
        {/if}
      </button>
      {#if item.closable && onClose}
        <button
          type="button"
          class="qf-tab-close"
          aria-label="Close {item.label}"
          onclick={(e) => {
            e.stopPropagation();
            onClose(item.id);
          }}
        >
          <Icon name="close" size={12} />
        </button>
      {/if}
    </div>
  {/each}
</div>

<style>
  .qf-tabs {
    display: flex;
    align-items: stretch;
    height: var(--tab-h);
    background: var(--bg-panel);
    border-bottom: var(--qf-border-width) solid var(--border);
    overflow-x: auto;
    flex-shrink: 0;
  }

  .qf-tab {
    display: inline-flex;
    align-items: center;
    border-right: var(--qf-border-width) solid var(--border);
    background: transparent;
    color: var(--fg-muted);
    max-width: 220px;
  }

  .qf-tab.is-active {
    background: var(--bg-app);
    color: var(--fg-default);
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .qf-tab-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-3);
    height: 100%;
    padding: 0 var(--qf-space-4);
    border: none;
    background: transparent;
    color: inherit;
    cursor: pointer;
    overflow: hidden;
  }

  .qf-tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-tab-dirty {
    color: var(--accent);
    font-weight: 700;
  }

  .qf-tab-close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    margin-right: var(--qf-space-2);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-muted);
    cursor: pointer;
  }

  .qf-tab-close:hover {
    background: var(--bg-hover);
    color: var(--fg-default);
  }
</style>
