<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    value?: string;
    label?: string;
    error?: string;
    monospace?: boolean;
  }

  let {
    value = $bindable(''),
    label,
    error,
    monospace = false,
    id,
    class: className = '',
    ...rest
  }: Props = $props();

  const generatedId = `qf-input-${Math.random().toString(36).slice(2, 8)}`;
  const inputId = $derived(id ?? generatedId);
</script>

<div class="qf-field {className}">
  {#if label}
    <label class="qf-label" for={inputId}>{label}</label>
  {/if}
  <input
    id={inputId}
    bind:value
    class="qf-input {monospace ? 'is-mono' : ''} {error ? 'has-error' : ''}"
    aria-invalid={error ? 'true' : undefined}
    {...rest}
  />
  {#if error}
    <span class="qf-error">{error}</span>
  {/if}
</div>

<style>
  .qf-field {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
    width: 100%;
  }

  .qf-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-muted);
  }

  .qf-input {
    height: var(--input-h);
    width: 100%;
    padding: 0 var(--qf-space-4);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-app);
    color: var(--fg-default);
    outline: none;
    transition: border-color 120ms ease;
  }

  .qf-input.is-mono {
    font-family: var(--editor-font-family);
  }

  .qf-input:focus {
    border-color: var(--accent);
  }

  .qf-input.has-error {
    border-color: var(--danger);
  }

  .qf-input:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .qf-error {
    font-size: 11px;
    color: var(--danger);
  }
</style>
