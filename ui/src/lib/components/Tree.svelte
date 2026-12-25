<script lang="ts">
  import { SvelteMap, SvelteSet } from 'svelte/reactivity';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';

  export interface TreeNodeData {
    id: string;
    label: string;
    icon?: IconName;
    hasChildren?: boolean;
    children?: readonly TreeNodeData[];
  }

  interface FlatTreeRow {
    node: TreeNodeData;
    depth: number;
    expanded: boolean;
    loading: boolean;
  }

  interface Props {
    nodes: readonly TreeNodeData[];
    selectedId?: string | null;
    rowHeight?: number;
    viewportHeight?: number;
    loadChildren?: (node: TreeNodeData) => Promise<readonly TreeNodeData[]>;
    onSelect?: (node: TreeNodeData) => void;
    onActivate?: (node: TreeNodeData) => void;
  }

  let {
    nodes,
    selectedId = $bindable(null),
    rowHeight = 22,
    viewportHeight = 360,
    loadChildren,
    onSelect,
    onActivate,
  }: Props = $props();

  const expandedIds = new SvelteSet<string>();
  const loadingIds = new SvelteSet<string>();
  const loadedChildren = new SvelteMap<string, readonly TreeNodeData[]>();
  let scrollTop = $state(0);

  const flatRows = $derived.by(() => {
    const out: FlatTreeRow[] = [];
    const visit = (list: readonly TreeNodeData[], depth: number): void => {
      for (const node of list) {
        const expanded = expandedIds.has(node.id);
        const loading = loadingIds.has(node.id);
        out.push({ node, depth, expanded, loading });
        if (expanded) {
          const kids = loadedChildren.get(node.id) ?? node.children ?? [];
          if (kids.length > 0) {
            visit(kids, depth + 1);
          }
        }
      }
    };
    visit(nodes, 0);
    return out;
  });

  const totalHeight = $derived(flatRows.length * rowHeight);
  const startIndex = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - 6));
  const visibleCount = $derived(Math.ceil(viewportHeight / rowHeight) + 12);
  const endIndex = $derived(Math.min(flatRows.length, startIndex + visibleCount));
  const visibleRows = $derived(flatRows.slice(startIndex, endIndex));
  const offsetY = $derived(startIndex * rowHeight);

  async function toggleExpand(node: TreeNodeData): Promise<void> {
    if (expandedIds.has(node.id)) {
      expandedIds.delete(node.id);
      return;
    }

    expandedIds.add(node.id);

    if (
      node.hasChildren &&
      !node.children?.length &&
      !loadedChildren.has(node.id) &&
      loadChildren
    ) {
      loadingIds.add(node.id);
      try {
        const children = await loadChildren(node);
        loadedChildren.set(node.id, children);
      } finally {
        loadingIds.delete(node.id);
      }
    }
  }

  function handleKeyDown(event: KeyboardEvent): void {
    if (flatRows.length === 0) return;
    const currentIdx = flatRows.findIndex((r) => r.node.id === selectedId);

    if (event.key === 'ArrowDown') {
      event.preventDefault();
      const next = flatRows[Math.min(flatRows.length - 1, currentIdx + 1)];
      if (next) {
        selectedId = next.node.id;
        onSelect?.(next.node);
      }
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      const prev = flatRows[Math.max(0, currentIdx - 1)];
      if (prev) {
        selectedId = prev.node.id;
        onSelect?.(prev.node);
      }
    } else if (event.key === 'ArrowRight' && currentIdx >= 0) {
      const row = flatRows[currentIdx]!;
      if ((row.node.hasChildren || row.node.children?.length) && !row.expanded) {
        event.preventDefault();
        void toggleExpand(row.node);
      }
    } else if (event.key === 'ArrowLeft' && currentIdx >= 0) {
      const row = flatRows[currentIdx]!;
      if (row.expanded) {
        event.preventDefault();
        void toggleExpand(row.node);
      }
    } else if (event.key === 'Enter' && currentIdx >= 0) {
      event.preventDefault();
      onActivate?.(flatRows[currentIdx]!.node);
    }
  }
</script>

<div
  class="qf-tree"
  role="tree"
  tabindex="0"
  style:height="{viewportHeight}px"
  onscroll={(e) => (scrollTop = (e.currentTarget as HTMLDivElement).scrollTop)}
  onkeydown={handleKeyDown}
>
  <div class="qf-tree-spacer" style:height="{totalHeight}px">
    <div class="qf-tree-window" style:transform="translateY({offsetY}px)">
      {#each visibleRows as row (row.node.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div
          role="treeitem"
          aria-level={row.depth + 1}
          aria-expanded={row.node.hasChildren || row.node.children?.length
            ? row.expanded
            : undefined}
          aria-selected={row.node.id === selectedId}
          tabindex="-1"
          class="qf-tree-row {row.node.id === selectedId ? 'is-selected' : ''}"
          style:height="{rowHeight}px"
          style:padding-left="{row.depth * 14 + 6}px"
          onclick={() => {
            selectedId = row.node.id;
            onSelect?.(row.node);
          }}
          ondblclick={() => {
            if (row.node.hasChildren || row.node.children?.length) void toggleExpand(row.node);
            onActivate?.(row.node);
          }}
        >
          <button
            type="button"
            class="qf-tree-twist"
            aria-label={row.expanded ? 'Collapse' : 'Expand'}
            disabled={!(row.node.hasChildren || row.node.children?.length)}
            onclick={(e) => {
              e.stopPropagation();
              if (row.node.hasChildren || row.node.children?.length) void toggleExpand(row.node);
            }}
          >
            {#if row.loading}
              <Icon name="loading" size={12} spin />
            {:else if row.node.hasChildren || row.node.children?.length}
              <Icon name={row.expanded ? 'chevron-down' : 'chevron-right'} size={12} />
            {/if}
          </button>
          {#if row.node.icon}
            <Icon name={row.node.icon} size={14} />
          {/if}
          <span class="qf-tree-label">{row.node.label}</span>
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .qf-tree {
    overflow-y: auto;
    position: relative;
    outline: none;
  }

  .qf-tree-spacer {
    position: relative;
    width: 100%;
  }

  .qf-tree-window {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
  }

  .qf-tree-row {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding-right: var(--qf-space-4);
    cursor: pointer;
    color: var(--fg-default);
    white-space: nowrap;
  }

  .qf-tree-row:hover {
    background-color: var(--bg-hover);
  }

  .qf-tree-row.is-selected {
    background-color: var(--selection);
  }

  .qf-tree-twist {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--fg-muted);
    cursor: pointer;
  }

  .qf-tree-twist:disabled {
    cursor: default;
  }

  .qf-tree-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
