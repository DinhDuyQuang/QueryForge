<script lang="ts">
  interface Props {
    checked: boolean;
    label?: string;
    disabled?: boolean;
    onchange?: (checked: boolean) => void;
  }

  let { checked = $bindable(), label, disabled = false, onchange }: Props = $props();

  function handleChange(event: Event): void {
    const next = (event.currentTarget as HTMLInputElement).checked;
    checked = next;
    onchange?.(next);
  }
</script>

<label class="qf-checkbox {disabled ? 'is-disabled' : ''}">
  <input type="checkbox" {checked} {disabled} onchange={handleChange} />
  {#if label}
    <span>{label}</span>
  {/if}
</label>

<style>
  .qf-checkbox {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-3);
    cursor: pointer;
    color: var(--fg-default);
  }

  .qf-checkbox.is-disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 14px;
    height: 14px;
    margin: 0;
  }
</style>
