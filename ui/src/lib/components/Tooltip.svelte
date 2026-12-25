<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    text: string;
    children: Snippet;
  }

  let { text, children }: Props = $props();
  let visible = $state(false);
</script>

<span
  class="qf-tooltip-wrap"
  role="presentation"
  onmouseenter={() => (visible = true)}
  onmouseleave={() => (visible = false)}
  onfocusin={() => (visible = true)}
  onfocusout={() => (visible = false)}
>
  {@render children()}
  {#if visible && text}
    <span class="qf-tooltip" role="tooltip">{text}</span>
  {/if}
</span>

<style>
  .qf-tooltip-wrap {
    position: relative;
    display: inline-flex;
  }

  .qf-tooltip {
    position: absolute;
    bottom: calc(100% + 6px);
    left: 50%;
    transform: translateX(-50%);
    padding: var(--qf-space-1) var(--qf-space-3);
    background-color: var(--bg-elevated);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border-strong);
    border-radius: var(--radius-control);
    box-shadow: var(--qf-shadow-sm);
    font-size: 11px;
    white-space: nowrap;
    pointer-events: none;
    z-index: var(--qf-z-tooltip);
  }
</style>
