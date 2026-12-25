import { invokeCommand } from './client';
import type { ExplainRequest } from './bindings/ExplainRequest';
import type { QueryAnalysisReport } from './bindings/QueryAnalysisReport';

export function analyzeExplainQuery(
  sessionId: string,
  request: ExplainRequest,
): Promise<QueryAnalysisReport> {
  return invokeCommand<QueryAnalysisReport>('analyze_explain_query', {
    sessionId,
    request,
  });
}
