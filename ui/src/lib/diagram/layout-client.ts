import type { DiagramGraph } from '../ipc/bindings/DiagramGraph';
import type { DiagramTable } from '../ipc/bindings/DiagramTable';
import type { LayoutResponseMsg } from './layout.worker';

export function computeGridPositions(
  tables: readonly DiagramTable[],
  width = 240,
  gapX = 36,
  gapY = 32,
): Record<string, { x: number; y: number }> {
  const cols = Math.max(1, Math.ceil(Math.sqrt(tables.length)));
  const positions: Record<string, { x: number; y: number }> = {};
  let curX = 0;
  let curY = 0;
  let rowMaxH = 0;

  tables.forEach((tbl, idx) => {
    const h = 44 + Math.min(tbl.columns.length, 14) * 20;
    if (idx > 0 && idx % cols === 0) {
      curX = 0;
      curY += rowMaxH + gapY;
      rowMaxH = 0;
    }
    positions[tbl.id] = { x: curX, y: curY };
    curX += width + gapX;
    rowMaxH = Math.max(rowMaxH, h);
  });

  return positions;
}

export function runElkLayoutInWorker(
  graph: DiagramGraph,
  signal?: AbortSignal,
): Promise<{ positions: Record<string, { x: number; y: number }>; durationMs: number }> {
  if (typeof Worker === 'undefined') {
    return Promise.resolve({
      positions: computeGridPositions(graph.tables),
      durationMs: 0,
    });
  }

  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./layout.worker.ts', import.meta.url), {
      type: 'module',
    });
    const requestId = Date.now();
    const connectedIds = new Set<string>();
    for (const e of graph.edges) {
      connectedIds.add(`${e.source_schema}.${e.source_table}`);
      connectedIds.add(`${e.target_schema}.${e.target_table}`);
    }

    const cleanup = () => {
      worker.terminate();
    };

    if (signal) {
      if (signal.aborted) {
        cleanup();
        reject(new Error('Layout cancelled'));
        return;
      }
      signal.addEventListener(
        'abort',
        () => {
          cleanup();
          reject(new Error('Layout cancelled'));
        },
        { once: true },
      );
    }

    worker.onmessage = (ev: MessageEvent<LayoutResponseMsg>) => {
      if (ev.data.requestId !== requestId) return;
      cleanup();
      if (ev.data.error) {
        reject(new Error(ev.data.error));
      } else {
        resolve({ positions: ev.data.positions, durationMs: ev.data.durationMs });
      }
    };

    worker.onerror = (err) => {
      cleanup();
      reject(new Error(err.message || 'Worker error'));
    };

    worker.postMessage({
      requestId,
      nodes: graph.tables.map((t) => ({
        id: t.id,
        schema: t.schema,
        width: 240,
        height: 44 + Math.min(t.columns.length, 14) * 20,
        isolated: !connectedIds.has(t.id),
      })),
      edges: graph.edges.map((e) => ({
        id: e.id,
        source: `${e.source_schema}.${e.source_table}`,
        target: `${e.target_schema}.${e.target_table}`,
      })),
    });
  });
}

/**
 * Renders a standalone vector SVG of the current diagram (`P11-T06`).
 */
export function buildDiagramSvg(
  graph: DiagramGraph,
  positions: Record<string, { x: number; y: number }>,
): string {
  const NODE_W = 240;
  let minX = 0;
  let minY = 0;
  let maxX = 800;
  let maxY = 600;

  const boxMap = new Map<string, { x: number; y: number; h: number; table: DiagramTable }>();
  for (const tbl of graph.tables) {
    const pos = positions[tbl.id] ?? { x: 0, y: 0 };
    const h = 36 + tbl.columns.length * 20;
    boxMap.set(tbl.id, { x: pos.x, y: pos.y, h, table: tbl });
    minX = Math.min(minX, pos.x - 40);
    minY = Math.min(minY, pos.y - 40);
    maxX = Math.max(maxX, pos.x + NODE_W + 40);
    maxY = Math.max(maxY, pos.y + h + 40);
  }

  const esc = (s: string) =>
    s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

  const lines: string[] = [];
  for (const e of graph.edges) {
    const src = boxMap.get(`${e.source_schema}.${e.source_table}`);
    const dst = boxMap.get(`${e.target_schema}.${e.target_table}`);
    if (!src || !dst) continue;
    const x1 = src.x + NODE_W;
    const y1 = src.y + src.h / 2;
    const x2 = dst.x;
    const y2 = dst.y + dst.h / 2;
    const midX = (x1 + x2) / 2;
    lines.push(
      `<path d="M ${x1} ${y1} L ${midX} ${y1} L ${midX} ${y2} L ${x2} ${y2}" fill="none" stroke="currentColor" stroke-opacity="0.55" stroke-width="1.5" />`,
    );
  }

  const nodesSvg: string[] = [];
  for (const box of boxMap.values()) {
    const colsSvg = box.table.columns
      .map((c, idx) => {
        const cy = box.y + 48 + idx * 20;
        const badge = c.is_pk ? 'PK ' : c.is_fk ? 'FK ' : '';
        return `<text x="${box.x + 10}" y="${cy}" font-family="monospace" font-size="11" fill="rgb(30, 41, 59)">${esc(badge + c.name)}: ${esc(c.column_type)}</text>`;
      })
      .join('');
    nodesSvg.push(
      `<g><rect x="${box.x}" y="${box.y}" width="${NODE_W}" height="${box.h}" rx="6" fill="rgb(255, 255, 255)" stroke="rgb(203, 213, 225)" stroke-width="1.5"/><rect x="${box.x}" y="${box.y}" width="${NODE_W}" height="28" rx="6" fill="rgb(226, 232, 240)"/><text x="${box.x + 10}" y="${box.y + 18}" font-family="sans-serif" font-size="12" font-weight="600" fill="rgb(15, 23, 42)">${esc(box.table.schema)}.${esc(box.table.name)}</text>${colsSvg}</g>`,
    );
  }

  const vbW = Math.max(400, maxX - minX);
  const vbH = Math.max(300, maxY - minY);
  return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="${minX} ${minY} ${vbW} ${vbH}" width="${vbW}" height="${vbH}">\n${lines.join('\n')}\n${nodesSvg.join('\n')}\n</svg>`;
}
