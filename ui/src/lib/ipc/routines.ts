import { invokeCommand } from './client';
import type { ExecutionReport } from './bindings/ExecutionReport';
import type { RoutineArgInput } from './bindings/RoutineArgInput';
import type { RoutineMetadata } from './bindings/RoutineMetadata';

export function routineGetMetadata(
  sessionId: string,
  schema: string,
  name: string,
  routineType: 'PROCEDURE' | 'FUNCTION',
): Promise<RoutineMetadata> {
  return invokeCommand<RoutineMetadata>('routine_get_metadata', {
    sessionId,
    schema,
    name,
    routineType,
  });
}

export function routineExecute(
  sessionId: string,
  tabId: string,
  schema: string,
  name: string,
  routineType: 'PROCEDURE' | 'FUNCTION',
  args: RoutineArgInput[],
): Promise<ExecutionReport> {
  return invokeCommand<ExecutionReport>('routine_execute', {
    sessionId,
    tabId,
    schema,
    name,
    routineType,
    args,
  });
}
