import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { invokeCommand } from './client';
import type { ExportJobRequest } from './bindings/ExportJobRequest';
import type { ExportReport } from './bindings/ExportReport';
import type { ImportJobRequest } from './bindings/ImportJobRequest';
import type { ImportPreview } from './bindings/ImportPreview';
import type { ImportReport } from './bindings/ImportReport';
import type { TransferProgressEvent } from './bindings/TransferProgressEvent';

export function transferExport(req: ExportJobRequest): Promise<ExportReport> {
  return invokeCommand<ExportReport>('transfer_export', { req });
}

export function transferPreviewImport(
  path: string,
  delimiterHint: string | null = null,
): Promise<ImportPreview> {
  return invokeCommand<ImportPreview>('transfer_preview_import', { path, delimiterHint });
}

export function transferImport(req: ImportJobRequest): Promise<ImportReport> {
  return invokeCommand<ImportReport>('transfer_import', { req });
}

export function onTransferProgress(cb: (ev: TransferProgressEvent) => void): Promise<UnlistenFn> {
  return listen<TransferProgressEvent>('transfer-progress', (event) => cb(event.payload));
}
