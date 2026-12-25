<script lang="ts">
  interface Props {
    group: string;
    value: string;
    name: string;
    label?: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
  }

  let { group = $bindable(), value, name, label, disabled = false, onchange }: Props = $props();

  function handleChange(): void {
    group = value;
    onchange?.(value);
  }
</script>

<label class="qf-radio {disabled ? 'is-disabled' : ''}">
  <input type="radio" {name} {value} checked={group === value} {disabled} onchange={handleChange} />
  {#if label}
    <span>{label}</span>
  {/if}
</label>

<style>
  .qf-radio {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-3);
    cursor: pointer;
    color: var(--fg-default);
  }

  .qf-radio.is-disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  input[type='radio'] {
    accent-color: var(--accent);
    margin: 0;
  }
</style>
