import { invokeCommand } from './client';
import type { ColumnMeta } from './bindings/ColumnMeta';
import type { ExecutionReport } from './bindings/ExecutionReport';
import type { QuickExportFormat } from './bindings/QuickExportFormat';
import type { ResultEditBatch } from './bindings/ResultEditBatch';
import type { ResultPageSlice } from './bindings/ResultPageSlice';
import type { SortSpec } from './bindings/SortSpec';
import type { SourceTableMeta } from './bindings/SourceTableMeta';

export function resultGetRows(
  resultId: string,
  offset: number,
  count: number,
): Promise<ResultPageSlice> {
  return invokeCommand<ResultPageSlice>('result_get_rows', { resultId, offset, count });
}

export function resultSort(resultId: string, specs: SortSpec[]): Promise<void> {
  return invokeCommand<void>('result_sort', { resultId, specs });
}

export function resultRelease(resultIds: string[]): Promise<void> {
  return invokeCommand<void>('result_release', { resultIds });
}

export function resultDetectSource(
  sessionId: string,
  columns: ColumnMeta[],
  sql: string,
): Promise<SourceTableMeta | null> {
  return invokeCommand<SourceTableMeta | null>('result_detect_source', {
    sessionId,
    columns,
    sql,
  });
}

export function resultCountTotal(
  sessionId: string,
  originalSql: string,
  timeoutSecs: number,
): Promise<bigint | null> {
  return invokeCommand<bigint | null>('result_count_total', {
    sessionId,
    originalSql,
    timeoutSecs: BigInt(timeoutSecs),
  });
}

export function resultFetchPage(
  sessionId: string,
  tabId: string,
  originalSql: string,
  offset: number,
  limit: number,
): Promise<ExecutionReport> {
  return invokeCommand<ExecutionReport>('result_fetch_page', {
    sessionId,
    tabId,
    originalSql,
    offset: BigInt(offset),
    limit,
  });
}

export function resultGenerateEditSql(resultId: string, batch: ResultEditBatch): Promise<string[]> {
  return invokeCommand<string[]>('result_generate_edit_sql', { resultId, batch });
}

export function resultApplyEdits(
  sessionId: string,
  tabId: string,
  statements: string[],
): Promise<number> {
  return invokeCommand<number>('result_apply_edits', { sessionId, tabId, statements });
}

export function resultQuickExport(
  resultId: string,
  format: QuickExportFormat,
  path: string,
  tableName: string | null = null,
): Promise<number> {
  return invokeCommand<number>('result_quick_export', { resultId, format, path, tableName });
}
