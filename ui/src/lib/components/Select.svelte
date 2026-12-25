<script lang="ts">
  export interface SelectOption {
    value: string;
    label: string;
    disabled?: boolean;
  }

  interface Props {
    value: string;
    options: readonly SelectOption[];
    label?: string;
    disabled?: boolean;
    id?: string;
    onchange?: (value: string) => void;
  }

  let { value = $bindable(), options, label, disabled = false, id, onchange }: Props = $props();

  const generatedId = `qf-select-${Math.random().toString(36).slice(2, 8)}`;
  const selectId = $derived(id ?? generatedId);

  function handleChange(event: Event): void {
    const next = (event.currentTarget as HTMLSelectElement).value;
    value = next;
    onchange?.(next);
  }
</script>

<div class="qf-field">
  {#if label}
    <label class="qf-label" for={selectId}>{label}</label>
  {/if}
  <select id={selectId} {value} {disabled} class="qf-select" onchange={handleChange}>
    {#each options as opt (opt.value)}
      <option value={opt.value} disabled={opt.disabled}>{opt.label}</option>
    {/each}
  </select>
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

  .qf-select {
    height: var(--input-h);
    padding: 0 var(--qf-space-4);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-app);
    color: var(--fg-default);
    outline: none;
  }

  .qf-select:focus {
    border-color: var(--accent);
  }
</style>
