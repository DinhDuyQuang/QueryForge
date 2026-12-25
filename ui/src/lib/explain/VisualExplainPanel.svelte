<script lang="ts">
  import { Button, EmptyState } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte';
  import type { PlanNode } from '../ipc/bindings/PlanNode';
  import type { QueryAnalysisReport } from '../ipc/bindings/QueryAnalysisReport';

  interface Props {
    report: QueryAnalysisReport | null;
    previousReport?: QueryAnalysisReport | null;
    loading?: boolean;
    onRerunCompare?: () => void;
    onReviewIndexDdl?: (ddl: string) => void;
  }

  let {
    report,
    previousReport = null,
    loading = false,
    onRerunCompare,
    onReviewIndexDdl,
  }: Props = $props();

  let subTab = $state<'visual' | 'tabular' | 'findings' | 'stats' | 'raw'>('visual');
  let selectedNode = $state<PlanNode | null>(null);

  interface LayoutBox {
    node: PlanNode;
    x: number;
    y: number;
    parentX?: number;
    parentY?: number;
  }

  const layoutBoxes = $derived.by((): { boxes: LayoutBox[]; width: number; height: number } => {
    if (!report?.root) return { boxes: [], width: 400, height: 180 };
    const boxes: LayoutBox[] = [];
    const BOX_W = 190;
    const BOX_H = 68;
    const GAP_X = 28;
    const GAP_Y = 44;

    let leafCounter = 0;

    function place(
      node: PlanNode,
      depth: number,
      px?: number,
      py?: number,
    ): { x: number; y: number } {
      const y = 20 + depth * (BOX_H + GAP_Y);
      if (node.children.length === 0) {
        const x = 20 + leafCounter * (BOX_W + GAP_X);
        leafCounter++;
        boxes.push({ node, x, y, parentX: px, parentY: py });
        return { x, y };
      }
      const childCoords: { x: number; y: number }[] = [];
      // Reserve parent position after placing children
      const placeholderIdx = boxes.length;
      boxes.push({ node, x: 0, y, parentX: px, parentY: py });
      for (const ch of node.children) {
        childCoords.push(place(ch, depth + 1, 0, y + BOX_H));
      }
      const firstX = childCoords[0]?.x ?? 20;
      const lastX = childCoords[childCoords.length - 1]?.x ?? firstX;
      const x = (firstX + lastX) / 2;
      const target = boxes[placeholderIdx];
      if (target) {
        target.x = x;
      }
      for (const b of boxes) {
        if (node.children.includes(b.node)) {
          b.parentX = x + BOX_W / 2;
        }
      }
      return { x, y };
    }

    place(report.root, 0);
    const maxX = boxes.reduce((m, b) => Math.max(m, b.x + BOX_W + 24), 480);
    const maxY = boxes.reduce((m, b) => Math.max(m, b.y + BOX_H + 24), 220);
    return { boxes, width: maxX, height: maxY };
  });

  function accessClass(accessType: string | null): string {
    const a = (accessType ?? '').toUpperCase();
    if (a === 'ALL' || a === 'INDEX') return 'tier-bad';
    if (a === 'RANGE' || a === 'INDEX_MERGE') return 'tier-warn';
    if (a === 'REF' || a === 'EQ_REF' || a === 'CONST' || a === 'SYSTEM') return 'tier-good';
    return 'tier-neutral';
  }

  function strokeWidth(rows: bigint | number | null): number {
    if (rows === null) return 1.5;
    const n = Number(rows);
    if (!Number.isFinite(n) || n <= 1) return 1.5;
    return Math.min(6, 1.5 + Math.log10(n + 1));
  }
</script>

<div class="qf-explain-panel">
  {#if loading}
    <div class="qf-explain-loading">
      <Icon name="loading" size={16} spin />
      <span>{t('explain.running')}</span>
    </div>
  {:else if !report}
    <EmptyState icon="spark" title={t('explain.emptyTitle')} description={t('explain.emptyDesc')} />
  {:else}
    <header class="qf-explain-bar">
      <div class="qf-explain-tabs">
        <button
          type="button"
          class={`qf-etab ${subTab === 'visual' ? 'is-active' : ''}`}
          onclick={() => (subTab = 'visual')}
        >
          {t('explain.tabVisual')}
        </button>
        <button
          type="button"
          class={`qf-etab ${subTab === 'tabular' ? 'is-active' : ''}`}
          onclick={() => (subTab = 'tabular')}
        >
          {t('explain.tabTabular')}
        </button>
        <button
          type="button"
          class={`qf-etab ${subTab === 'findings' ? 'is-active' : ''}`}
          onclick={() => (subTab = 'findings')}
        >
          {t('explain.tabFindings')} ({report.findings.length})
        </button>
        <button
          type="button"
          class={`qf-etab ${subTab === 'stats' ? 'is-active' : ''}`}
          onclick={() => (subTab = 'stats')}
        >
          {t('explain.tabStats')}
        </button>
        <button
          type="button"
          class={`qf-etab ${subTab === 'raw' ? 'is-active' : ''}`}
          onclick={() => (subTab = 'raw')}
        >
          {t('explain.tabRaw')}
        </button>
      </div>

      <div class="qf-explain-meta">
        <span>{report.elapsed_ms} ms</span>
        {#if report.total_cost !== null}
          <span>{t('explain.cost')}: {report.total_cost.toFixed(2)}</span>
        {/if}
        {#if previousReport}
          <span class="qf-compare-chip">
            {t('explain.prevCost')}: {previousReport.total_cost?.toFixed(2) ?? '—'} ·
            {previousReport.findings.length} → {report.findings.length}
          </span>
        {/if}
        {#if onRerunCompare}
          <Button variant="ghost" size="sm" icon="refresh" onclick={onRerunCompare}>
            {t('explain.rerunCompare')}
          </Button>
        {/if}
      </div>
    </header>

    {#if report.warnings.length > 0}
      <div class="qf-explain-warns">
        {#each report.warnings as w (w)}
          <div class="qf-warn-item">
            <Icon name="warning" size={13} />
            <span>{w}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="qf-explain-body">
      {#if subTab === 'visual'}
        <div class="qf-visual-split">
          <div class="qf-svg-scroll">
            <svg width={layoutBoxes.width} height={layoutBoxes.height} class="qf-plan-svg">
              {#each layoutBoxes.boxes as box (box.node.id)}
                {#if box.parentX !== undefined && box.parentY !== undefined}
                  <line
                    x1={box.parentX}
                    y1={box.parentY}
                    x2={box.x + 95}
                    y2={box.y}
                    class="qf-edge"
                    stroke-width={strokeWidth(box.node.rows_examined)}
                  />
                {/if}
              {/each}
              {#each layoutBoxes.boxes as box (box.node.id)}
                <g
                  transform={`translate(${box.x}, ${box.y})`}
                  class={`qf-pnode ${accessClass(box.node.access_type)} ${selectedNode?.id === box.node.id ? 'is-selected' : ''}`}
                  role="button"
                  tabindex="0"
                  onclick={() => (selectedNode = box.node)}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') selectedNode = box.node;
                  }}
                >
                  <rect width="190" height="68" rx="6" />
                  <text x="10" y="20" class="qf-node-title">
                    {box.node.table_name ?? box.node.node_type}
                  </text>
                  <text x="10" y="38" class="qf-node-sub">
                    {box.node.access_type ?? box.node.node_type}
                    {box.node.key ? ` · ${box.node.key}` : ''}
                  </text>
                  <text x="10" y="56" class="qf-node-meta">
                    rows: {box.node.rows_examined ?? '—'}
                    {box.node.prefix_cost !== null
                      ? ` · cost: ${box.node.prefix_cost.toFixed(1)}`
                      : ''}
                  </text>
                </g>
              {/each}
            </svg>
          </div>
          {#if selectedNode}
            <aside class="qf-node-inspector">
              <h4>{selectedNode.table_name ?? selectedNode.node_type}</h4>
              <dl>
                <dt>Access Type</dt>
                <dd>{selectedNode.access_type ?? '—'}</dd>
                <dt>Key</dt>
                <dd>{selectedNode.key ?? '—'}</dd>
                <dt>Possible Keys</dt>
                <dd>{selectedNode.possible_keys.join(', ') || '—'}</dd>
                <dt>Rows Examined</dt>
                <dd>{selectedNode.rows_examined ?? '—'}</dd>
                <dt>Filtered</dt>
                <dd>{selectedNode.filtered !== null ? `${selectedNode.filtered}%` : '—'}</dd>
                {#if selectedNode.actual_rows !== null}
                  <dt>Actual Rows / Loops</dt>
                  <dd>{selectedNode.actual_rows} / {selectedNode.actual_loops ?? 1}</dd>
                {/if}
                {#if selectedNode.attached_condition}
                  <dt>Condition</dt>
                  <dd class="qf-mono">{selectedNode.attached_condition}</dd>
                {/if}
              </dl>
            </aside>
          {/if}
        </div>
      {:else if subTab === 'tabular'}
        <div class="qf-table-scroll">
          <table class="qf-exp-table">
            <thead>
              <tr>
                <th>id</th>
                <th>select_type</th>
                <th>table</th>
                <th>type</th>
                <th>possible_keys</th>
                <th>key</th>
                <th>key_len</th>
                <th>rows</th>
                <th>filtered</th>
                <th>Extra</th>
              </tr>
            </thead>
            <tbody>
              {#each report.tabular_rows as row, i (i)}
                <tr>
                  <td>{row.id}</td>
                  <td>{row.select_type}</td>
                  <td class="qf-mono">{row.table}</td>
                  <td class={`qf-mono ${accessClass(row.access_type)}`}>{row.access_type}</td>
                  <td class="qf-mono">{row.possible_keys}</td>
                  <td class="qf-mono">{row.key}</td>
                  <td>{row.key_len}</td>
                  <td>{row.rows ?? '—'}</td>
                  <td>{row.filtered ?? '—'}</td>
                  <td>{row.extra}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else if subTab === 'findings'}
        <div class="qf-findings-scroll">
          {#if report.findings.length === 0}
            <p class="qf-ok-msg">{t('explain.noFindings')}</p>
          {:else}
            {#each report.findings as f, idx (idx)}
              <div class={`qf-finding sev-${f.severity}`}>
                <div class="qf-finding-head">
                  <span class="qf-finding-badge">{f.severity.toUpperCase()}</span>
                  <strong>{f.title}</strong>
                  <span class="qf-finding-id">{f.rule_id}</span>
                </div>
                <p>{f.description}</p>
                <p class="qf-finding-sug">{f.suggestion}</p>
                <small class="qf-finding-ref">{f.docs_ref}</small>
              </div>
            {/each}
          {/if}

          {#if report.index_recommendations.length > 0}
            <h4 class="qf-idx-head">{t('explain.indexSuggestions')}</h4>
            {#each report.index_recommendations as rec, ri (ri)}
              <div class="qf-idx-card">
                <div class="qf-idx-top">
                  <code class="qf-mono">{rec.ddl}</code>
                  {#if onReviewIndexDdl}
                    <Button
                      variant="secondary"
                      size="sm"
                      onclick={() => onReviewIndexDdl?.(rec.ddl)}
                    >
                      {t('explain.reviewIndexSql')}
                    </Button>
                  {/if}
                </div>
                <small>{rec.reason} {rec.cardinality_note ?? ''}</small>
              </div>
            {/each}
          {/if}
        </div>
      {:else if subTab === 'stats'}
        <div class="qf-stats-scroll">
          {#if !report.stats}
            <p class="qf-muted">{t('explain.noStats')}</p>
          {:else}
            <div class="qf-stats-grid">
              <div>
                <span>Handler_read_first</span><strong>{report.stats.handler_read_first}</strong>
              </div>
              <div>
                <span>Handler_read_key</span><strong>{report.stats.handler_read_key}</strong>
              </div>
              <div>
                <span>Handler_read_next</span><strong>{report.stats.handler_read_next}</strong>
              </div>
              <div>
                <span>Handler_read_rnd_next</span><strong
                  >{report.stats.handler_read_rnd_next}</strong
                >
              </div>
              <div>
                <span>Created_tmp_tables</span><strong>{report.stats.created_tmp_tables}</strong>
              </div>
              <div>
                <span>Created_tmp_disk_tables</span><strong
                  >{report.stats.created_tmp_disk_tables}</strong
                >
              </div>
              <div><span>Sort_rows</span><strong>{report.stats.sort_rows}</strong></div>
              <div><span>Select_scan</span><strong>{report.stats.select_scan}</strong></div>
            </div>
          {/if}
        </div>
      {:else}
        <div class="qf-raw-scroll">
          {#if report.raw_tree}
            <pre class="qf-raw-pre">{report.raw_tree}</pre>
          {/if}
          {#if report.raw_json}
            <pre class="qf-raw-pre">{report.raw_json}</pre>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .qf-explain-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }
  .qf-explain-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 100%;
    font-size: var(--text-sm);
    color: var(--text-secondary);
  }
  .qf-explain-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .qf-explain-tabs {
    display: flex;
    gap: 4px;
  }
  .qf-etab {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-xs);
    padding: 4px 8px;
    border-radius: var(--radius-xs);
    cursor: pointer;
  }
  .qf-etab.is-active {
    background: var(--bg-selected);
    color: var(--text-primary);
    font-weight: 600;
  }
  .qf-explain-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .qf-compare-chip {
    padding: 2px 6px;
    border-radius: var(--radius-xs);
    background: var(--bg-elevated);
    color: var(--accent);
  }
  .qf-explain-warns {
    padding: 4px 10px;
    background: var(--status-warn-bg);
    color: var(--status-warn);
    font-size: var(--text-xs);
  }
  .qf-warn-item {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .qf-explain-body {
    flex: 1;
    overflow: hidden;
  }
  .qf-visual-split {
    display: flex;
    height: 100%;
  }
  .qf-svg-scroll {
    flex: 1;
    overflow: auto;
  }
  .qf-edge {
    stroke: var(--border-strong);
  }
  .qf-pnode {
    cursor: pointer;
  }
  .qf-pnode rect {
    fill: var(--bg-surface);
    stroke: var(--border-subtle);
    stroke-width: 1.5;
  }
  .qf-pnode.tier-bad rect {
    stroke: var(--status-error);
  }
  .qf-pnode.tier-warn rect {
    stroke: var(--status-warn);
  }
  .qf-pnode.tier-good rect {
    stroke: var(--status-ok);
  }
  .qf-pnode.is-selected rect {
    stroke-width: 2.5;
    fill: var(--bg-selected);
  }
  .qf-node-title {
    fill: var(--text-primary);
    font-size: 12px;
    font-weight: 600;
  }
  .qf-node-sub {
    fill: var(--text-secondary);
    font-size: 11px;
  }
  .qf-node-meta {
    fill: var(--text-muted);
    font-size: 10px;
  }
  .qf-node-inspector {
    width: 260px;
    border-left: 1px solid var(--border-subtle);
    padding: 10px;
    overflow: auto;
    font-size: var(--text-xs);
  }
  .qf-node-inspector h4 {
    margin: 0 0 8px;
  }
  .qf-node-inspector dl {
    margin: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 8px;
  }
  .qf-node-inspector dt {
    color: var(--text-muted);
  }
  .qf-node-inspector dd {
    margin: 0;
    word-break: break-word;
  }
  .qf-table-scroll,
  .qf-findings-scroll,
  .qf-stats-scroll,
  .qf-raw-scroll {
    height: 100%;
    overflow: auto;
    padding: 10px;
  }
  .qf-exp-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .qf-exp-table th,
  .qf-exp-table td {
    text-align: left;
    padding: 5px 8px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .qf-mono {
    font-family: var(--font-mono);
  }
  .qf-finding {
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    margin-bottom: 8px;
    font-size: var(--text-xs);
  }
  .qf-finding.sev-critical {
    border-color: var(--status-error);
  }
  .qf-finding.sev-warning {
    border-color: var(--status-warn);
  }
  .qf-finding-head {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }
  .qf-finding-badge {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: var(--radius-xs);
    background: var(--bg-elevated);
  }
  .qf-finding-id,
  .qf-finding-ref {
    color: var(--text-muted);
  }
  .qf-finding p {
    margin: 2px 0;
  }
  .qf-finding-sug {
    color: var(--text-secondary);
  }
  .qf-idx-head {
    margin: 12px 0 6px;
    font-size: var(--text-sm);
  }
  .qf-idx-card {
    padding: 8px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    margin-bottom: 6px;
    font-size: var(--text-xs);
  }
  .qf-idx-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 4px;
  }
  .qf-stats-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 8px;
  }
  .qf-stats-grid div {
    padding: 8px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: var(--text-xs);
  }
  .qf-raw-pre {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    white-space: pre-wrap;
    background: var(--bg-surface);
    padding: 8px;
    border-radius: var(--radius-sm);
  }
  .qf-ok-msg {
    color: var(--status-ok);
    font-size: var(--text-sm);
  }
  .qf-muted {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
</style>
