<script lang="ts">
  import { Handle, Position } from '@xyflow/svelte';
  import Icon from '../icons/Icon.svelte';
  import type { DiagramTable } from '../ipc/bindings/DiagramTable';

  export interface TableNodeData extends Record<string, unknown> {
    table: DiagramTable;
    highlighted?: boolean;
    isNew?: boolean;
    onContextMenu?: (ev: MouseEvent, table: DiagramTable) => void;
  }

  interface Props {
    data: TableNodeData;
  }

  let { data }: Props = $props();
  let collapsed = $state(false);

  const visibleColumns = $derived(
    collapsed ? data.table.columns.filter((c) => c.is_pk || c.is_fk) : data.table.columns,
  );
</script>

<div
  class={`qf-dnode ${data.highlighted ? 'is-highlighted' : ''}`}
  role="group"
  oncontextmenu={(ev) => {
    ev.preventDefault();
    data.onContextMenu?.(ev, data.table);
  }}
>
  <Handle type="target" position={Position.Left} />
  <header class="qf-dnode-head">
    <div class="qf-dnode-title">
      <Icon name="table" size={13} />
      <span class="qf-dnode-schema">{data.table.schema}.</span>
      <span class="qf-dnode-name">{data.table.name}</span>
      {#if data.isNew}
        <span class="qf-dnode-new">new</span>
      {/if}
    </div>
    <button
      type="button"
      class="qf-dnode-toggle"
      title={collapsed ? 'Expand columns' : 'Show PK/FK only'}
      onclick={(e) => {
        e.stopPropagation();
        collapsed = !collapsed;
      }}
    >
      {collapsed ? '+' : '−'}
    </button>
  </header>

  <ul class="qf-dnode-cols">
    {#each visibleColumns as col (col.name)}
      <li class="qf-dnode-col">
        <span class="qf-col-icons">
          {#if col.is_pk}
            <Icon name="pk" size={11} />
          {:else if col.is_fk}
            <Icon name="fk" size={11} />
          {:else if col.is_unique}
            <Icon name="unique" size={11} />
          {:else}
            <span class="qf-dot"></span>
          {/if}
        </span>
        <span class="qf-col-name">{col.name}</span>
        <span class="qf-col-type">{col.column_type}</span>
        {#if !col.is_nullable}
          <span class="qf-col-nn">NN</span>
        {/if}
      </li>
    {/each}
  </ul>
  <Handle type="source" position={Position.Right} />
</div>

<style>
  .qf-dnode {
    width: 240px;
    background: var(--bg-surface);
    border: 1.5px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    font-size: 11px;
    color: var(--text-primary);
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.14);
  }
  .qf-dnode.is-highlighted {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  .qf-dnode-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 5px 8px;
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
  }
  .qf-dnode-title {
    display: flex;
    align-items: center;
    gap: 4px;
    overflow: hidden;
    font-weight: 600;
  }
  .qf-dnode-schema {
    color: var(--text-muted);
    font-weight: 400;
  }
  .qf-dnode-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qf-dnode-new {
    font-size: 9px;
    padding: 0 4px;
    border-radius: 3px;
    background: var(--accent);
    color: var(--bg-base);
  }
  .qf-dnode-toggle {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 13px;
    line-height: 1;
    padding: 0 3px;
  }
  .qf-dnode-cols {
    list-style: none;
    margin: 0;
    padding: 4px 0;
    max-height: 280px;
    overflow-y: auto;
  }
  .qf-dnode-col {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
  }
  .qf-col-icons {
    width: 13px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--accent);
    flex-shrink: 0;
  }
  .qf-dot {
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .qf-col-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qf-col-type {
    color: var(--text-muted);
    font-family: var(--font-mono);
    font-size: 10px;
  }
  .qf-col-nn {
    font-size: 9px;
    color: var(--status-warn);
  }
</style>
