<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import IconButton from './IconButton.svelte';
  import { dismissToast, getToasts, type ToastKind } from './toast-store.svelte';
  import type { IconName } from '../icons/icons';

  const ICON_MAP: Record<ToastKind, IconName> = {
    info: 'info',
    success: 'success',
    warning: 'warning',
    error: 'error',
  };

  const items = $derived(getToasts());
</script>

{#if items.length > 0}
  <div class="qf-toast-stack" aria-live="polite">
    {#each items as item (item.id)}
      <div class="qf-toast qf-toast-{item.kind}" role="status">
        <Icon name={ICON_MAP[item.kind]} size={16} />
        <span class="qf-toast-msg">{item.message}</span>
        <IconButton icon="close" label="Dismiss" size={12} onclick={() => dismissToast(item.id)} />
      </div>
    {/each}
  </div>
{/if}

<style>
  .qf-toast-stack {
    position: fixed;
    right: var(--qf-space-6);
    bottom: calc(var(--status-bar-h) + var(--qf-space-5));
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    max-width: 380px;
    z-index: var(--qf-z-toast);
  }

  .qf-toast {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    padding: var(--qf-space-3) var(--qf-space-4);
    border-radius: var(--radius-panel);
    background-color: var(--bg-elevated);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border-strong);
    box-shadow: var(--qf-shadow-md);
  }

  .qf-toast-success {
    border-left: 3px solid var(--success);
  }

  .qf-toast-warning {
    border-left: 3px solid var(--warning);
  }

  .qf-toast-error {
    border-left: 3px solid var(--danger);
  }

  .qf-toast-info {
    border-left: 3px solid var(--info);
  }

  .qf-toast-msg {
    flex: 1;
    font-size: 12px;
    word-break: break-word;
  }
</style>
