import ELK from 'elkjs/lib/elk.bundled.js';

export interface LayoutRequestMsg {
  requestId: number;
  nodes: { id: string; schema: string; width: number; height: number; isolated: boolean }[];
  edges: { id: string; source: string; target: string }[];
}

export interface LayoutResponseMsg {
  requestId: number;
  positions: Record<string, { x: number; y: number }>;
  durationMs: number;
  error?: string;
}

const elk = new ELK();

self.onmessage = async (ev: MessageEvent<LayoutRequestMsg>) => {
  const { requestId, nodes, edges } = ev.data;
  const start = performance.now();
  try {
    const connected = nodes.filter((n) => !n.isolated);
    const isolated = nodes.filter((n) => n.isolated);

    const positions: Record<string, { x: number; y: number }> = {};

    if (connected.length > 0) {
      const graph = {
        id: 'root',
        layoutOptions: {
          'elk.algorithm': 'layered',
          'elk.direction': 'RIGHT',
          'elk.edgeRouting': 'ORTHOGONAL',
          'elk.spacing.nodeNode': '40',
          'elk.layered.spacing.nodeNodeBetweenLayers': '70',
        },
        children: connected.map((n) => ({
          id: n.id,
          width: n.width,
          height: n.height,
        })),
        edges: edges.map((e) => ({
          id: e.id,
          sources: [e.source],
          targets: [e.target],
        })),
      };
      const laidOut = await elk.layout(graph);
      for (const ch of laidOut.children ?? []) {
        positions[ch.id] = { x: ch.x ?? 0, y: ch.y ?? 0 };
      }
    }

    // Place isolated tables in a neat grid below the connected graph
    let maxY = 0;
    for (const n of connected) {
      const p = positions[n.id];
      if (p) maxY = Math.max(maxY, p.y + n.height + 60);
    }
    const cols = Math.max(1, Math.ceil(Math.sqrt(isolated.length)));
    let curX = 0;
    let curY = maxY;
    let rowMaxH = 0;
    isolated.forEach((n, idx) => {
      if (idx > 0 && idx % cols === 0) {
        curX = 0;
        curY += rowMaxH + 32;
        rowMaxH = 0;
      }
      positions[n.id] = { x: curX, y: curY };
      curX += n.width + 36;
      rowMaxH = Math.max(rowMaxH, n.height);
    });

    const resp: LayoutResponseMsg = {
      requestId,
      positions,
      durationMs: Math.round(performance.now() - start),
    };
    self.postMessage(resp);
  } catch (err) {
    const resp: LayoutResponseMsg = {
      requestId,
      positions: {},
      durationMs: Math.round(performance.now() - start),
      error: err instanceof Error ? err.message : String(err),
    };
    self.postMessage(resp);
  }
};
