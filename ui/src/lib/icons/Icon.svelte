<script lang="ts">
  import { ICONS, type IconName, type SvgPrimitive } from './icons';

  interface Props {
    name: IconName;
    size?: number;
    spin?: boolean;
    class?: string;
    label?: string;
  }

  let { name, size = 16, spin = false, class: className = '', label }: Props = $props();

  const primitives: readonly SvgPrimitive[] = $derived(ICONS[name]);
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  width={size}
  height={size}
  viewBox="0 0 16 16"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  class="qf-icon {spin ? 'qf-icon-spin' : ''} {className}"
  aria-hidden={label ? undefined : 'true'}
  aria-label={label}
  role={label ? 'img' : undefined}
>
  {#each primitives as p, idx (idx)}
    {#if p.tag === 'path'}
      <path d={p.d} fill={p.fill ? 'currentColor' : 'none'} />
    {:else if p.tag === 'circle'}
      <circle cx={p.cx} cy={p.cy} r={p.r} fill={p.fill ? 'currentColor' : 'none'} />
    {:else if p.tag === 'rect'}
      <rect x={p.x} y={p.y} width={p.width} height={p.height} rx={p.rx ?? 0} />
    {:else if p.tag === 'line'}
      <line x1={p.x1} y1={p.y1} x2={p.x2} y2={p.y2} />
    {:else if p.tag === 'polyline'}
      <polyline points={p.points} />
    {/if}
  {/each}
</svg>

<style>
  .qf-icon {
    display: inline-block;
    flex-shrink: 0;
    vertical-align: middle;
  }

  .qf-icon-spin {
    animation: qf-spin 0.9s linear infinite;
  }

  @keyframes qf-spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }
</style>
