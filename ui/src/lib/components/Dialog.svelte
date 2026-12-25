<script lang="ts">
  import type { Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';

  interface Props {
    open: boolean;
    title: string;
    width?: string;
    onClose?: () => void;
    children: Snippet;
    footer?: Snippet;
  }

  let { open = $bindable(), title, width = '520px', onClose, children, footer }: Props = $props();

  let panelEl = $state<HTMLDivElement | null>(null);

  function close(): void {
    open = false;
    onClose?.();
  }

  function handleKeyDown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }

  $effect(() => {
    if (open && panelEl) {
      const focusable = panelEl.querySelector<HTMLElement>(
        'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
      );
      (focusable ?? panelEl).focus();
    }
  });
</script>

{#if open}
  <div
    class="qf-dialog-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) close();
    }}
    onkeydown={handleKeyDown}
  >
    <div
      bind:this={panelEl}
      class="qf-dialog"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      tabindex="-1"
      style:width
    >
      <header class="qf-dialog-header">
        <h2 class="qf-dialog-title">{title}</h2>
        <IconButton icon="close" label="Close" size={14} onclick={close} />
      </header>
      <div class="qf-dialog-body">
        {@render children()}
      </div>
      {#if footer}
        <footer class="qf-dialog-footer">
          {@render footer()}
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .qf-dialog-backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--qf-space-6);
    background-color: rgba(0, 0, 0, 0.55);
    z-index: var(--qf-z-modal);
  }

  .qf-dialog {
    max-width: 95vw;
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    background-color: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border-strong);
    border-radius: var(--radius-panel);
    box-shadow: var(--qf-shadow-lg);
    overflow: hidden;
    outline: none;
  }

  .qf-dialog-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--qf-space-4) var(--qf-space-5);
    border-bottom: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
  }

  .qf-dialog-title {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .qf-dialog-body {
    padding: var(--qf-space-5);
    overflow-y: auto;
    flex: 1;
  }

  .qf-dialog-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--qf-space-3);
    padding: var(--qf-space-4) var(--qf-space-5);
    border-top: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
  }
</style>
