<script lang="ts">
  interface Props {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    disabled?: boolean;
    id?: string;
    onchange?: (value: number) => void;
  }

  let {
    value = $bindable(),
    min,
    max,
    step = 1,
    label,
    disabled = false,
    id,
    onchange,
  }: Props = $props();

  const generatedId = `qf-num-${Math.random().toString(36).slice(2, 8)}`;
  const inputId = $derived(id ?? generatedId);

  function handleInput(event: Event): void {
    const raw = (event.currentTarget as HTMLInputElement).value;
    const parsed = Number(raw);
    if (!Number.isNaN(parsed)) {
      let clamped = parsed;
      if (min !== undefined) clamped = Math.max(min, clamped);
      if (max !== undefined) clamped = Math.min(max, clamped);
      value = clamped;
      onchange?.(clamped);
    }
  }
</script>

<div class="qf-field">
  {#if label}
    <label class="qf-label" for={inputId}>{label}</label>
  {/if}
  <input
    id={inputId}
    type="number"
    {value}
    {min}
    {max}
    {step}
    {disabled}
    class="qf-input"
    oninput={handleInput}
  />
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

  .qf-input {
    height: var(--input-h);
    padding: 0 var(--qf-space-4);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-app);
    color: var(--fg-default);
    outline: none;
  }

  .qf-input:focus {
    border-color: var(--accent);
  }
</style>
