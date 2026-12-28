import { invokeCommand } from './client';

export interface QueryHistoryRecord {
  id: string;
  connection_id: string | null;
  connection_name: string;
  schema_name: string | null;
  sql_text: string;
  row_count: number | bigint;
  duration_ms: number | bigint;
  status: string;
  error_message: string | null;
  executed_at: string;
}

export interface QueryHistoryFilter {
  connection_name?: string | null;
  schema_name?: string | null;
  search?: string | null;
  limit?: number | null;
}

export interface QueryHistoryFacets {
  connections: string[];
  schemas: string[];
}

export function historyList(filter: QueryHistoryFilter = {}): Promise<QueryHistoryRecord[]> {
  return invokeCommand<QueryHistoryRecord[]>('history_list', {
    filter: {
      connection_name: filter.connection_name ?? null,
      schema_name: filter.schema_name ?? null,
      search: filter.search ?? null,
      limit: filter.limit ?? null,
    },
  });
}

export function historyFacets(connectionName?: string | null): Promise<QueryHistoryFacets> {
  return invokeCommand<QueryHistoryFacets>('history_facets', {
    connectionName: connectionName ?? null,
  });
}

export function historyDelete(id: string): Promise<void> {
  return invokeCommand<void>('history_delete', { id });
}

export function historyClear(): Promise<void> {
  return invokeCommand<void>('history_clear');
}
