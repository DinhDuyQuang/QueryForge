<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import ContextMenu from './ContextMenu.svelte';

  export interface ContextMenuItem {
    id: string;
    label: string;
    icon?: IconName;
    shortcut?: string;
    danger?: boolean;
    disabled?: boolean;
    separator?: boolean;
    children?: readonly ContextMenuItem[];
    action?: () => void;
  }

  interface Props {
    open: boolean;
    x: number;
    y: number;
    items: readonly ContextMenuItem[];
    onClose: () => void;
    isSubmenu?: boolean;
  }

  let { open = $bindable(), x, y, items, onClose, isSubmenu = false }: Props = $props();

  let activeIndex = $state(0);
  let submenuOpenId = $state<string | null>(null);
  let menuEl = $state<HTMLDivElement | undefined>(undefined);
  let clampedX = $derived(x);
  let clampedY = $derived(y);

  $effect(() => {
    if (!open || isSubmenu || !menuEl) {
      clampedX = x;
      clampedY = y;
      return;
    }
    const rect = menuEl.getBoundingClientRect();
    const maxX = Math.max(8, window.innerWidth - rect.width - 8);
    const maxY = Math.max(8, window.innerHeight - rect.height - 8);
    clampedX = Math.max(8, Math.min(x, maxX));
    clampedY = Math.max(8, Math.min(y, maxY));
  });

  const selectableIndices = $derived(
    items
      .map((item, idx) => (!item.separator && !item.disabled ? idx : -1))
      .filter((idx) => idx >= 0),
  );

  function handleKeyDown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      open = false;
      onClose();
      return;
    }
    if (selectableIndices.length === 0) return;

    if (event.key === 'ArrowDown') {
      event.preventDefault();
      const pos = selectableIndices.indexOf(activeIndex);
      activeIndex = selectableIndices[(pos + 1) % selectableIndices.length] ?? 0;
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      const pos = selectableIndices.indexOf(activeIndex);
      activeIndex =
        selectableIndices[(pos - 1 + selectableIndices.length) % selectableIndices.length] ?? 0;
    } else if (event.key === 'Enter') {
      event.preventDefault();
      const item = items[activeIndex];
      if (item && !item.disabled && !item.separator) {
        if (item.children?.length) {
          submenuOpenId = item.id;
        } else {
          item.action?.();
          open = false;
          onClose();
        }
      }
    } else if (event.key === 'ArrowRight') {
      const item = items[activeIndex];
      if (item?.children?.length) {
        submenuOpenId = item.id;
      }
    } else if (event.key === 'ArrowLeft') {
      submenuOpenId = null;
    }
  }
</script>

{#if open}
  {#snippet menuBox()}
    <div
      bind:this={menuEl}
      class="qf-ctx-menu {isSubmenu ? 'is-submenu' : ''}"
      role="menu"
      tabindex="-1"
      style:left={isSubmenu ? undefined : `${clampedX}px`}
      style:top={isSubmenu ? undefined : `${clampedY}px`}
      onclick={(e) => e.stopPropagation()}
      onkeydown={handleKeyDown}
    >
      {#each items as item, idx (item.id)}
        {#if item.separator}
          <div class="qf-ctx-sep" role="separator"></div>
        {:else}
          <div class="qf-ctx-item-wrap">
            <button
              type="button"
              role="menuitem"
              disabled={item.disabled}
              class="qf-ctx-item {idx === activeIndex ? 'is-active' : ''} {item.danger
                ? 'is-danger'
                : ''}"
              onmouseenter={() => {
                activeIndex = idx;
                submenuOpenId = item.children?.length ? item.id : null;
              }}
              onclick={() => {
                if (item.children?.length) {
                  submenuOpenId = item.id;
                  return;
                }
                item.action?.();
                open = false;
                onClose();
              }}
            >
              <span class="qf-ctx-icon">
                {#if item.icon}
                  <Icon name={item.icon} size={14} />
                {/if}
              </span>
              <span class="qf-ctx-label">{item.label}</span>
              {#if item.shortcut}
                <span class="qf-ctx-shortcut">{item.shortcut}</span>
              {/if}
              {#if item.children?.length}
                <Icon name="chevron-right" size={12} />
              {/if}
            </button>
            {#if item.children?.length && submenuOpenId === item.id}
              <div class="qf-ctx-submenu">
                <ContextMenu
                  open={true}
                  x={0}
                  y={0}
                  isSubmenu={true}
                  items={item.children}
                  onClose={() => {
                    open = false;
                    onClose();
                  }}
                />
              </div>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  {/snippet}

  {#if isSubmenu}
    {@render menuBox()}
  {:else}
    <div
      class="qf-ctx-backdrop"
      role="presentation"
      onclick={() => {
        open = false;
        onClose();
      }}
    >
      {@render menuBox()}
    </div>
  {/if}
{/if}

<style>
  .qf-ctx-backdrop {
    position: fixed;
    inset: 0;
    z-index: var(--qf-z-dropdown);
  }

  .qf-ctx-menu {
    position: fixed;
    min-width: 190px;
    padding: var(--qf-space-1);
    background-color: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border-strong);
    border-radius: var(--radius-panel);
    box-shadow: var(--qf-shadow-md);
    z-index: var(--qf-z-dropdown);
    outline: none;
  }

  .qf-ctx-menu.is-submenu {
    position: static;
  }

  .qf-ctx-item-wrap {
    position: relative;
  }

  .qf-ctx-item {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--qf-space-4);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-default);
    text-align: left;
    cursor: pointer;
  }

  .qf-ctx-item.is-active,
  .qf-ctx-item:hover:not(:disabled) {
    background-color: var(--bg-hover);
  }

  .qf-ctx-item.is-danger {
    color: var(--danger);
  }

  .qf-ctx-item:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .qf-ctx-icon {
    width: 14px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .qf-ctx-label {
    flex: 1;
  }

  .qf-ctx-shortcut {
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-ctx-sep {
    height: 1px;
    margin: var(--qf-space-1) var(--qf-space-2);
    background-color: var(--border);
  }

  .qf-ctx-submenu {
    position: absolute;
    top: 0;
    left: 100%;
  }
</style>
