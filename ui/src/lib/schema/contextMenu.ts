import type { ContextMenuItem } from '../components';
import type { IconName } from '../icons/icons';
import { t } from '../i18n/index.svelte';

export type NavigatorNodeKind =
  | 'schema'
  | 'group_tables'
  | 'group_views'
  | 'group_procedures'
  | 'group_functions'
  | 'table'
  | 'view'
  | 'procedure'
  | 'function';

export interface ObjectMenuContext {
  kind: NavigatorNodeKind;
  schema: string;
  name?: string;
  isDefaultSchema?: boolean;
  isSystemSchema?: boolean;
  isMariaDb?: boolean;
  canWriteDdl?: boolean;
  rowLimit?: number;
}

export interface ObjectMenuHandlers {
  onSetDefaultSchema: (schema: string) => void;
  onFilterSchema: (schema: string) => void;
  onOpenSchemaInspector: (schema: string) => void;
  onCreateSchema: () => void;
  onAlterSchema: (schema: string) => void;
  onDropSchema: (schema: string) => void;
  onCreateTable: (schema: string) => void;
  onCreateTableLike: (schema: string, table: string) => void;
  onAlterTable: (schema: string, table: string) => void;
  onOpenTableInspector: (schema: string, table: string) => void;
  onSelectRows: (schema: string, name: string) => void;
  onMaintenance: (
    op: 'analyze' | 'optimize' | 'check' | 'checksum',
    schema: string,
    table: string,
  ) => void;
  onTruncateTable: (schema: string, table: string) => void;
  onDropTable: (schema: string, table: string) => void;
  onExecuteRoutine?: (kind: 'procedure' | 'function', schema: string, name: string) => void;
  onExportData?: (schema: string, tables: string[]) => void;
  onImportData?: (schema: string, table: string | null) => void;
  onCreateView: (schema: string) => void;
  onAlterView: (schema: string, view: string) => void;
  onDropView: (schema: string, view: string) => void;
  onCreateRoutine: (schema: string, kind: 'procedure' | 'function') => void;
  onAlterRoutine: (schema: string, kind: 'procedure' | 'function', name: string) => void;
  onDropRoutine: (schema: string, kind: 'procedure' | 'function', name: string) => void;
  onCopyOrSend: (
    target: 'clipboard' | 'editor',
    kind: 'name' | 'create' | 'select' | 'insert' | 'update' | 'delete' | 'call',
    ctx: ObjectMenuContext,
  ) => void;
  onRefresh: (schema: string, table?: string) => void;
}

export interface MenuDescriptor {
  id: string;
  label: string;
  icon?: IconName;
  danger?: boolean;
  when: (ctx: ObjectMenuContext) => boolean;
  build: (ctx: ObjectMenuContext, h: ObjectMenuHandlers) => ContextMenuItem;
}

export function buildObjectContextMenu(
  ctx: ObjectMenuContext,
  h: ObjectMenuHandlers,
): ContextMenuItem[] {
  const canDdl = (ctx.canWriteDdl ?? true) && !ctx.isSystemSchema;
  const limit = ctx.rowLimit ?? 1000;

  if (ctx.kind === 'schema') {
    return [
      {
        id: 'set-default',
        label: t('schema.ctxSetDefault'),
        icon: 'check',
        disabled: Boolean(ctx.isDefaultSchema),
        action: () => h.onSetDefaultSchema(ctx.schema),
      },
      {
        id: 'filter-schema',
        label: t('schema.ctxFilterSchema'),
        icon: 'filter',
        action: () => h.onFilterSchema(ctx.schema),
      },
      {
        id: 'schema-inspector',
        label: t('schema.ctxSchemaInspector'),
        icon: 'info',
        action: () => h.onOpenSchemaInspector(ctx.schema),
      },
      {
        id: 'export-schema',
        label: t('transfer.ctxExportSchema'),
        icon: 'export',
        action: () => h.onExportData?.(ctx.schema, []),
      },
      {
        id: 'import-schema',
        label: t('transfer.ctxImportData'),
        icon: 'import',
        action: () => h.onImportData?.(ctx.schema, null),
      },
      { id: 's1', label: '', separator: true },
      {
        id: 'create-schema',
        label: t('schema.ctxCreateSchema'),
        icon: 'plus',
        action: () => h.onCreateSchema(),
      },
      {
        id: 'alter-schema',
        label: t('schema.ctxAlterSchema'),
        icon: 'edit',
        disabled: !canDdl,
        action: () => h.onAlterSchema(ctx.schema),
      },
      {
        id: 'drop-schema',
        label: t('schema.ctxDropSchema'),
        icon: 'trash',
        danger: true,
        disabled: !canDdl,
        action: () => h.onDropSchema(ctx.schema),
      },
      { id: 's2', label: '', separator: true },
      {
        id: 'refresh-all',
        label: t('schema.ctxRefreshAll'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  if (ctx.kind === 'group_tables') {
    return [
      {
        id: 'create-table',
        label: t('schema.ctxCreateTable'),
        icon: 'plus',
        disabled: !canDdl,
        action: () => h.onCreateTable(ctx.schema),
      },
      {
        id: 'refresh-tables',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  if (ctx.kind === 'group_views') {
    return [
      {
        id: 'create-view',
        label: t('schema.ctxCreateView'),
        icon: 'plus',
        disabled: !canDdl,
        action: () => h.onCreateView(ctx.schema),
      },
      {
        id: 'refresh-views',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  if (ctx.kind === 'group_procedures' || ctx.kind === 'group_functions') {
    const rKind = ctx.kind === 'group_procedures' ? 'procedure' : 'function';
    return [
      {
        id: 'create-routine',
        label:
          rKind === 'procedure' ? t('schema.ctxCreateProcedure') : t('schema.ctxCreateFunction'),
        icon: 'plus',
        disabled: !canDdl,
        action: () => h.onCreateRoutine(ctx.schema, rKind),
      },
      {
        id: 'refresh-routines',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  if (ctx.kind === 'table' && ctx.name) {
    const tableName = ctx.name;
    return [
      {
        id: 'select-rows',
        label: t('schema.ctxSelectRows', { limit }),
        icon: 'execute',
        action: () => h.onSelectRows(ctx.schema, tableName),
      },
      {
        id: 'table-inspector',
        label: t('schema.ctxTableInspector'),
        icon: 'info',
        action: () => h.onOpenTableInspector(ctx.schema, tableName),
      },
      {
        id: 'copy-sub',
        label: t('schema.ctxCopySub'),
        icon: 'copy',
        children: [
          {
            id: 'copy-name',
            label: t('schema.ctxCopyName'),
            action: () => h.onCopyOrSend('clipboard', 'name', ctx),
          },
          {
            id: 'copy-select',
            label: t('schema.ctxCopySelect'),
            action: () => h.onCopyOrSend('clipboard', 'select', ctx),
          },
          {
            id: 'copy-insert',
            label: t('schema.ctxCopyInsert'),
            action: () => h.onCopyOrSend('clipboard', 'insert', ctx),
          },
          {
            id: 'copy-update',
            label: t('schema.ctxCopyUpdate'),
            action: () => h.onCopyOrSend('clipboard', 'update', ctx),
          },
          {
            id: 'copy-delete',
            label: t('schema.ctxCopyDelete'),
            action: () => h.onCopyOrSend('clipboard', 'delete', ctx),
          },
          {
            id: 'copy-create',
            label: t('schema.ctxCopyCreate'),
            action: () => h.onCopyOrSend('clipboard', 'create', ctx),
          },
        ],
      },
      {
        id: 'send-sub',
        label: t('schema.ctxSendSub'),
        icon: 'code',
        children: [
          {
            id: 'send-select',
            label: t('schema.ctxCopySelect'),
            action: () => h.onCopyOrSend('editor', 'select', ctx),
          },
          {
            id: 'send-insert',
            label: t('schema.ctxCopyInsert'),
            action: () => h.onCopyOrSend('editor', 'insert', ctx),
          },
          {
            id: 'send-update',
            label: t('schema.ctxCopyUpdate'),
            action: () => h.onCopyOrSend('editor', 'update', ctx),
          },
          {
            id: 'send-delete',
            label: t('schema.ctxCopyDelete'),
            action: () => h.onCopyOrSend('editor', 'delete', ctx),
          },
          {
            id: 'send-create',
            label: t('schema.ctxCopyCreate'),
            action: () => h.onCopyOrSend('editor', 'create', ctx),
          },
        ],
      },
      { id: 't1', label: '', separator: true },
      {
        id: 'create-table',
        label: t('schema.ctxCreateTable'),
        icon: 'plus',
        disabled: !canDdl,
        action: () => h.onCreateTable(ctx.schema),
      },
      {
        id: 'create-like',
        label: t('schema.ctxCreateTableLike'),
        icon: 'copy',
        disabled: !canDdl,
        action: () => h.onCreateTableLike(ctx.schema, tableName),
      },
      {
        id: 'alter-table',
        label: t('schema.ctxAlterTable'),
        icon: 'edit',
        disabled: !canDdl,
        action: () => h.onAlterTable(ctx.schema, tableName),
      },
      {
        id: 'maint',
        label: t('schema.ctxMaintenance'),
        icon: 'settings',
        children: [
          {
            id: 'analyze',
            label: t('schema.ctxAnalyze'),
            action: () => h.onMaintenance('analyze', ctx.schema, tableName),
          },
          {
            id: 'optimize',
            label: t('schema.ctxOptimize'),
            action: () => h.onMaintenance('optimize', ctx.schema, tableName),
          },
          {
            id: 'check',
            label: t('schema.ctxCheck'),
            action: () => h.onMaintenance('check', ctx.schema, tableName),
          },
          {
            id: 'checksum',
            label: t('schema.ctxChecksum'),
            action: () => h.onMaintenance('checksum', ctx.schema, tableName),
          },
        ],
      },
      { id: 't2', label: '', separator: true },
      {
        id: 'export-table',
        label: t('transfer.ctxExportTable'),
        icon: 'export',
        action: () => h.onExportData?.(ctx.schema, [tableName]),
      },
      {
        id: 'import-table',
        label: t('transfer.ctxImportTable'),
        icon: 'import',
        action: () => h.onImportData?.(ctx.schema, tableName),
      },
      { id: 't3', label: '', separator: true },
      {
        id: 'truncate',
        label: t('schema.ctxTruncateTable'),
        icon: 'trash',
        danger: true,
        disabled: !canDdl,
        action: () => h.onTruncateTable(ctx.schema, tableName),
      },
      {
        id: 'drop',
        label: t('schema.ctxDropTable'),
        icon: 'trash',
        danger: true,
        disabled: !canDdl,
        action: () => h.onDropTable(ctx.schema, tableName),
      },
      {
        id: 'refresh-table',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema, tableName),
      },
    ];
  }

  if (ctx.kind === 'view' && ctx.name) {
    const viewName = ctx.name;
    return [
      {
        id: 'select-view',
        label: t('schema.ctxSelectRows', { limit }),
        icon: 'execute',
        action: () => h.onSelectRows(ctx.schema, viewName),
      },
      {
        id: 'copy-create-view',
        label: t('schema.ctxCopyCreate'),
        icon: 'copy',
        action: () => h.onCopyOrSend('clipboard', 'create', ctx),
      },
      {
        id: 'alter-view',
        label: t('schema.ctxAlterView'),
        icon: 'edit',
        disabled: !canDdl,
        action: () => h.onAlterView(ctx.schema, viewName),
      },
      {
        id: 'drop-view',
        label: t('schema.ctxDropView'),
        icon: 'trash',
        danger: true,
        disabled: !canDdl,
        action: () => h.onDropView(ctx.schema, viewName),
      },
      {
        id: 'refresh-view',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  if ((ctx.kind === 'procedure' || ctx.kind === 'function') && ctx.name) {
    const rKind = ctx.kind;
    const rName = ctx.name;
    return [
      {
        id: 'exec-routine',
        label: t('routines.ctxExecute'),
        icon: 'execute',
        action: () => h.onExecuteRoutine?.(rKind, ctx.schema, rName),
      },
      {
        id: 'copy-call',
        label: t('schema.ctxCopyCall'),
        icon: 'copy',
        action: () => h.onCopyOrSend('clipboard', 'call', ctx),
      },
      {
        id: 'copy-create-routine',
        label: t('schema.ctxCopyCreate'),
        icon: 'copy',
        action: () => h.onCopyOrSend('clipboard', 'create', ctx),
      },
      {
        id: 'alter-routine',
        label: t('schema.ctxAlterRoutine'),
        icon: 'edit',
        disabled: !canDdl,
        action: () => h.onAlterRoutine(ctx.schema, rKind, rName),
      },
      {
        id: 'drop-routine',
        label: t('schema.ctxDropRoutine'),
        icon: 'trash',
        danger: true,
        disabled: !canDdl,
        action: () => h.onDropRoutine(ctx.schema, rKind, rName),
      },
      {
        id: 'refresh-routine',
        label: t('schema.ctxRefresh'),
        icon: 'refresh',
        action: () => h.onRefresh(ctx.schema),
      },
    ];
  }

  return [];
}
