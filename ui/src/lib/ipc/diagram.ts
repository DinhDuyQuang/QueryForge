import { invokeCommand } from './client';
import type { DiagramGraph } from './bindings/DiagramGraph';
import type { DiagramLayoutRecord } from './bindings/DiagramLayoutRecord';

export function diagramLoadGraph(sessionId: string, schemas: string[]): Promise<DiagramGraph> {
  return invokeCommand<DiagramGraph>('diagram_load_graph', { sessionId, schemas });
}

export function diagramListLayouts(connectionId: string): Promise<DiagramLayoutRecord[]> {
  return invokeCommand<DiagramLayoutRecord[]>('diagram_list_layouts', { connectionId });
}

export function diagramSaveLayout(layout: DiagramLayoutRecord): Promise<void> {
  return invokeCommand<void>('diagram_save_layout', { layout });
}

export function diagramDeleteLayout(id: string): Promise<void> {
  return invokeCommand<void>('diagram_delete_layout', { id });
}

export function diagramExportFile(path: string, isBase64: boolean, content: string): Promise<void> {
  return invokeCommand<void>('diagram_export_file', { path, isBase64, content });
}
