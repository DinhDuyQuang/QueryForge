<script lang="ts">
  import { Background, Controls, MiniMap, SvelteFlow, type Edge, type Node } from '@xyflow/svelte';
  import '@xyflow/svelte/dist/style.css';
  import { save } from '@tauri-apps/plugin-dialog';
  import { SvelteSet } from 'svelte/reactivity';
  import {
    Button,
    Checkbox,
    ContextMenu,
    EmptyState,
    Input,
    Select,
    pushToast,
    type ContextMenuItem,
  } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { DiagramGraph } from '../ipc/bindings/DiagramGraph';
  import type { DiagramLayoutRecord } from '../ipc/bindings/DiagramLayoutRecord';
  import type { DiagramTable } from '../ipc/bindings/DiagramTable';
  import type { SessionSummary } from '../ipc/bindings/SessionSummary';
  import { normalizeAppError } from '../ipc/client';
  import {
    diagramDeleteLayout,
    diagramExportFile,
    diagramListLayouts,
    diagramLoadGraph,
    diagramSaveLayout,
  } from '../ipc/diagram';
  import { metaListSchemas } from '../ipc/meta';
  import { buildDiagramSvg, computeGridPositions, runElkLayoutInWorker } from './layout-client';
  import TableNode from './TableNode.svelte';

  interface Props {
    session: SessionSummary | null;
    onOpenSqlQuery: (sql: string, title?: string) => void;
    onOpenTableInspector: (schema: string, table: string) => void;
    onAlterTable: (schema: string, table: string) => void;
  }

  let { session, onOpenSqlQuery, onOpenTableInspector, onAlterTable }: Props = $props();

  const nodeTypes = { table: TableNode };

  let availableSchemas = $state<string[]>([]);
  let selectedSchemas = $state<string[]>([]);
  let graph = $state<DiagramGraph | null>(null);
  let savedLayouts = $state<DiagramLayoutRecord[]>([]);
  let layoutName = $state('Default');
  let layoutMode = $state<'auto' | 'grid' | 'saved'>('auto');
  let positions = $state<Record<string, { x: number; y: number }>>({});
  let newTableIds = $state<string[]>([]);

  let loading = $state(false);
  let layoutAbort: AbortController | null = null;
  let searchQuery = $state('');
  let hideIsolated = $state(false);
  let onlyNeighbors = $state(false);
  let selectedTableId = $state<string | null>(null);
  let hoveredEdgeId = $state<string | null>(null);

  let nodes = $state.raw<Node[]>([]);
  let edges = $state.raw<Edge[]>([]);

  // Context menu state
  let ctxOpen = $state(false);
  let ctxX = $state(0);
  let ctxY = $state(0);
  let ctxTable = $state<DiagramTable | null>(null);

  const sessionId = $derived(session?.session_id ?? '');
  const connectionId = $derived(session?.connection_id ?? '');

  async function initSchemasAndLayouts(): Promise<void> {
    if (!sessionId) {
      availableSchemas = [];
      selectedSchemas = [];
      graph = null;
      savedLayouts = [];
      return;
    }
    try {
      const [schemas, layouts] = await Promise.all([
        metaListSchemas(sessionId, false),
        connectionId ? diagramListLayouts(connectionId).catch(() => []) : Promise.resolve([]),
      ]);
      availableSchemas = schemas.map((s) => s.name);
      savedLayouts = layouts;
      if (selectedSchemas.length === 0 && availableSchemas.length > 0) {
        const def = session?.default_schema;
        selectedSchemas =
          def && availableSchemas.includes(def) ? [def] : [availableSchemas[0] ?? ''];
        await loadDiagram();
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  $effect(() => {
    void sessionId;
    selectedSchemas = [];
    graph = null;
    void initSchemasAndLayouts();
  });

  async function loadDiagram(): Promise<void> {
    if (!sessionId || selectedSchemas.length === 0) return;
    loading = true;
    layoutAbort?.abort();
    layoutAbort = new AbortController();
    try {
      const g = await diagramLoadGraph(sessionId, selectedSchemas);
      graph = g;

      const existingSaved = savedLayouts.find((l) => l.name === layoutName);
      if (layoutMode === 'saved' && existingSaved) {
        const parsed = JSON.parse(existingSaved.layout_json) as {
          positions?: Record<string, { x: number; y: number }>;
        };
        const savedPos = parsed.positions ?? {};
        const nextPos: Record<string, { x: number; y: number }> = {};
        const added: string[] = [];
        let extraIdx = 0;
        for (const tbl of g.tables) {
          if (savedPos[tbl.id]) {
            nextPos[tbl.id] = savedPos[tbl.id]!;
          } else {
            added.push(tbl.id);
            nextPos[tbl.id] = { x: (extraIdx % 4) * 270, y: -180 - Math.floor(extraIdx / 4) * 160 };
            extraIdx++;
          }
        }
        positions = nextPos;
        newTableIds = added;
      } else if (layoutMode === 'grid') {
        positions = computeGridPositions(g.tables);
        newTableIds = [];
      } else {
        const res = await runElkLayoutInWorker(g, layoutAbort.signal);
        positions = res.positions;
        newTableIds = [];
      }
    } catch (err) {
      if ((err as Error).message !== 'Layout cancelled') {
        pushToast(translateError(normalizeAppError(err)), 'error');
      }
    } finally {
      loading = false;
    }
  }

  function cancelLayout(): void {
    layoutAbort?.abort();
    loading = false;
  }

  // Recompute SvelteFlow nodes & edges whenever graph/positions/filters change
  $effect(() => {
    if (!graph) {
      nodes = [];
      edges = [];
      return;
    }

    const connectedSet = new SvelteSet<string>();
    for (const e of graph.edges) {
      connectedSet.add(`${e.source_schema}.${e.source_table}`);
      connectedSet.add(`${e.target_schema}.${e.target_table}`);
    }

    const neighborSet = new SvelteSet<string>();
    if (onlyNeighbors && selectedTableId) {
      neighborSet.add(selectedTableId);
      for (const e of graph.edges) {
        const s = `${e.source_schema}.${e.source_table}`;
        const d = `${e.target_schema}.${e.target_table}`;
        if (s === selectedTableId) neighborSet.add(d);
        if (d === selectedTableId) neighborSet.add(s);
      }
    }

    const hoveredTables = new SvelteSet<string>();
    if (hoveredEdgeId) {
      const he = graph.edges.find((e) => e.id === hoveredEdgeId);
      if (he) {
        hoveredTables.add(`${he.source_schema}.${he.source_table}`);
        hoveredTables.add(`${he.target_schema}.${he.target_table}`);
      }
    }

    const q = searchQuery.trim().toLowerCase();
    const visibleTables = graph.tables.filter((tbl) => {
      if (hideIsolated && !connectedSet.has(tbl.id)) return false;
      if (onlyNeighbors && selectedTableId && !neighborSet.has(tbl.id)) return false;
      return true;
    });
    const visibleSet = new SvelteSet(visibleTables.map((t) => t.id));
    const newSet = new SvelteSet(newTableIds);

    nodes = visibleTables.map((tbl) => ({
      id: tbl.id,
      type: 'table',
      position: positions[tbl.id] ?? { x: 0, y: 0 },
      data: {
        table: tbl,
        highlighted:
          (q.length > 0 && tbl.name.toLowerCase().includes(q)) ||
          selectedTableId === tbl.id ||
          hoveredTables.has(tbl.id),
        isNew: newSet.has(tbl.id),
        onContextMenu: (ev: MouseEvent, tObj: DiagramTable) => {
          ctxTable = tObj;
          ctxX = ev.clientX;
          ctxY = ev.clientY;
          ctxOpen = true;
        },
      },
    }));

    edges = graph.edges
      .filter((e) => {
        const s = `${e.source_schema}.${e.source_table}`;
        const d = `${e.target_schema}.${e.target_table}`;
        return visibleSet.has(s) && visibleSet.has(d);
      })
      .map((e) => ({
        id: e.id,
        source: `${e.source_schema}.${e.source_table}`,
        target: `${e.target_schema}.${e.target_table}`,
        type: 'smoothstep',
        animated: hoveredEdgeId === e.id,
        label:
          e.cardinality === 'one_to_one'
            ? e.is_optional
              ? '0..1 : 1'
              : '1 : 1'
            : e.is_optional
              ? '0..n : 1'
              : 'n : 1',
      }));
  });

  async function saveCurrentLayout(): Promise<void> {
    if (!connectionId || !graph) return;
    const currentPositions: Record<string, { x: number; y: number }> = { ...positions };
    for (const n of nodes) {
      currentPositions[n.id] = n.position;
    }
    const rec: DiagramLayoutRecord = {
      id:
        savedLayouts.find((l) => l.name === layoutName)?.id ?? `diag-${connectionId}-${Date.now()}`,
      connection_id: connectionId,
      name: layoutName.trim() || 'Default',
      layout_json: JSON.stringify({
        schemas: selectedSchemas,
        positions: currentPositions,
      }),
      updated_at: new Date().toISOString(),
    };
    try {
      await diagramSaveLayout(rec);
      savedLayouts = await diagramListLayouts(connectionId);
      pushToast(t('diagram.layoutSaved'), 'success');
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  async function exportSvg(): Promise<void> {
    if (!graph) return;
    const path = await save({
      defaultPath: `${selectedSchemas[0] ?? 'diagram'}.svg`,
      filters: [{ name: 'SVG', extensions: ['svg'] }],
    });
    if (!path) return;
    const svg = buildDiagramSvg(graph, positions);
    await diagramExportFile(path, false, svg);
    pushToast(t('diagram.exported'), 'success');
  }

  async function exportPng(scale: 1 | 2): Promise<void> {
    if (!graph) return;
    const path = await save({
      defaultPath: `${selectedSchemas[0] ?? 'diagram'}-${scale}x.png`,
      filters: [{ name: 'PNG', extensions: ['png'] }],
    });
    if (!path) return;
    const svg = buildDiagramSvg(graph, positions);
    const img = new Image();
    const blob = new Blob([svg], { type: 'image/svg+xml;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    img.onload = async () => {
      const canvas = document.createElement('canvas');
      canvas.width = img.width * scale;
      canvas.height = img.height * scale;
      const ctx = canvas.getContext('2d');
      if (ctx) {
        ctx.scale(scale, scale);
        ctx.drawImage(img, 0, 0);
        const dataUrl = canvas.toDataURL('image/png');
        const b64 = dataUrl.split(',')[1] ?? '';
        await diagramExportFile(path, true, b64);
        pushToast(t('diagram.exported'), 'success');
      }
      URL.revokeObjectURL(url);
    };
    img.src = url;
  }

  function buildNodeMenuItems(): ContextMenuItem[] {
    if (!ctxTable) return [];
    const tbl = ctxTable;
    return [
      {
        id: 'select',
        label: t('schema.ctxSelectRows'),
        action: () =>
          onOpenSqlQuery(`SELECT * FROM \`${tbl.schema}\`.\`${tbl.name}\` LIMIT 1000;`, tbl.name),
      },
      {
        id: 'inspect',
        label: t('schema.ctxTableInspector'),
        action: () => onOpenTableInspector(tbl.schema, tbl.name),
      },
      {
        id: 'alter',
        label: t('schema.ctxAlterTable'),
        action: () => onAlterTable(tbl.schema, tbl.name),
      },
      {
        id: 'copy',
        label: t('schema.ctxCopyName'),
        action: () => {
          void navigator.clipboard?.writeText(`\`${tbl.schema}\`.\`${tbl.name}\``);
          pushToast(t('schema.copiedToClipboard'), 'info');
        },
      },
    ];
  }
</script>

<div class="qf-diagram-ws">
  {#if !session}
    <EmptyState
      icon="diagram"
      title={t('diagram.noSessionTitle')}
      description={t('diagram.noSessionDesc')}
    />
  {:else}
    <header class="qf-diag-toolbar">
      <div class="qf-diag-group">
        <div class="qf-diag-schemas">
          {#each availableSchemas as s (s)}
            <Checkbox
              checked={selectedSchemas.includes(s)}
              label={s}
              onchange={(c) => {
                if (c) selectedSchemas = [...selectedSchemas, s];
                else selectedSchemas = selectedSchemas.filter((x) => x !== s);
              }}
            />
          {/each}
        </div>
        <Button variant="primary" size="sm" icon="refresh" onclick={() => void loadDiagram()}>
          {t('diagram.load')}
        </Button>
        {#if loading}
          <Button variant="danger" size="sm" onclick={cancelLayout}>{t('common.cancel')}</Button>
        {/if}
      </div>

      <div class="qf-diag-group">
        <Select
          bind:value={layoutMode}
          options={[
            { value: 'auto', label: 'ELK Auto' },
            { value: 'grid', label: 'Grid' },
            { value: 'saved', label: 'Saved' },
          ]}
          onchange={() => void loadDiagram()}
        />
        <Input bind:value={searchQuery} placeholder={t('diagram.findTable')} />
        <Checkbox bind:checked={hideIsolated} label={t('diagram.hideIsolated')} />
        <Checkbox bind:checked={onlyNeighbors} label={t('diagram.onlyNeighbors')} />
      </div>

      <div class="qf-diag-group">
        <Input bind:value={layoutName} placeholder="Layout name" />
        <Button variant="secondary" size="sm" onclick={() => void saveCurrentLayout()}>
          {t('diagram.saveLayout')}
        </Button>
        {#if savedLayouts.length > 0}
          <Button
            variant="ghost"
            size="sm"
            onclick={() => {
              const first = savedLayouts[0];
              if (first) {
                void diagramDeleteLayout(first.id).then(async () => {
                  savedLayouts = await diagramListLayouts(connectionId);
                });
              }
            }}
          >
            {t('common.delete')}
          </Button>
        {/if}
        <Button variant="ghost" size="sm" onclick={() => void exportSvg()}>SVG</Button>
        <Button variant="ghost" size="sm" onclick={() => void exportPng(1)}>PNG 1×/2×</Button>
      </div>
    </header>

    <div class="qf-diag-canvas">
      {#if loading}
        <div class="qf-diag-overlay">
          <Icon name="loading" size={18} spin />
          <span>{t('diagram.layoutRunning')}</span>
        </div>
      {/if}
      <SvelteFlow
        bind:nodes
        bind:edges
        {nodeTypes}
        fitView
        onlyRenderVisibleElements={true}
        onnodeclick={(e) => {
          selectedTableId = e.node.id;
        }}
        onedgepointerenter={(e) => {
          hoveredEdgeId = e.edge.id;
        }}
        onedgepointerleave={() => {
          hoveredEdgeId = null;
        }}
      >
        <Background />
        <Controls />
        <MiniMap />
      </SvelteFlow>
    </div>
  {/if}
</div>

<ContextMenu
  open={ctxOpen}
  x={ctxX}
  y={ctxY}
  items={buildNodeMenuItems()}
  onClose={() => (ctxOpen = false)}
/>

<style>
  .qf-diagram-ws {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: var(--bg-base);
  }
  .qf-diag-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .qf-diag-group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .qf-diag-schemas {
    display: flex;
    gap: 8px;
    max-width: 320px;
    overflow-x: auto;
  }
  .qf-diag-canvas {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .qf-diag-overlay {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    background: rgba(0, 0, 0, 0.25);
    color: var(--text-primary);
    font-size: var(--text-sm);
  }
</style>
