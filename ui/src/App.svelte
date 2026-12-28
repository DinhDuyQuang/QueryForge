<script lang="ts">
  import { onMount } from 'svelte';
  import { Button, Dialog, Input, Toast } from './lib/components';
  import CommandPalette from './lib/commands/CommandPalette.svelte';
  import { installCommandShortcuts, registerCommands } from './lib/commands/registry.svelte';
  import ConnectionDialog from './lib/connections/ConnectionDialog.svelte';
  import {
    getActiveSession,
    loadCollapsedFolders,
    refreshConnections,
  } from './lib/connections/store.svelte';
  import type EditorWorkspace from './lib/editor/EditorWorkspace.svelte';
  import {
    applyRoutineReport,
    clearQueryErrorDialog,
    createNewTab,
    cycleTab,
    getActiveTab,
    getQueryErrorDialog,
    initEditorSession,
    openObjectDdlTab,
    openSqlFileInTab,
    requestCloseTab,
    saveTabToFile,
    stopTabQuery,
  } from './lib/editor/tabs-store.svelte';
  import RoutineExecuteDialog from './lib/routines/RoutineExecuteDialog.svelte';
  import ExportWizardDialog from './lib/transfer/ExportWizardDialog.svelte';
  import ImportWizardDialog from './lib/transfer/ImportWizardDialog.svelte';
  import IconGallery from './lib/icons/IconGallery.svelte';
  import { t } from './lib/i18n/index.svelte';
  import type { ConnectionConfig } from './lib/ipc/bindings/ConnectionConfig';
  import ReviewSqlDialog from './lib/schema/ReviewSqlDialog.svelte';
  import SchemaEditorDialog from './lib/schema/SchemaEditorDialog.svelte';
  import SchemaInspectorDialog from './lib/schema/SchemaInspectorDialog.svelte';
  import { getCachedSchemas, subscribeMetaEvents } from './lib/schema/store.svelte';
  import TableEditorDialog from './lib/schema/TableEditorDialog.svelte';
  import TableInspectorDialog from './lib/schema/TableInspectorDialog.svelte';
  import { installWebviewHardening } from './lib/security/hardening';
  import SettingsDialog from './lib/settings/SettingsDialog.svelte';
  import { getAppSettings, initSettings, patchSettings } from './lib/settings/store.svelte';
  import AppShell, { type ActivityView } from './lib/shell/AppShell.svelte';

  let activeActivity = $state<ActivityView>('home');
  let settingsOpen = $state(false);
  let paletteOpen = $state(false);
  let iconGalleryOpen = $state(false);
  let connDialogOpen = $state(false);
  let editingConn = $state<ConnectionConfig | null>(null);
  let defaultFolderId = $state<string | null>(null);
  let editorWorkspaceRef: ReturnType<typeof EditorWorkspace> | undefined = $state();

  // Phase 4 dialog states
  let reviewOpen = $state(false);
  let reviewSchema = $state<string | null>(null);
  let reviewStatements = $state<string[]>([]);

  let schemaInspectorOpen = $state(false);
  let schemaInspectorName = $state('');

  let schemaEditorOpen = $state(false);
  let schemaEditorMode = $state<'create' | 'alter'>('create');
  let schemaEditorName = $state('');
  let schemaEditorCharset = $state('utf8mb4');
  let schemaEditorCollation = $state('utf8mb4_unicode_ci');

  let dropSchemaOpen = $state(false);
  let dropSchemaName = $state('');
  let dropSchemaTyped = $state('');

  let tableInspectorOpen = $state(false);
  let tableInspectorSchema = $state('');
  let tableInspectorName = $state('');

  let tableEditorOpen = $state(false);
  let tableEditorSchema = $state('');
  let tableEditorName = $state<string | null>(null);

  let routineExecOpen = $state(false);
  let routineExecType = $state<'PROCEDURE' | 'FUNCTION'>('PROCEDURE');
  let routineExecSchema = $state('');
  let routineExecName = $state('');

  let exportOpen = $state(false);
  let exportSchema = $state('');
  let exportTables = $state<string[]>([]);

  let importOpen = $state(false);
  let importSchema = $state('');
  let importTable = $state<string | null>(null);

  const activeSession = $derived(getActiveSession());
  const sessionId = $derived(activeSession?.session_id ?? '');
  const queryError = $derived(getQueryErrorDialog());

  function openNewConnection(folderId: string | null = null): void {
    editingConn = null;
    defaultFolderId = folderId;
    connDialogOpen = true;
  }

  function openEditConnection(conn: ConnectionConfig): void {
    editingConn = conn;
    defaultFolderId = conn.folder_id;
    connDialogOpen = true;
  }

  function openNewQueryTab(title?: string, sqlText?: string): void {
    createNewTab({ title, sqlText });
  }

  function openReviewSql(schema: string | null, statements: string[]): void {
    reviewSchema = schema;
    reviewStatements = statements;
    reviewOpen = true;
  }

  onMount(() => {
    const cleanupHardening = installWebviewHardening();
    loadCollapsedFolders();
    void refreshConnections();

    const cleanupCommands = registerCommands([
      {
        id: 'app.commandPalette',
        labelKey: 'commands.openCommandPalette',
        category: 'App',
        icon: 'command',
        keybinding: 'Ctrl+Shift+P',
        handler: () => (paletteOpen = true),
      },
      {
        id: 'app.settings',
        labelKey: 'commands.openSettings',
        category: 'App',
        icon: 'settings',
        keybinding: 'Ctrl+,',
        handler: () => (settingsOpen = true),
      },
      {
        id: 'app.history',
        labelKey: 'commands.openHistory',
        category: 'App',
        icon: 'history',
        handler: () => (activeActivity = 'history'),
      },
      {
        id: 'conn.new',
        labelKey: 'connections.newConnection',
        category: 'Connections',
        icon: 'connection',
        keybinding: 'Ctrl+N',
        handler: () => openNewConnection(null),
      },
      {
        id: 'shell.toggleSidebar',
        labelKey: 'commands.toggleSidebar',
        category: 'View',
        icon: 'panel-left',
        keybinding: 'Ctrl+B',
        handler: () => {
          const s = getAppSettings();
          void patchSettings({ ui: { sidebar_collapsed: !s.ui.sidebar_collapsed } });
        },
      },
      {
        id: 'shell.toggleBottomPanel',
        labelKey: 'commands.toggleBottomPanel',
        category: 'View',
        icon: 'panel-bottom',
        keybinding: 'Ctrl+J',
        handler: () => {
          const s = getAppSettings();
          void patchSettings({
            ui: { bottom_panel_collapsed: !s.ui.bottom_panel_collapsed },
          });
        },
      },
      {
        id: 'editor.newTab',
        labelKey: 'commands.newQueryTab',
        category: 'SQL',
        icon: 'file-sql',
        keybinding: 'Ctrl+T',
        handler: () => openNewQueryTab(),
      },
      {
        id: 'editor.zoomIn',
        labelKey: 'commands.zoomInEditor',
        category: 'Editor',
        keybinding: 'Ctrl++',
        handler: () => {
          const size = Math.min(24, getAppSettings().editor.font_size + 1);
          void patchSettings({ editor: { font_size: size } });
        },
      },
      {
        id: 'editor.zoomOut',
        labelKey: 'commands.zoomOutEditor',
        category: 'Editor',
        keybinding: 'Ctrl+-',
        handler: () => {
          const size = Math.max(10, getAppSettings().editor.font_size - 1);
          void patchSettings({ editor: { font_size: size } });
        },
      },
      {
        id: 'editor.zoomReset',
        labelKey: 'commands.resetZoomEditor',
        category: 'Editor',
        keybinding: 'Ctrl+0',
        handler: () => void patchSettings({ editor: { font_size: 13 } }),
      },
      {
        id: 'app.lang.en',
        labelKey: 'commands.switchLanguageEn',
        category: 'i18n',
        icon: 'globe',
        handler: () => void patchSettings({ ui: { language: 'en' } }),
      },
      {
        id: 'app.lang.vi',
        labelKey: 'commands.switchLanguageVi',
        category: 'i18n',
        icon: 'globe',
        handler: () => void patchSettings({ ui: { language: 'vi' } }),
      },
      {
        id: 'editor.execute',
        labelKey: 'commands.executeSql',
        category: 'SQL',
        icon: 'execute',
        keybinding: 'Ctrl+F5',
        when: 'editor',
        handler: () => editorWorkspaceRef?.executeActiveAllOrSelection(),
      },
      {
        id: 'editor.executeCurrent',
        labelKey: 'commands.executeCurrentSql',
        category: 'SQL',
        icon: 'execute-current',
        keybinding: 'Ctrl+Enter',
        when: 'editor',
        handler: () => editorWorkspaceRef?.executeActiveCurrent(),
      },
      {
        id: 'editor.stop',
        labelKey: 'commands.stopQuery',
        category: 'SQL',
        icon: 'stop',
        keybinding: 'Ctrl+Shift+F5',
        handler: () => {
          const cur = getActiveTab();
          if (cur) void stopTabQuery(cur.id);
        },
      },
      {
        id: 'editor.format',
        labelKey: 'commands.formatSql',
        category: 'Editor',
        icon: 'code',
        keybinding: 'Ctrl+Shift+F',
        when: 'editor',
        handler: () => editorWorkspaceRef?.formatActiveTab(),
      },
      {
        id: 'editor.save',
        labelKey: 'commands.saveSql',
        category: 'Editor',
        keybinding: 'Ctrl+S',
        handler: () => {
          const cur = getActiveTab();
          if (cur) void saveTabToFile(cur.id, false);
        },
      },
      {
        id: 'editor.saveAs',
        labelKey: 'commands.saveSqlAs',
        category: 'Editor',
        keybinding: 'Ctrl+Shift+S',
        handler: () => {
          const cur = getActiveTab();
          if (cur) void saveTabToFile(cur.id, true);
        },
      },
      {
        id: 'editor.open',
        labelKey: 'commands.openSql',
        category: 'Editor',
        keybinding: 'Ctrl+O',
        handler: () => void openSqlFileInTab(),
      },
      {
        id: 'editor.closeTab',
        labelKey: 'commands.closeEditorTab',
        category: 'SQL',
        keybinding: 'Ctrl+W',
        handler: () => {
          const cur = getActiveTab();
          if (cur) requestCloseTab(cur.id);
        },
      },
      {
        id: 'editor.nextTab',
        labelKey: 'commands.nextEditorTab',
        category: 'SQL',
        keybinding: 'Ctrl+Tab',
        handler: () => cycleTab(1),
      },
    ]);

    const cleanupShortcuts = installCommandShortcuts();
    let cleanupSettings: (() => void) | undefined;
    let cleanupMeta: (() => void) | undefined;
    let cleanupEditor: (() => void) | undefined;
    void initSettings().then(async (unlisten) => {
      cleanupSettings = unlisten;
      cleanupEditor = await initEditorSession();
    });
    void subscribeMetaEvents().then((unlisten) => {
      cleanupMeta = unlisten;
    });

    return () => {
      cleanupHardening();
      cleanupCommands();
      cleanupShortcuts();
      cleanupSettings?.();
      cleanupMeta?.();
      cleanupEditor?.();
    };
  });
</script>

<AppShell
  bind:activeActivity
  bind:editorWorkspace={editorWorkspaceRef}
  onSelectActivity={(view) => (activeActivity = view)}
  onOpenSettings={() => (settingsOpen = true)}
  onOpenPalette={() => (paletteOpen = true)}
  onNewQueryTab={() => openNewQueryTab()}
  onNewConnection={openNewConnection}
  onEditConnection={openEditConnection}
  onOpenSqlQuery={(sql, title) => openNewQueryTab(title, sql)}
  onOpenSchemaInspector={(schema) => {
    schemaInspectorName = schema;
    schemaInspectorOpen = true;
  }}
  onCreateSchema={() => {
    schemaEditorMode = 'create';
    schemaEditorName = '';
    schemaEditorOpen = true;
  }}
  onAlterSchema={(schema) => {
    const info = getCachedSchemas(sessionId).find((s) => s.name === schema);
    schemaEditorMode = 'alter';
    schemaEditorName = schema;
    schemaEditorCharset = info?.charset ?? 'utf8mb4';
    schemaEditorCollation = info?.collation ?? 'utf8mb4_unicode_ci';
    schemaEditorOpen = true;
  }}
  onDropSchema={(schema) => {
    dropSchemaName = schema;
    dropSchemaTyped = '';
    dropSchemaOpen = true;
  }}
  onOpenTableInspector={(schema, table) => {
    tableInspectorSchema = schema;
    tableInspectorName = table;
    tableInspectorOpen = true;
  }}
  onCreateTable={(schema) => {
    tableEditorSchema = schema;
    tableEditorName = null;
    tableEditorOpen = true;
  }}
  onAlterTable={(schema, table) => {
    tableEditorSchema = schema;
    tableEditorName = table;
    tableEditorOpen = true;
  }}
  onOpenObjectEditor={(kind, schema, name) => {
    void openObjectDdlTab(sessionId, kind, schema, name);
    if (activeSession) {
      activeActivity = 'workspace';
    }
  }}
  onExecuteRoutine={(kind, schema, name) => {
    routineExecType = kind === 'function' ? 'FUNCTION' : 'PROCEDURE';
    routineExecSchema = schema;
    routineExecName = name;
    routineExecOpen = true;
  }}
  onExportData={(schema, tables) => {
    exportSchema = schema;
    exportTables = tables;
    exportOpen = true;
  }}
  onImportData={(schema, table) => {
    importSchema = schema;
    importTable = table;
    importOpen = true;
  }}
  onReviewSql={openReviewSql}
/>

<ConnectionDialog
  bind:open={connDialogOpen}
  initial={editingConn}
  {defaultFolderId}
  onClose={() => (connDialogOpen = false)}
/>

<ReviewSqlDialog
  bind:open={reviewOpen}
  {sessionId}
  schema={reviewSchema}
  statements={reviewStatements}
  onClose={() => (reviewOpen = false)}
/>

<SchemaInspectorDialog
  bind:open={schemaInspectorOpen}
  {sessionId}
  schemaName={schemaInspectorName}
  onClose={() => (schemaInspectorOpen = false)}
/>

<SchemaEditorDialog
  bind:open={schemaEditorOpen}
  mode={schemaEditorMode}
  initialName={schemaEditorName}
  initialCharset={schemaEditorCharset}
  initialCollation={schemaEditorCollation}
  onClose={() => (schemaEditorOpen = false)}
  onReviewSql={(stmts) => openReviewSql(null, stmts)}
/>

<Dialog
  bind:open={dropSchemaOpen}
  title={t('schema.dropSchemaTitle')}
  width="440px"
  onClose={() => (dropSchemaOpen = false)}
>
  <p>{t('schema.dropSchemaConfirm', { name: dropSchemaName })}</p>
  <Input bind:value={dropSchemaTyped} placeholder={dropSchemaName} />
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (dropSchemaOpen = false)}>{t('common.cancel')}</Button>
    <Button
      variant="danger"
      disabled={dropSchemaTyped !== dropSchemaName}
      onclick={() => {
        const qS = `\`${dropSchemaName.replaceAll('`', '``')}\``;
        dropSchemaOpen = false;
        openReviewSql(null, [`DROP DATABASE ${qS}`]);
      }}
    >
      {t('connections.delete')}
    </Button>
  {/snippet}
</Dialog>

<TableInspectorDialog
  bind:open={tableInspectorOpen}
  {sessionId}
  schemaName={tableInspectorSchema}
  tableName={tableInspectorName}
  onClose={() => (tableInspectorOpen = false)}
/>

<TableEditorDialog
  bind:open={tableEditorOpen}
  {sessionId}
  schemaName={tableEditorSchema}
  tableName={tableEditorName}
  onClose={() => (tableEditorOpen = false)}
  onReviewSql={(stmts) => openReviewSql(tableEditorSchema, stmts)}
/>

<RoutineExecuteDialog
  bind:open={routineExecOpen}
  {sessionId}
  tabId={getActiveTab()?.id ?? ''}
  schemaName={routineExecSchema}
  routineName={routineExecName}
  routineType={routineExecType}
  onExecuted={(rep) => applyRoutineReport(rep)}
  onClose={() => (routineExecOpen = false)}
/>

<ExportWizardDialog
  bind:open={exportOpen}
  {sessionId}
  schemaName={exportSchema}
  initialTables={exportTables}
  onClose={() => (exportOpen = false)}
/>

<ImportWizardDialog
  bind:open={importOpen}
  {sessionId}
  schemaName={importSchema}
  initialTable={importTable}
  onClose={() => (importOpen = false)}
/>

<SettingsDialog bind:open={settingsOpen} onClose={() => (settingsOpen = false)} />
<CommandPalette bind:open={paletteOpen} onClose={() => (paletteOpen = false)} />
<Dialog
  open={queryError !== null}
  title={queryError?.title ?? t('editor.execFailedTitle')}
  width="520px"
  onClose={clearQueryErrorDialog}
>
  {#if queryError}
    <div class="qf-err-dialog-list">
      {#each queryError.items as item, idx (idx)}
        <div class="qf-err-dialog-item">
          <div class="qf-err-dialog-meta">
            {#if item.code !== null}
              <span class="qf-err-badge">{t('editor.errorCodeLabel', { code: item.code })}</span>
            {/if}
            {#if item.line !== null}
              <span class="qf-err-badge">{t('editor.errorLineLabel', { line: item.line })}</span>
            {/if}
          </div>
          <p class="qf-err-dialog-msg">{item.message}</p>
          {#if item.sqlPreview}
            <pre class="qf-err-dialog-sql">{item.sqlPreview}</pre>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <Button variant="primary" onclick={clearQueryErrorDialog}>{t('common.close')}</Button>
  {/snippet}
</Dialog>
{#if import.meta.env.DEV}
  <IconGallery bind:open={iconGalleryOpen} onClose={() => (iconGalleryOpen = false)} />
{/if}
<Toast />

<style>
  .qf-err-dialog-list {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-err-dialog-item {
    padding: var(--qf-space-3);
    border: var(--qf-border-width) solid var(--danger);
    border-radius: var(--radius-control);
    background-color: var(--bg-panel);
  }

  .qf-err-dialog-meta {
    display: flex;
    gap: var(--qf-space-2);
    margin-bottom: var(--qf-space-2);
  }

  .qf-err-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: var(--radius-control);
    background-color: var(--bg-elevated);
    color: var(--danger);
    border: var(--qf-border-width) solid var(--danger);
  }

  .qf-err-dialog-msg {
    margin: 0 0 var(--qf-space-2);
    color: var(--danger);
    font-size: 13px;
    line-height: 1.45;
    word-break: break-word;
  }

  .qf-err-dialog-sql {
    margin: 0;
    padding: var(--qf-space-2);
    background-color: var(--bg-app);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 11px;
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--fg-muted);
  }
</style>
