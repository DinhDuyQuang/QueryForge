<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';

  interface Props extends HTMLButtonAttributes {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'sm' | 'md';
    icon?: IconName;
    loading?: boolean;
    children?: Snippet;
  }

  let {
    variant = 'secondary',
    size = 'md',
    icon,
    loading = false,
    disabled = false,
    type = 'button',
    class: className = '',
    children,
    ...rest
  }: Props = $props();
</script>

<button
  {type}
  class="qf-btn qf-btn-{variant} qf-btn-{size} {className}"
  disabled={disabled || loading}
  aria-busy={loading ? 'true' : undefined}
  {...rest}
>
  {#if loading}
    <Icon name="loading" size={14} spin />
  {:else if icon}
    <Icon name={icon} size={14} />
  {/if}
  {#if children}
    <span class="qf-btn-label">{@render children()}</span>
  {/if}
</button>

<style>
  .qf-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--qf-space-3);
    height: var(--btn-h);
    padding: 0 var(--qf-space-5);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid transparent;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
    transition:
      background-color 120ms ease,
      border-color 120ms ease,
      opacity 120ms ease;
  }

  .qf-btn-sm {
    height: calc(var(--btn-h) - 4px);
    padding: 0 var(--qf-space-4);
    font-size: 12px;
  }

  .qf-btn-primary {
    background-color: var(--accent);
    color: var(--fg-on-accent);
  }

  .qf-btn-primary:hover:not(:disabled) {
    background-color: var(--accent-hover);
  }

  .qf-btn-secondary {
    background-color: var(--bg-elevated);
    color: var(--fg-default);
    border-color: var(--border);
  }

  .qf-btn-secondary:hover:not(:disabled) {
    background-color: var(--bg-hover);
    border-color: var(--border-strong);
  }

  .qf-btn-ghost {
    background-color: transparent;
    color: var(--fg-default);
  }

  .qf-btn-ghost:hover:not(:disabled) {
    background-color: var(--bg-hover);
  }

  .qf-btn-danger {
    background-color: var(--danger);
    color: var(--fg-on-accent);
  }

  .qf-btn-danger:hover:not(:disabled) {
    opacity: 0.9;
  }

  .qf-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
