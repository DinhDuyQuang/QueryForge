import { SvelteDate, SvelteMap } from 'svelte/reactivity';
import type { ExecutionReport } from '../ipc/bindings/ExecutionReport';

export const OUTPUT_MAX_ENTRIES = 5000;

export interface OutputLogEntry {
  seq: number;
  time: string;
  status: 'success' | 'failed' | 'cancelled' | 'skipped';
  action: string;
  message: string;
  durationMs: number;
  fetchMs: number;
  errorLine: number | null;
}

const logsBySession = new SvelteMap<string, OutputLogEntry[]>();
let nextSeq = 1;

export function getOutputEntries(sessionId: string): OutputLogEntry[] {
  return logsBySession.get(sessionId || '_default') ?? [];
}

export function clearOutputEntries(sessionId: string): void {
  logsBySession.set(sessionId || '_default', []);
}

export function appendReportToOutput(sessionId: string, report: ExecutionReport): void {
  const key = sessionId || '_default';
  const existing = logsBySession.get(key) ?? [];
  const time = new SvelteDate().toLocaleTimeString();

  const added: OutputLogEntry[] = report.statements.map((stmt) => {
    let message: string;
    if (stmt.status === 'failed') {
      message = stmt.error_message ?? 'SQL execution failed';
    } else if (stmt.status === 'cancelled') {
      message = stmt.cancel_notice ?? 'Query interrupted by user';
    } else if (stmt.status === 'skipped') {
      message = 'Skipped';
    } else if (stmt.result_sets.length > 0) {
      const total = stmt.result_sets.reduce((acc, rs) => acc + rs.total_rows_fetched, 0);
      message = `${total} row(s) returned`;
    } else {
      message = `${Number(stmt.rows_affected)} row(s) affected`;
    }

    return {
      seq: nextSeq++,
      time,
      status: stmt.status,
      action: stmt.sql_preview,
      message,
      durationMs: Number(stmt.duration_ms),
      fetchMs: Number(stmt.fetch_ms),
      errorLine: stmt.error_line,
    };
  });

  const combined = [...existing, ...added];
  const trimmed =
    combined.length > OUTPUT_MAX_ENTRIES
      ? combined.slice(combined.length - OUTPUT_MAX_ENTRIES)
      : combined;
  logsBySession.set(key, trimmed);
}
