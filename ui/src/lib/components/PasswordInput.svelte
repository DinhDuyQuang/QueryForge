<script lang="ts">
  import IconButton from './IconButton.svelte';

  interface Props {
    value?: string;
    label?: string;
    placeholder?: string;
    disabled?: boolean;
    id?: string;
  }

  let { value = $bindable(''), label, placeholder = '', disabled = false, id }: Props = $props();

  let revealed = $state(false);
  const generatedId = `qf-pwd-${Math.random().toString(36).slice(2, 8)}`;
  const inputId = $derived(id ?? generatedId);
</script>

<div class="qf-field">
  {#if label}
    <label class="qf-label" for={inputId}>{label}</label>
  {/if}
  <div class="qf-pwd-wrap">
    <input
      id={inputId}
      type={revealed ? 'text' : 'password'}
      bind:value
      {placeholder}
      {disabled}
      autocomplete="off"
      class="qf-input"
    />
    <IconButton
      icon={revealed ? 'eye-off' : 'eye'}
      label={revealed ? 'Hide password' : 'Show password'}
      size={14}
      onclick={() => (revealed = !revealed)}
    />
  </div>
</div>

<style>
  .qf-field {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
  }

  .qf-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-muted);
  }

  .qf-pwd-wrap {
    display: flex;
    align-items: center;
    gap: var(--qf-space-1);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background-color: var(--bg-app);
    padding-right: var(--qf-space-1);
  }

  .qf-pwd-wrap:focus-within {
    border-color: var(--accent);
  }

  .qf-input {
    flex: 1;
    height: var(--input-h);
    border: none;
    background: transparent;
    padding: 0 var(--qf-space-4);
    outline: none;
    color: var(--fg-default);
  }
</style>
