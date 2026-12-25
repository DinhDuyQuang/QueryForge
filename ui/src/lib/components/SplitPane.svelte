<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    direction?: 'horizontal' | 'vertical';
    size: number;
    minSize?: number;
    maxSize?: number;
    collapsed?: boolean;
    primarySide?: 'first' | 'second';
    onResize?: (nextSize: number) => void;
    onToggleCollapse?: () => void;
    first: Snippet;
    second: Snippet;
  }

  let {
    direction = 'horizontal',
    size = $bindable(),
    minSize = 140,
    maxSize = 600,
    collapsed = false,
    primarySide = 'first',
    onResize,
    onToggleCollapse,
    first,
    second,
  }: Props = $props();

  let dragging = $state(false);
  let containerEl = $state<HTMLDivElement | null>(null);

  function startDrag(event: MouseEvent): void {
    event.preventDefault();
    dragging = true;
    const startPos = direction === 'horizontal' ? event.clientX : event.clientY;
    const startSize = size;

    const onMove = (moveEvent: MouseEvent): void => {
      const currentPos = direction === 'horizontal' ? moveEvent.clientX : moveEvent.clientY;
      const delta = primarySide === 'first' ? currentPos - startPos : startPos - currentPos;
      const clamped = Math.max(minSize, Math.min(maxSize, Math.round(startSize + delta)));
      size = clamped;
    };

    const onUp = (): void => {
      dragging = false;
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      onResize?.(size);
    };

    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }
</script>

<div bind:this={containerEl} class="qf-split qf-split-{direction} {dragging ? 'is-dragging' : ''}">
  {#if primarySide === 'first'}
    {#if !collapsed}
      <div
        class="qf-split-pane"
        style:width={direction === 'horizontal' ? `${size}px` : undefined}
        style:height={direction === 'vertical' ? `${size}px` : undefined}
      >
        {@render first()}
      </div>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="qf-splitter qf-splitter-{direction}"
      role="separator"
      aria-orientation={direction === 'horizontal' ? 'vertical' : 'horizontal'}
      tabindex="0"
      onmousedown={startDrag}
      ondblclick={() => onToggleCollapse?.()}
    ></div>
    <div class="qf-split-fill">
      {@render second()}
    </div>
  {:else}
    <div class="qf-split-fill">
      {@render first()}
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="qf-splitter qf-splitter-{direction}"
      role="separator"
      aria-orientation={direction === 'horizontal' ? 'vertical' : 'horizontal'}
      tabindex="0"
      onmousedown={startDrag}
      ondblclick={() => onToggleCollapse?.()}
    ></div>
    {#if !collapsed}
      <div
        class="qf-split-pane"
        style:width={direction === 'horizontal' ? `${size}px` : undefined}
        style:height={direction === 'vertical' ? `${size}px` : undefined}
      >
        {@render second()}
      </div>
    {/if}
  {/if}
</div>

<style>
  .qf-split {
    display: flex;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .qf-split-horizontal {
    flex-direction: row;
  }

  .qf-split-vertical {
    flex-direction: column;
  }

  .qf-split-pane {
    flex-shrink: 0;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .qf-split-fill {
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .qf-splitter {
    flex-shrink: 0;
    background-color: var(--border);
    transition: background-color 120ms ease;
  }

  .qf-splitter:hover,
  .qf-split.is-dragging .qf-splitter {
    background-color: var(--accent);
  }

  .qf-splitter-horizontal {
    width: 4px;
    cursor: col-resize;
  }

  .qf-splitter-vertical {
    height: 4px;
    cursor: row-resize;
  }
</style>
