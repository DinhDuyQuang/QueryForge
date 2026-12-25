import { invokeCommand } from './client';
import type { SchemaCompareReport } from './bindings/SchemaCompareReport';
import type { SchemaCompareRequest } from './bindings/SchemaCompareRequest';
import type { SchemaScriptPlan } from './bindings/SchemaScriptPlan';
import type { SchemaTransferReport } from './bindings/SchemaTransferReport';
import type { SchemaTransferRequest } from './bindings/SchemaTransferRequest';

export function schemaTransferCompare(request: SchemaCompareRequest): Promise<SchemaCompareReport> {
  return invokeCommand<SchemaCompareReport>('schema_transfer_compare', { request });
}

export function schemaTransferPreviewScript(
  request: SchemaTransferRequest,
): Promise<SchemaScriptPlan> {
  return invokeCommand<SchemaScriptPlan>('schema_transfer_preview_script', { request });
}

export function schemaTransferExecute(
  request: SchemaTransferRequest,
): Promise<SchemaTransferReport> {
  return invokeCommand<SchemaTransferReport>('schema_transfer_execute', { request });
}

export function schemaTransferVerify(
  request: SchemaCompareRequest,
  tables: string[],
): Promise<[number, boolean]> {
  return invokeCommand<[number, boolean]>('schema_transfer_verify', { request, tables });
}
