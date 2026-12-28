<script lang="ts">
  import { IconButton, SplitPane, pushToast } from '../components';
  import VisualExplainPanel from '../explain/VisualExplainPanel.svelte';
  import Icon from '../icons/Icon.svelte';
  import { getLocale, t, translateError } from '../i18n/index.svelte';
  import { analyzeExplainQuery } from '../ipc/analyze';
  import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';
  import type { QueryAnalysisReport } from '../ipc/bindings/QueryAnalysisReport';
  import { normalizeAppError } from '../ipc/client';
  import ConnectionList from '../connections/ConnectionList.svelte';
  import {
    closeSession,
    getActiveSession,
    getConnectProgress,
    getSessions,
    setActiveSession,
  } from '../connections/store.svelte';
  import EditorWorkspace from '../editor/EditorWorkspace.svelte';
  import {
    createNewTab,
    getActiveTab,
    getEditorTabs,
    getEffectiveRowLimit,
    runTabQuery,
    stopTabQuery,
  } from '../editor/tabs-store.svelte';
  import DiagramWorkspace from '../diagram/DiagramWorkspace.svelte';
  import SqlGuideWorkspace from '../guide/SqlGuideWorkspace.svelte';
  import QueryHistoryWorkspace from '../history/QueryHistoryWorkspace.svelte';
  import ResultsPanel from '../results/ResultsPanel.svelte';
  import SchemaNavigator from '../schema/SchemaNavigator.svelte';
  import SchemaTransferWizard from '../transfer/SchemaTransferWizard.svelte';
  import UsersWorkspace from '../users/UsersWorkspace.svelte';
  import { getDefaultSchemaOverride } from '../schema/store.svelte';
  import { getBackgroundStyle } from '../themes/backgrounds';
  import { getAppSettings, patchSettings } from '../settings/store.svelte';

  export type ActivityView = 'home' | 'workspace' | 'history' | 'guide';
  export type WorkspaceTool = 'editor' | 'users' | 'diagram' | 'transfer';

  interface Props {
    activeActivity: ActivityView;
    onSelectActivity: (view: ActivityView) => void;
    onOpenSettings: () => void;
    onOpenPalette: () => void;
    onNewQueryTab: () => void;
    onNewConnection: (folderId?: string | null) => void;
    onEditConnection: (conn: ConnectionConfig) => void;
    onOpenSqlQuery: (sql: string, title?: string) => void;
    onOpenSchemaInspector: (schema: string) => void;
    onCreateSchema: () => void;
    onAlterSchema: (schema: string) => void;
    onDropSchema: (schema: string) => void;
    onOpenTableInspector: (schema: string, table: string) => void;
    onCreateTable: (schema: string) => void;
    onAlterTable: (schema: string, table: string) => void;
    onOpenObjectEditor: (
      kind: 'view' | 'procedure' | 'function',
      schema: string,
      name: string | null,
    ) => void;
    onExecuteRoutine?: (kind: 'procedure' | 'function', schema: string, name: string) => void;
    onExportData?: (schema: string, tables: string[]) => void;
    onImportData?: (schema: string, table: string | null) => void;
    onReviewSql: (schema: string | null, statements: string[]) => void;
    editorWorkspace?: ReturnType<typeof EditorWorkspace>;
  }

  let {
    activeActivity = $bindable(),
    onSelectActivity,
    onOpenSettings,
    onOpenPalette,
    onNewQueryTab,
    onNewConnection,
    onEditConnection,
    onOpenSqlQuery,
    onOpenSchemaInspector,
    onCreateSchema,
    onAlterSchema,
    onDropSchema,
    onOpenTableInspector,
    onCreateTable,
    onAlterTable,
    onOpenObjectEditor,
    onExecuteRoutine,
    onExportData,
    onImportData,
    onReviewSql,
    editorWorkspace = $bindable(),
  }: Props = $props();

  let bottomTab = $state<'results' | 'explain'>('results');
  let explainReport = $state<QueryAnalysisReport | null>(null);
  let prevExplainReport = $state<QueryAnalysisReport | null>(null);
  let explainLoading = $state(false);
  let lastExplainArgs = $state<{ sql: string; mode: 'json' | 'analyze'; allowDml: boolean } | null>(
    null,
  );

  async function handleRunExplain(
    sql: string,
    mode: 'json' | 'analyze',
    allowDmlRollback: boolean,
  ): Promise<void> {
    if (!activeSession || !activeTab) return;
    lastExplainArgs = { sql, mode, allowDml: allowDmlRollback };
    bottomTab = 'explain';
    if (settings.ui.bottom_panel_collapsed) {
      void patchSettings({ ui: { bottom_panel_collapsed: false } });
    }
    if (explainReport) {
      prevExplainReport = explainReport;
    }
    explainLoading = true;
    try {
      explainReport = await analyzeExplainQuery(activeSession.session_id, {
        tab_id: activeTab.id,
        sql,
        mode,
        allow_dml_rollback: allowDmlRollback,
        collect_stats: true,
      });
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      explainLoading = false;
    }
  }

  const settings = $derived(getAppSettings());
  const locale = $derived(getLocale());
  const bgStyle = $derived(getBackgroundStyle(settings.ui));
  const sessions = $derived(getSessions());
  const activeSession = $derived(getActiveSession());
  const connectProgress = $derived(getConnectProgress());
  const editorTabs = $derived(getEditorTabs());
  const activeTab = $derived(getActiveTab());
  const effectiveRowLimit = $derived(
    activeTab ? getEffectiveRowLimit(activeTab) : settings.query.default_row_limit,
  );

  let sidebarWidth = $derived(settings.ui.sidebar_width);
  let bottomHeight = $derived(settings.ui.bottom_panel_height);
  let workspaceTool = $state<WorkspaceTool>('editor');
  let toolsCollapsed = $state(false);

  $effect(() => {
    if (activeActivity === 'workspace' && !activeSession) {
      activeActivity = 'home';
    }
  });

  $effect(() => {
    if (activeTab?.isRunning) {
      bottomTab = 'results';
    }
  });

  function enterWorkspace(): void {
    workspaceTool = 'editor';
    activeActivity = 'workspace';
    if (editorTabs.length === 0) {
      createNewTab();
    }
  }

  function handleOpenSqlFromNavigator(sql: string, title?: string): void {
    onOpenSqlQuery(sql, title);
    workspaceTool = 'editor';
  }

  function toggleSidebar(): void {
    void patchSettings({ ui: { sidebar_collapsed: !settings.ui.sidebar_collapsed } });
  }

  function toggleBottomPanel(): void {
    void patchSettings({
      ui: { bottom_panel_collapsed: !settings.ui.bottom_panel_collapsed },
    });
  }
</script>

<div class="qf-app">
  <div class="qf-main-row">
    <!-- Vertical Activity Bar -->
    <nav class="qf-activity-bar" aria-label="Activity Bar">
      <div class="qf-activity-top">
        <IconButton
          icon="connection"
          label={t('activity.home')}
          size={18}
          active={activeActivity === 'home'}
          onclick={() => onSelectActivity('home')}
        />
        {#if activeSession}
          <IconButton
            icon="server"
            label={t('activity.workspace')}
            size={18}
            active={activeActivity === 'workspace'}
            onclick={() => onSelectActivity('workspace')}
          />
        {/if}
        <IconButton
          icon="history"
          label={t('activity.history')}
          size={18}
          active={activeActivity === 'history'}
          onclick={() => onSelectActivity('history')}
        />
        <IconButton
          icon="code"
          label={t('activity.guide')}
          size={18}
          active={activeActivity === 'guide'}
          onclick={() => onSelectActivity('guide')}
        />
      </div>
      <div class="qf-activity-bottom">
        <IconButton
          icon="command"
          label={t('shell.openCommandPalette')}
          size={18}
          onclick={onOpenPalette}
        />
        <IconButton
          icon="settings"
          label={t('activity.settings')}
          size={18}
          onclick={onOpenSettings}
        />
      </div>
    </nav>

    <!-- Main Workspace Area -->
    <div class="qf-workspace-split">
      {#if activeActivity === 'home'}
        <main class="qf-home-shell">
          {#if settings.ui.background_preset !== 'none' || settings.ui.background_custom_path}
            <div
              class="qf-bg-layer"
              style:background-image={bgStyle.backgroundImage}
              style:opacity={bgStyle.opacity}
              style:filter={bgStyle.filter}
            ></div>
          {/if}
          <div class="qf-home-content">
            <ConnectionList
              mode="home"
              {onNewConnection}
              {onEditConnection}
              onConnected={enterWorkspace}
            />
          </div>
        </main>
      {:else if activeActivity === 'history'}
        <QueryHistoryWorkspace
          canOpenInEditor={Boolean(activeSession)}
          onOpenInEditor={(sql, title) => {
            onOpenSqlQuery(sql, title);
            if (activeSession) {
              workspaceTool = 'editor';
              activeActivity = 'workspace';
            }
          }}
        />
      {:else if activeActivity === 'guide'}
        <SqlGuideWorkspace
          onOpenInEditor={(sql, title) => {
            onOpenSqlQuery(sql, title);
            if (activeSession) {
              workspaceTool = 'editor';
              activeActivity = 'workspace';
            }
          }}
        />
      {:else if activeSession}
        <SplitPane
          direction="horizontal"
          bind:size={sidebarWidth}
          minSize={200}
          maxSize={520}
          collapsed={settings.ui.sidebar_collapsed}
          onResize={(w) => void patchSettings({ ui: { sidebar_width: w } })}
          onToggleCollapse={toggleSidebar}
        >
          {#snippet first()}
            <aside class="qf-sidebar">
              <!-- Active Connection Header -->
              <header class="qf-conn-sidebar-head">
                <div class="qf-conn-sidebar-info">
                  <Icon name="success" size={13} />
                  {#if sessions.length > 1}
                    <select
                      class="qf-session-select"
                      value={activeSession.session_id}
                      onchange={(e) =>
                        setActiveSession((e.currentTarget as HTMLSelectElement).value)}
                    >
                      {#each sessions as sess (sess.session_id)}
                        <option value={sess.session_id}>{sess.name}</option>
                      {/each}
                    </select>
                  {:else}
                    <strong class="qf-conn-sidebar-name">{activeSession.name}</strong>
                  {/if}
                </div>
                <div class="qf-conn-sidebar-actions">
                  <IconButton
                    icon="stop"
                    label={t('connections.disconnect')}
                    size={13}
                    onclick={() => void closeSession(activeSession.session_id)}
                  />
                  <IconButton
                    icon="panel-left"
                    label={t('shell.toggleSidebar')}
                    size={14}
                    onclick={toggleSidebar}
                  />
                </div>
              </header>

              <!-- Connection-scoped Management Tools -->
              <div class="qf-conn-tools">
                <button
                  type="button"
                  class="qf-conn-tools-toggle"
                  onclick={() => (toolsCollapsed = !toolsCollapsed)}
                >
                  <Icon name={toolsCollapsed ? 'chevron-right' : 'chevron-down'} size={12} />
                  <span>{t('shell.connectionTools')}</span>
                </button>
                {#if !toolsCollapsed}
                  <div class="qf-conn-tools-list">
                    <button
                      type="button"
                      class="qf-conn-tool-btn {workspaceTool === 'editor' ? 'is-active' : ''}"
                      onclick={() => {
                        workspaceTool = 'editor';
                        if (editorTabs.length === 0) onNewQueryTab();
                      }}
                    >
                      <Icon name="file-sql" size={14} />
                      <span>{t('shell.sqlEditor')}</span>
                    </button>
                    <button
                      type="button"
                      class="qf-conn-tool-btn {workspaceTool === 'users' ? 'is-active' : ''}"
                      onclick={() => (workspaceTool = 'users')}
                    >
                      <Icon name="users" size={14} />
                      <span>{t('activity.users')}</span>
                    </button>
                    <button
                      type="button"
                      class="qf-conn-tool-btn {workspaceTool === 'diagram' ? 'is-active' : ''}"
                      onclick={() => (workspaceTool = 'diagram')}
                    >
                      <Icon name="diagram" size={14} />
                      <span>{t('activity.diagram')}</span>
                    </button>
                    <button
                      type="button"
                      class="qf-conn-tool-btn {workspaceTool === 'transfer' ? 'is-active' : ''}"
                      onclick={() => (workspaceTool = 'transfer')}
                    >
                      <Icon name="transfer" size={14} />
                      <span>{t('activity.transfer')}</span>
                    </button>
                  </div>
                {/if}
              </div>

              <!-- Hierarchical Schemas Tree -->
              <div class="qf-sidebar-body">
                <SchemaNavigator
                  session={activeSession}
                  onOpenSqlQuery={handleOpenSqlFromNavigator}
                  {onOpenSchemaInspector}
                  {onCreateSchema}
                  {onAlterSchema}
                  {onDropSchema}
                  {onOpenTableInspector}
                  {onCreateTable}
                  {onAlterTable}
                  {onOpenObjectEditor}
                  {onExecuteRoutine}
                  {onExportData}
                  {onImportData}
                  {onReviewSql}
                />
              </div>
            </aside>
          {/snippet}

          {#snippet second()}
            {#if workspaceTool === 'users'}
              <UsersWorkspace session={activeSession} />
            {:else if workspaceTool === 'diagram'}
              <DiagramWorkspace
                session={activeSession}
                onOpenSqlQuery={handleOpenSqlFromNavigator}
                {onOpenTableInspector}
                {onAlterTable}
              />
            {:else if workspaceTool === 'transfer'}
              <SchemaTransferWizard />
            {:else}
              <SplitPane
                direction="vertical"
                primarySide="second"
                bind:size={bottomHeight}
                minSize={100}
                maxSize={500}
                collapsed={settings.ui.bottom_panel_collapsed}
                onResize={(h) => void patchSettings({ ui: { bottom_panel_height: h } })}
                onToggleCollapse={toggleBottomPanel}
              >
                {#snippet first()}
                  <main class="qf-editor-area">
                    {#if editorTabs.length === 0 || settings.ui.background_in_editor}
                      <div
                        class="qf-bg-layer"
                        style:background-image={bgStyle.backgroundImage}
                        style:opacity={bgStyle.opacity}
                        style:filter={bgStyle.filter}
                      ></div>
                    {/if}
                    <EditorWorkspace
                      bind:this={editorWorkspace}
                      onExplain={handleRunExplain}
                      {onReviewSql}
                    />
                  </main>
                {/snippet}

                {#snippet second()}
                  <section class="qf-bottom-panel">
                    <header class="qf-pane-header">
                      <div class="qf-bottom-tabs">
                        <button
                          type="button"
                          class="qf-bottom-tab {bottomTab === 'results' ? 'is-active' : ''}"
                          onclick={() => (bottomTab = 'results')}
                        >
                          {t('shell.bottomResults')}
                        </button>
                        <button
                          type="button"
                          class="qf-bottom-tab {bottomTab === 'explain' ? 'is-active' : ''}"
                          onclick={() => (bottomTab = 'explain')}
                        >
                          {t('shell.bottomExplain')}
                        </button>
                      </div>
                      <IconButton
                        icon="panel-bottom"
                        label={t('shell.toggleBottomPanel')}
                        size={14}
                        onclick={toggleBottomPanel}
                      />
                    </header>
                    <div class="qf-bottom-body">
                      {#if bottomTab === 'results'}
                        <ResultsPanel
                          sessionId={activeSession?.session_id ?? ''}
                          tabId={activeTab?.id ?? ''}
                          report={activeTab?.lastReport ?? null}
                          isRunning={activeTab?.isRunning ?? false}
                          startedAt={activeTab?.startedAt ?? null}
                          progress={activeTab?.progress ?? null}
                          onStopQuery={() => activeTab && void stopTabQuery(activeTab.id)}
                          onOrderByServer={(sql) => {
                            if (activeTab) void runTabQuery(activeTab.id, 'all', sql);
                          }}
                        />
                      {:else}
                        <VisualExplainPanel
                          report={explainReport}
                          previousReport={prevExplainReport}
                          loading={explainLoading}
                          onRerunCompare={() => {
                            if (lastExplainArgs) {
                              void handleRunExplain(
                                lastExplainArgs.sql,
                                lastExplainArgs.mode,
                                lastExplainArgs.allowDml,
                              );
                            }
                          }}
                          onReviewIndexDdl={(ddl) =>
                            onReviewSql(activeTab?.currentSchema ?? null, [ddl])}
                        />
                      {/if}
                    </div>
                  </section>
                {/snippet}
              </SplitPane>
            {/if}
          {/snippet}
        </SplitPane>
      {/if}
    </div>
  </div>

  <!-- Status Bar -->
  <footer class="qf-status-bar">
    <div class="qf-status-group">
      <span class="qf-status-item">
        <Icon name={activeSession ? 'success' : 'connection'} size={12} />
        {#if activeSession}
          {activeSession.name} ({activeSession.username}@{activeSession.host}:{activeSession.port})
        {:else}
          {t('app.noConnection')}
        {/if}
      </span>
      <span class="qf-status-item">
        <Icon name="schema" size={12} />
        {(activeSession
          ? (getDefaultSchemaOverride(activeSession.session_id) ?? activeSession.default_schema)
          : null) ?? t('app.noSchema')}
      </span>
    </div>
    <div class="qf-status-group">
      {#if activeTab?.isRunning}
        <span class="qf-status-item qf-status-running">
          <Icon name="loading" size={12} spin />
          {t('editor.running')}
        </span>
      {:else if connectProgress}
        <span class="qf-status-item">
          <Icon name="loading" size={12} spin />
          {t('connections.connecting')}
          {connectProgress.percent}%
        </span>
      {:else}
        <span class="qf-status-item">{t('app.tasksIdle')}</span>
      {/if}
      <span class="qf-status-item">
        {effectiveRowLimit === 0
          ? t('editor.dontLimit')
          : t('app.rowLimitLabel', { limit: effectiveRowLimit })}
      </span>
      <span class="qf-status-item">{t('app.encodingUtf8')}</span>
      <button
        type="button"
        class="qf-status-btn"
        onclick={() => void patchSettings({ ui: { language: locale === 'en' ? 'vi' : 'en' } })}
      >
        <Icon name="globe" size={12} />
        {locale.toUpperCase()}
      </button>
    </div>
  </footer>
</div>

<style>
  .qf-app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
    background-color: var(--bg-app);
    color: var(--fg-default);
  }

  .qf-main-row {
    display: flex;
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .qf-activity-bar {
    width: var(--activity-bar-w);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding: var(--qf-space-3) 0;
    background-color: var(--bg-panel);
    border-right: var(--qf-border-width) solid var(--border);
  }

  .qf-activity-top,
  .qf-activity-bottom {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-workspace-split {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .qf-sidebar,
  .qf-bottom-panel {
    display: flex;
    flex-direction: column;
    height: 100%;
    background-color: var(--bg-panel);
  }

  .qf-pane-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 30px;
    padding: 0 var(--qf-space-4);
    border-bottom: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
    flex-shrink: 0;
  }

  .qf-sidebar-body {
    flex: 1;
    overflow: auto;
  }

  .qf-editor-area {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    background-color: var(--bg-app);
    overflow: hidden;
  }

  .qf-bg-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    background-repeat: repeat;
  }

  .qf-home-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background-color: var(--bg-app);
    overflow: hidden;
  }

  .qf-home-content {
    position: relative;
    z-index: var(--qf-z-base);
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .qf-conn-sidebar-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 32px;
    padding: 0 var(--qf-space-3);
    border-bottom: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-elevated);
    flex-shrink: 0;
    gap: var(--qf-space-2);
  }

  .qf-conn-sidebar-info {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1;
    color: var(--success);
  }

  .qf-conn-sidebar-name {
    color: var(--fg-default);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-session-select {
    background: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    font-size: 12px;
    padding: 2px 6px;
    max-width: 160px;
  }

  .qf-conn-sidebar-actions {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .qf-conn-tools {
    border-bottom: var(--qf-border-width) solid var(--border);
    padding: 4px 6px 6px;
    background: var(--bg-panel);
    flex-shrink: 0;
  }

  .qf-conn-tools-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    color: var(--fg-muted);
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 4px;
    cursor: pointer;
  }

  .qf-conn-tools-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-top: 2px;
  }

  .qf-conn-tool-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-default);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }

  .qf-conn-tool-btn:hover {
    background: var(--bg-hover);
  }

  .qf-conn-tool-btn.is-active {
    background: var(--bg-active);
    color: var(--accent);
    font-weight: 600;
  }

  .qf-bottom-tabs {
    display: flex;
    gap: var(--qf-space-2);
  }

  .qf-bottom-tab {
    border: none;
    background: transparent;
    color: var(--fg-muted);
    padding: var(--qf-space-1) var(--qf-space-3);
    border-radius: var(--radius-control);
    cursor: pointer;
    font-size: 12px;
  }

  .qf-bottom-tab.is-active {
    color: var(--fg-default);
    background-color: var(--bg-hover);
    font-weight: 600;
  }

  .qf-bottom-body {
    flex: 1;
    display: flex;
    align-items: stretch;
    justify-content: flex-start;
    overflow: auto;
    padding: 0;
  }

  .qf-status-bar {
    height: var(--status-bar-h);
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--qf-space-4);
    background-color: var(--bg-elevated);
    border-top: var(--qf-border-width) solid var(--border);
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-status-group {
    display: flex;
    align-items: center;
    gap: var(--qf-space-5);
  }

  .qf-status-item {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-status-running {
    color: var(--accent);
    font-weight: 600;
  }

  .qf-status-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-1);
    border: none;
    background: transparent;
    color: var(--fg-default);
    cursor: pointer;
    padding: 2px 6px;
    border-radius: var(--radius-control);
  }

  .qf-status-btn:hover {
    background-color: var(--bg-hover);
  }
</style>
