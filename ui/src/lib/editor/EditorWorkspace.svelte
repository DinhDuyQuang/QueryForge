<script lang="ts">
  import {
    Button,
    ContextMenu,
    Dialog,
    Input,
    pushToast,
    type ContextMenuItem,
  } from '../components';
  import { getActiveSession } from '../connections/store.svelte';
  import {
    changeDefaultSchema,
    getCachedSchemas,
    getDefaultSchemaOverride,
    loadSchemas,
  } from '../schema/store.svelte';
  import SqlGuidePanel from '../guide/SqlGuidePanel.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte';
  import { getAppSettings } from '../settings/store.svelte';
  import { formatSql } from './formatter';
  import SqlEditor from './SqlEditor.svelte';
  import {
    clearPendingPrompt,
    closeOtherTabs,
    closeTabsToRight,
    commitActiveTabTx,
    createNewTab,
    forceCloseTab,
    getActiveTab,
    getActiveTabId,
    getEditorTabs,
    getEffectiveRowLimit,
    getPendingPrompt,
    openRenameTabPrompt,
    reloadTabFromDisk,
    renameTab,
    reorderTabs,
    requestCloseTab,
    rollbackActiveTabTx,
    runTabQuery,
    saveTabToFile,
    selectTab,
    setConnectionRowLimitForTab,
    stopTabQuery,
    syncTabsSchemaForSession,
    toggleTabAutocommit,
    updateTabContent,
    updateTabCursor,
    updateTabScroll,
    type EditorTabState,
  } from './tabs-store.svelte';

  const ROW_LIMIT_PRESETS = [0, 10, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 50000];

  interface Props {
    onExplain?: (sql: string, mode: 'json' | 'analyze', allowDmlRollback: boolean) => void;
    onReviewSql?: (schema: string | null, statements: string[]) => void;
  }

  let { onExplain, onReviewSql }: Props = $props();

  let editorRef: ReturnType<typeof SqlEditor> | undefined = $state();
  let guideOpen = $state(false);
  let dmlAnalyzeSql = $state<string | null>(null);
  let draggedTabId = $state<string | null>(null);
  let menuOpen = $state(false);
  let menuX = $state(0);
  let menuY = $state(0);
  let menuTabId = $state('');
  let renameValue = $state('');
  let switchingSchema = $state(false);
  let runningElapsedMs = $state(0);

  const tabs = $derived(getEditorTabs());
  const activeTabId = $derived(getActiveTabId());
  const activeTab = $derived(getActiveTab());
  const activeSession = $derived(getActiveSession());
  const prompt = $derived(getPendingPrompt());
  const settings = $derived(getAppSettings());
  const availableSchemas = $derived(
    activeSession ? getCachedSchemas(activeSession.session_id) : [],
  );
  const effectiveSchema = $derived(
    activeTab?.currentSchema ??
      (activeSession
        ? (getDefaultSchemaOverride(activeSession.session_id) ?? activeSession.default_schema)
        : null),
  );
  const effectiveLimit = $derived(activeTab ? getEffectiveRowLimit(activeTab) : 1000);

  $effect(() => {
    if (activeSession && availableSchemas.length === 0) {
      void loadSchemas(activeSession.session_id);
    }
  });

  $effect(() => {
    if (!activeTab?.isRunning) {
      runningElapsedMs = 0;
      return;
    }
    const base = activeTab.startedAt ?? Date.now();
    runningElapsedMs = Math.max(0, Date.now() - base);
    const timer = setInterval(() => {
      runningElapsedMs = Math.max(0, Date.now() - base);
    }, 100);
    return () => clearInterval(timer);
  });

  $effect(() => {
    if (prompt?.kind === 'rename') {
      renameValue = prompt.currentTitle;
    }
  });

  export function executeActiveAllOrSelection(): void {
    if (!activeTab) return;
    const sel = editorRef?.getSelectionText() ?? '';
    void runTabQuery(
      activeTab.id,
      sel.trim() ? 'selection' : 'all',
      sel.trim() ? sel : activeTab.sqlText,
    );
  }

  export function executeActiveCurrent(): void {
    if (!activeTab) return;
    const stmt = editorRef?.getCurrentStatementText() ?? activeTab.sqlText;
    void runTabQuery(activeTab.id, 'current', stmt);
  }

  function triggerExplain(mode: 'json' | 'analyze'): void {
    if (!activeTab || !onExplain) return;
    const sel = editorRef?.getSelectionText() ?? '';
    const sql = sel.trim() || editorRef?.getCurrentStatementText() || activeTab.sqlText;
    if (mode === 'analyze' && /^\s*(INSERT|UPDATE|DELETE|REPLACE)\b/i.test(sql)) {
      dmlAnalyzeSql = sql;
      return;
    }
    onExplain(sql, mode, false);
  }

  export function formatActiveTab(): void {
    if (!activeTab) return;
    const sel = editorRef?.getSelectionText() ?? '';
    const target = sel.trim() ? sel : activeTab.sqlText;
    const res = formatSql(target, {
      keywordCase: settings.editor.uppercase_keywords ? 'upper' : 'preserve',
      tabWidth: settings.editor.tab_size,
    });
    if (res.error) {
      pushToast(`${t('editor.formatFailedTitle')}: ${res.error}`, 'error');
      return;
    }
    editorRef?.replaceDocumentOrSelection(res.formatted, Boolean(sel.trim()));
  }

  function openTabMenu(ev: MouseEvent, tabId: string): void {
    ev.preventDefault();
    menuTabId = tabId;
    menuX = ev.clientX;
    menuY = ev.clientY;
    menuOpen = true;
  }

  function buildTabMenuItems(): ContextMenuItem[] {
    return [
      {
        id: 'close',
        label: t('editor.closeTab'),
        action: () => requestCloseTab(menuTabId),
      },
      {
        id: 'close-others',
        label: t('editor.closeOthers'),
        action: () => closeOtherTabs(menuTabId),
      },
      {
        id: 'close-right',
        label: t('editor.closeRight'),
        action: () => closeTabsToRight(menuTabId),
      },
      { id: 'sep-1', label: '', separator: true },
      {
        id: 'rename',
        label: t('editor.renameTab'),
        action: () => openRenameTabPrompt(menuTabId),
      },
    ];
  }

  function applyObjectDdl(): void {
    if (!activeTab?.objectDdl || !onReviewSql) return;
    const trimmed = activeTab.sqlText.trim();
    if (!trimmed) return;
    const { kind, schema, objectName } = activeTab.objectDdl;
    const stmts: string[] = [];
    if (objectName && (kind === 'procedure' || kind === 'function')) {
      const kw = kind === 'procedure' ? 'PROCEDURE' : 'FUNCTION';
      const qObj = `\`${schema.replaceAll('`', '``')}\`.\`${objectName.replaceAll('`', '``')}\``;
      stmts.push(`DROP ${kw} IF EXISTS ${qObj}`);
    }
    stmts.push(trimmed.replace(/;+$/, ''));
    onReviewSql(schema, stmts);
  }

  function handleLimitChange(ev: Event): void {
    if (!activeTab) return;
    const val = Number((ev.currentTarget as HTMLSelectElement).value);
    void setConnectionRowLimitForTab(activeTab, val);
  }

  async function handleDefaultSchemaChange(ev: Event): Promise<void> {
    if (!activeSession) return;
    const nextSchema = (ev.currentTarget as HTMLSelectElement).value;
    if (!nextSchema) return;
    switchingSchema = true;
    try {
      await changeDefaultSchema(activeSession.session_id, nextSchema);
      syncTabsSchemaForSession(activeSession.connection_id, nextSchema);
      pushToast(t('editor.defaultSchemaChanged', { schema: nextSchema }), 'info');
    } catch (err) {
      pushToast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      switchingSchema = false;
    }
  }

  function formatProgressText(tab: EditorTabState): string {
    const p = tab.progress;
    if (!p) return t('editor.running');
    if (p.total_statements > 1) {
      return t('editor.progressBatch', {
        current: p.current_index + 1,
        total: p.total_statements,
        pct: p.percent,
      });
    }
    return t('editor.progressSingle', {
      phase: p.phase,
      rows: p.rows_fetched,
      ms: Number(p.elapsed_ms),
    });
  }
</script>

<div class="qf-editor-workspace">
  <!-- Tab Bar -->
  <div class="qf-tab-bar" role="tablist">
    {#each tabs as tab (tab.id)}
      <div
        class="qf-tab-item {tab.id === activeTabId ? 'is-active' : ''}"
        role="tab"
        tabindex="0"
        aria-selected={tab.id === activeTabId}
        draggable="true"
        ondragstart={() => (draggedTabId = tab.id)}
        ondragover={(e) => e.preventDefault()}
        ondrop={() => {
          if (draggedTabId) reorderTabs(draggedTabId, tab.id);
          draggedTabId = null;
        }}
        onclick={() => selectTab(tab.id)}
        onkeydown={(e) => e.key === 'Enter' && selectTab(tab.id)}
        oncontextmenu={(e) => openTabMenu(e, tab.id)}
      >
        <Icon name={tab.isRunning ? 'loading' : 'file-sql'} size={13} spin={tab.isRunning} />
        <span class="qf-tab-title">{tab.title}</span>
        {#if tab.inTransaction}
          <span class="qf-tab-tx" title={t('editor.openTransaction')}>TX</span>
        {/if}
        {#if tab.isDirty}
          <span class="qf-tab-dirty" title={t('editor.unsavedChanges')}>●</span>
        {/if}
        <button
          type="button"
          class="qf-tab-close"
          aria-label={t('editor.closeTab')}
          onclick={(e) => {
            e.stopPropagation();
            requestCloseTab(tab.id);
          }}
        >
          ×
        </button>
      </div>
    {/each}
    <button
      type="button"
      class="qf-tab-add"
      title={t('shell.newQueryTab')}
      onclick={() => createNewTab()}
    >
      <Icon name="plus" size={14} />
    </button>
  </div>

  {#if activeTab}
    <!-- Editor Toolbar -->
    <div class="qf-editor-toolbar">
      <div class="qf-toolbar-group">
        <Button
          variant="primary"
          size="sm"
          icon="execute"
          loading={activeTab.isRunning}
          disabled={!activeSession || activeTab.isRunning}
          onclick={executeActiveAllOrSelection}
        >
          {t('editor.execute')}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          icon="execute-current"
          disabled={!activeSession || activeTab.isRunning}
          onclick={executeActiveCurrent}
        >
          {t('editor.executeCurrent')}
        </Button>
        <Button
          variant="danger"
          size="sm"
          icon="stop"
          disabled={!activeTab.isRunning}
          onclick={() => activeTab && void stopTabQuery(activeTab.id)}
        >
          {t('editor.stop')}
        </Button>
        {#if activeTab.isRunning}
          <span class="qf-running-pill" role="status" aria-live="polite">
            <Icon name="loading" size={12} spin />
            <span>{t('editor.running')} ({runningElapsedMs} ms)</span>
          </span>
        {/if}
        <Button variant="ghost" size="sm" icon="code" onclick={formatActiveTab}>
          {t('editor.format')}
        </Button>
        {#if onExplain}
          <Button
            variant="ghost"
            size="sm"
            icon="spark"
            disabled={!activeSession || activeTab.isRunning}
            onclick={() => triggerExplain('json')}
          >
            {t('explain.btnExplain')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={!activeSession || activeTab.isRunning}
            onclick={() => triggerExplain('analyze')}
          >
            {t('explain.btnAnalyze')}
          </Button>
        {/if}
        <Button variant="ghost" size="sm" icon="info" onclick={() => (guideOpen = !guideOpen)}>
          {t('guide.toggleBtn')}
        </Button>
      </div>

      <div class="qf-toolbar-group">
        <label class="qf-toolbar-label" title={t('editor.defaultSchemaLabel')}>
          <Icon name="schema" size={13} />
          <select
            class="qf-schema-select"
            aria-label={t('editor.defaultSchemaLabel')}
            disabled={!activeSession || activeTab.isRunning || switchingSchema}
            value={effectiveSchema ?? ''}
            onchange={handleDefaultSchemaChange}
          >
            <option value="" disabled>{t('app.noSchema')}</option>
            {#each availableSchemas as s (s.name)}
              <option value={s.name}>{s.name}</option>
            {/each}
          </select>
        </label>

        <label class="qf-toolbar-label">
          <span>{t('editor.limitLabel')}</span>
          <select class="qf-limit-select" value={effectiveLimit} onchange={handleLimitChange}>
            {#each ROW_LIMIT_PRESETS as preset (preset)}
              <option value={preset}>
                {preset === 0 ? t('editor.dontLimit') : preset}
              </option>
            {/each}
          </select>
        </label>

        <label class="qf-toolbar-check">
          <input type="checkbox" bind:checked={activeTab.stopOnError} />
          <span>{t('editor.stopOnError')}</span>
        </label>

        <label class="qf-toolbar-check">
          <input
            type="checkbox"
            checked={activeTab.autoCommit}
            onchange={() => activeTab && void toggleTabAutocommit(activeTab.id)}
          />
          <span>{t('editor.autoCommit')}</span>
        </label>

        {#if !activeTab.autoCommit || activeTab.inTransaction}
          <Button
            variant="secondary"
            size="sm"
            disabled={!activeSession || !activeTab.inTransaction}
            onclick={() => activeTab && void commitActiveTabTx(activeTab.id)}
          >
            {t('editor.commit')}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={!activeSession || !activeTab.inTransaction}
            onclick={() => activeTab && void rollbackActiveTabTx(activeTab.id)}
          >
            {t('editor.rollback')}
          </Button>
        {/if}
        {#if activeTab.objectDdl && onReviewSql}
          <Button
            variant="primary"
            size="sm"
            icon="check"
            disabled={!activeSession}
            onclick={applyObjectDdl}
          >
            {t('schema.reviewApply')}
          </Button>
        {/if}
      </div>
    </div>

    {#if activeTab.objectDdl?.objectName && (activeTab.objectDdl.kind === 'procedure' || activeTab.objectDdl.kind === 'function')}
      <div class="qf-object-ddl-warn">
        <Icon name="warning" size={14} />
        <span>{t('schema.grantLossWarning')}</span>
      </div>
    {/if}

    <div class="qf-editor-body-row">
      {#if activeTab.isRunning}
        <div class="qf-progress-strip">
          <div class="qf-progress-fill" style:width={`${activeTab.progress?.percent ?? 10}%`}></div>
          {#if activeTab.progress}
            <span class="qf-progress-text">{formatProgressText(activeTab)}</span>
          {/if}
        </div>
      {/if}
      <div class="qf-editor-main-col">
        <SqlEditor
          bind:this={editorRef}
          value={activeTab.sqlText}
          cursorOffset={activeTab.cursorOffset}
          scrollTop={activeTab.scrollTop}
          sessionId={activeSession?.session_id ?? ''}
          currentSchema={effectiveSchema}
          errorDiagnostic={activeTab.errorDiagnostic}
          onchange={(val, cur, sel) => activeTab && updateTabContent(activeTab.id, val, cur, sel)}
          oncursorchange={(cur, sel) => activeTab && updateTabCursor(activeTab.id, cur, sel)}
          onscrollchange={(top) => activeTab && updateTabScroll(activeTab.id, top)}
        />
      </div>
      {#if guideOpen}
        <SqlGuidePanel
          sql={activeTab.sqlText}
          cursorOffset={activeTab.cursorOffset}
          onInsertSql={(txt) => editorRef?.insertTextAtCursor(txt)}
          onRunSample={(selSql) => activeTab && void runTabQuery(activeTab.id, 'all', selSql)}
          onClose={() => (guideOpen = false)}
        />
      {/if}
    </div>
  {/if}
</div>

<Dialog
  open={dmlAnalyzeSql !== null}
  title={t('explain.dmlAnalyzeTitle')}
  width="440px"
  onClose={() => (dmlAnalyzeSql = null)}
>
  <p>{t('explain.dmlAnalyzeDesc')}</p>
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (dmlAnalyzeSql = null)}>{t('common.cancel')}</Button>
    <Button
      variant="primary"
      onclick={() => {
        if (dmlAnalyzeSql && onExplain) {
          const s = dmlAnalyzeSql;
          dmlAnalyzeSql = null;
          onExplain(s, 'analyze', true);
        }
      }}
    >
      {t('explain.dmlAnalyzeConfirm')}
    </Button>
  {/snippet}
</Dialog>

<ContextMenu
  open={menuOpen}
  x={menuX}
  y={menuY}
  items={buildTabMenuItems()}
  onClose={() => (menuOpen = false)}
/>

<!-- Open Transaction Close Prompt -->
<Dialog
  open={prompt?.kind === 'close-tx'}
  title={t('editor.openTxTitle')}
  width="440px"
  onClose={clearPendingPrompt}
>
  <p>{t('editor.openTxDesc')}</p>
  {#snippet footer()}
    <Button variant="ghost" onclick={clearPendingPrompt}>{t('common.cancel')}</Button>
    <Button
      variant="danger"
      onclick={async () => {
        if (prompt?.kind === 'close-tx') {
          const id = prompt.tabId;
          clearPendingPrompt();
          await rollbackActiveTabTx(id).catch(() => {});
          await forceCloseTab(id);
        }
      }}
    >
      {t('editor.rollbackAndClose')}
    </Button>
    <Button
      variant="primary"
      onclick={async () => {
        if (prompt?.kind === 'close-tx') {
          const id = prompt.tabId;
          clearPendingPrompt();
          await commitActiveTabTx(id).catch(() => {});
          await forceCloseTab(id);
        }
      }}
    >
      {t('editor.commitAndClose')}
    </Button>
  {/snippet}
</Dialog>

<!-- Unsaved Changes Close Prompt -->
<Dialog
  open={prompt?.kind === 'close-dirty'}
  title={t('editor.unsavedTitle')}
  width="420px"
  onClose={clearPendingPrompt}
>
  <p>{t('editor.unsavedDesc')}</p>
  {#snippet footer()}
    <Button variant="ghost" onclick={clearPendingPrompt}>{t('common.cancel')}</Button>
    <Button
      variant="danger"
      onclick={async () => {
        if (prompt?.kind === 'close-dirty') {
          const id = prompt.tabId;
          clearPendingPrompt();
          await forceCloseTab(id);
        }
      }}
    >
      {t('editor.discard')}
    </Button>
    <Button
      variant="primary"
      onclick={async () => {
        if (prompt?.kind === 'close-dirty') {
          const id = prompt.tabId;
          clearPendingPrompt();
          const saved = await saveTabToFile(id);
          if (saved) await forceCloseTab(id);
        }
      }}
    >
      {t('editor.saveAndClose')}
    </Button>
  {/snippet}
</Dialog>

<!-- External File Change Prompt -->
<Dialog
  open={prompt?.kind === 'external-change'}
  title={t('editor.externalChangeTitle')}
  width="420px"
  onClose={clearPendingPrompt}
>
  <p>{t('editor.externalChangeDesc')}</p>
  {#snippet footer()}
    <Button variant="ghost" onclick={clearPendingPrompt}>{t('editor.keepMine')}</Button>
    <Button
      variant="primary"
      onclick={async () => {
        if (prompt?.kind === 'external-change') {
          const id = prompt.tabId;
          clearPendingPrompt();
          await reloadTabFromDisk(id);
        }
      }}
    >
      {t('editor.reloadFile')}
    </Button>
  {/snippet}
</Dialog>

<!-- Rename Tab Prompt -->
<Dialog
  open={prompt?.kind === 'rename'}
  title={t('editor.renameTab')}
  width="380px"
  onClose={clearPendingPrompt}
>
  <Input bind:value={renameValue} />
  {#snippet footer()}
    <Button variant="ghost" onclick={clearPendingPrompt}>{t('common.cancel')}</Button>
    <Button
      variant="primary"
      onclick={() => {
        if (prompt?.kind === 'rename') {
          const id = prompt.tabId;
          clearPendingPrompt();
          renameTab(id, renameValue);
        }
      }}
    >
      {t('common.save')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-editor-workspace {
    position: relative;
    z-index: var(--qf-z-base);
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    min-width: 0;
  }

  .qf-tab-bar {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px var(--qf-space-3) 0;
    background-color: var(--bg-panel);
    border-bottom: var(--qf-border-width) solid var(--border);
    overflow-x: auto;
    flex-shrink: 0;
  }

  .qf-tab-item {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: 5px 10px;
    border-radius: var(--radius-control) var(--radius-control) 0 0;
    background-color: transparent;
    color: var(--fg-muted);
    font-size: 12px;
    cursor: pointer;
    user-select: none;
    border: var(--qf-border-width) solid transparent;
    border-bottom: none;
    max-width: 220px;
  }

  .qf-tab-item:hover {
    background-color: var(--bg-hover);
    color: var(--fg-default);
  }

  .qf-tab-item.is-active {
    background-color: var(--bg-app);
    color: var(--fg-default);
    border-color: var(--border);
    font-weight: 600;
  }

  .qf-tab-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-tab-tx {
    font-size: 10px;
    padding: 1px 4px;
    border-radius: 4px;
    background-color: var(--warning-soft, var(--accent-soft));
    color: var(--warning);
    font-weight: 700;
  }

  .qf-tab-dirty {
    color: var(--accent);
    font-size: 10px;
  }

  .qf-tab-close {
    border: none;
    background: transparent;
    color: var(--fg-subtle);
    cursor: pointer;
    padding: 0 3px;
    line-height: 1;
    border-radius: 3px;
  }

  .qf-tab-close:hover {
    background-color: var(--bg-hover);
    color: var(--fg-default);
  }

  .qf-tab-add {
    border: none;
    background: transparent;
    color: var(--fg-muted);
    cursor: pointer;
    padding: 4px 6px;
    border-radius: var(--radius-control);
  }

  .qf-tab-add:hover {
    background-color: var(--bg-hover);
    color: var(--fg-default);
  }

  .qf-editor-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--qf-space-3);
    padding: var(--qf-space-2) var(--qf-space-4);
    background-color: var(--bg-elevated);
    border-bottom: var(--qf-border-width) solid var(--border);
    flex-shrink: 0;
  }

  .qf-toolbar-group {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    flex-wrap: wrap;
  }

  .qf-toolbar-label {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-limit-select,
  .qf-schema-select {
    background-color: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    padding: 2px 6px;
    font-size: 12px;
  }

  .qf-schema-select {
    max-width: 170px;
  }

  .qf-running-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--accent);
    background-color: var(--accent-soft);
    color: var(--accent);
    font-size: 11px;
    font-weight: 600;
  }

  .qf-toolbar-check {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--fg-muted);
    cursor: pointer;
  }

  .qf-progress-strip {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    z-index: 10;
    pointer-events: none;
    background-color: transparent;
  }

  .qf-progress-fill {
    height: 100%;
    background-color: var(--accent);
    transition: width 120ms linear;
  }

  .qf-progress-text {
    position: absolute;
    top: 6px;
    right: 12px;
    padding: 2px 8px;
    border-radius: var(--radius-control);
    background-color: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    font-size: 11px;
    color: var(--fg-default);
    box-shadow: var(--qf-shadow-sm);
  }

  .qf-editor-body-row {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .qf-object-ddl-warn {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: 5px var(--qf-space-3);
    background: var(--bg-panel);
    border-bottom: var(--qf-border-width) solid var(--warning);
    color: var(--warning);
    font-size: 12px;
  }

  .qf-editor-main-col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
</style>
