<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';

  interface Props {
    items: readonly T[];
    itemHeight?: number;
    viewportHeight?: number;
    overscan?: number;
    row: Snippet<[T, number]>;
  }

  let { items, itemHeight = 22, viewportHeight = 320, overscan = 5, row }: Props = $props();

  let scrollTop = $state(0);

  const totalHeight = $derived(items.length * itemHeight);
  const startIndex = $derived(Math.max(0, Math.floor(scrollTop / itemHeight) - overscan));
  const visibleCount = $derived(Math.ceil(viewportHeight / itemHeight) + overscan * 2);
  const endIndex = $derived(Math.min(items.length, startIndex + visibleCount));
  const visibleItems = $derived(items.slice(startIndex, endIndex));
  const offsetY = $derived(startIndex * itemHeight);

  function handleScroll(event: Event): void {
    scrollTop = (event.currentTarget as HTMLDivElement).scrollTop;
  }
</script>

<div class="qf-vlist" style:height="{viewportHeight}px" onscroll={handleScroll}>
  <div class="qf-vlist-spacer" style:height="{totalHeight}px">
    <div class="qf-vlist-window" style:transform="translateY({offsetY}px)">
      {#each visibleItems as item, idx (startIndex + idx)}
        <div class="qf-vlist-row" style:height="{itemHeight}px">
          {@render row(item, startIndex + idx)}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .qf-vlist {
    overflow-y: auto;
    position: relative;
  }

  .qf-vlist-spacer {
    position: relative;
    width: 100%;
  }

  .qf-vlist-window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
  }

  .qf-vlist-row {
    display: flex;
    align-items: center;
  }
</style>
