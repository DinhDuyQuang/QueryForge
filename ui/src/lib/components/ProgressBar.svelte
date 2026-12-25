<script lang="ts">
  interface Props {
    value?: number;
    max?: number;
    indeterminate?: boolean;
    label?: string;
  }

  let { value = 0, max = 100, indeterminate = false, label }: Props = $props();
  const pct = $derived(max > 0 ? Math.max(0, Math.min(100, (value / max) * 100)) : 0);
</script>

<div
  class="qf-progress"
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={max}
  aria-valuenow={indeterminate ? undefined : value}
>
  <div
    class="qf-progress-bar {indeterminate ? 'is-indeterminate' : ''}"
    style:width={indeterminate ? '40%' : `${pct}%`}
  ></div>
</div>

<style>
  .qf-progress {
    width: 100%;
    height: 6px;
    background-color: var(--bg-elevated);
    border-radius: var(--qf-radius-full);
    overflow: hidden;
  }

  .qf-progress-bar {
    height: 100%;
    background-color: var(--accent);
    transition: width 150ms ease;
  }

  .qf-progress-bar.is-indeterminate {
    animation: qf-indeterminate 1.2s ease-in-out infinite;
  }

  @keyframes qf-indeterminate {
    0% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(350%);
    }
  }
</style>
