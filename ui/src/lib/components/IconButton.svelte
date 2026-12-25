<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';

  interface Props extends HTMLButtonAttributes {
    icon: IconName;
    label: string;
    size?: number;
    active?: boolean;
  }

  let {
    icon,
    label,
    size = 16,
    active = false,
    type = 'button',
    class: className = '',
    ...rest
  }: Props = $props();
</script>

<button
  {type}
  class="qf-icon-btn {active ? 'is-active' : ''} {className}"
  aria-label={label}
  title={label}
  {...rest}
>
  <Icon name={icon} {size} />
</button>

<style>
  .qf-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--btn-h);
    height: var(--btn-h);
    padding: 0;
    border: var(--qf-border-width) solid transparent;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-muted);
    cursor: pointer;
    transition:
      background-color 120ms ease,
      color 120ms ease;
  }

  .qf-icon-btn:hover:not(:disabled) {
    background-color: var(--bg-hover);
    color: var(--fg-default);
  }

  .qf-icon-btn.is-active {
    background-color: var(--bg-active);
    color: var(--accent);
  }

  .qf-icon-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
