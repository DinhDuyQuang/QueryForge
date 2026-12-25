<script lang="ts">
  interface Props {
    checked: boolean;
    label?: string;
    disabled?: boolean;
    onchange?: (checked: boolean) => void;
  }

  let { checked = $bindable(), label, disabled = false, onchange }: Props = $props();

  function toggle(): void {
    if (disabled) return;
    checked = !checked;
    onchange?.(checked);
  }
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label ?? 'Toggle'}
  {disabled}
  class="qf-switch-row"
  onclick={toggle}
>
  <span class="qf-switch {checked ? 'is-on' : ''}">
    <span class="qf-switch-thumb"></span>
  </span>
  {#if label}
    <span class="qf-switch-label">{label}</span>
  {/if}
</button>

<style>
  .qf-switch-row {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-4);
    border: none;
    background: transparent;
    padding: 0;
    cursor: pointer;
    color: var(--fg-default);
  }

  .qf-switch-row:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .qf-switch {
    position: relative;
    width: 32px;
    height: 18px;
    border-radius: var(--qf-radius-full);
    background-color: var(--border-strong);
    transition: background-color 140ms ease;
    flex-shrink: 0;
  }

  .qf-switch.is-on {
    background-color: var(--accent);
  }

  .qf-switch-thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 14px;
    height: 14px;
    border-radius: var(--qf-radius-full);
    background-color: var(--fg-on-accent);
    transition: transform 140ms ease;
  }

  .qf-switch.is-on .qf-switch-thumb {
    transform: translateX(14px);
  }
</style>
