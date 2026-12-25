<script lang="ts">
  import {
    Button,
    ConfirmDialog,
    ContextMenu,
    Dialog,
    EmptyState,
    IconButton,
    Input,
    PasswordInput,
    ProgressBar,
    pushToast,
    type ContextMenuItem,
  } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';
  import type { FolderRecord } from '../ipc/bindings/FolderRecord';
  import { normalizeAppError } from '../ipc/client';
  import {
    cancelActiveConnect,
    cloneConnection,
    closeSession,
    createOrUpdateFolder,
    dismissHostKeyPrompt,
    getConnectProgress,
    getConnections,
    getFolders,
    getHostKeyPrompt,
    getSessions,
    isFolderCollapsed,
    moveConnectionToFolder,
    moveFolderToParent,
    openConnectionSession,
    removeConnection,
    removeFolder,
    toggleFolderCollapsed,
  } from './store.svelte';
  import { formatConnectionUri } from './uri';

  interface Props {
    mode: 'home' | 'sidebar';
    onNewConnection: (folderId?: string | null) => void;
    onEditConnection: (conn: ConnectionConfig) => void;
    onConnected?: (conn: ConnectionConfig) => void;
  }

  let { mode, onNewConnection, onEditConnection, onConnected }: Props = $props();

  let search = $state('');
  let ctxOpen = $state(false);
  let ctxX = $state(0);
  let ctxY = $state(0);
  let ctxItems = $state<ContextMenuItem[]>([]);

  let newFolderOpen = $state(false);
  let newFolderName = $state('');
  let newFolderParentId = $state<string | null>(null);
  let editingFolderId = $state<string | null>(null);

  let deleteConnTarget = $state<ConnectionConfig | null>(null);
  let deleteConnOpen = $state(false);

  let deleteFolderTarget = $state<FolderRecord | null>(null);
  let deleteFolderOpen = $state(false);

  let askPassConn = $state<ConnectionConfig | null>(null);
  let askPassOpen = $state(false);
  let askMysqlPw = $state('');
  let askSshPw = $state('');

  let draggingConnId = $state<string | null>(null);

  const folders = $derived(getFolders());
  const connections = $derived(getConnections());
  const sessions = $derived(getSessions());
  const progress = $derived(getConnectProgress());
  const hostKeyPrompt = $derived(getHostKeyPrompt());

  const filteredConnections = $derived(
    connections.filter((c) => {
      const q = search.trim().toLowerCase();
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        c.mysql.host.toLowerCase().includes(q) ||
        c.mysql.username.toLowerCase().includes(q)
      );
    }),
  );
  const ungroupedConnections = $derived(filteredConnections.filter((c) => !c.folder_id));

  function sessionForConn(connId: string) {
    return sessions.find((s) => s.connection_id === connId) ?? null;
  }

  async function connectAndNotify(
    conn: ConnectionConfig,
    secrets: Parameters<typeof openConnectionSession>[1] = null,
  ): Promise<void> {
    if (sessionForConn(conn.id)) {
      onConnected?.(conn);
      return;
    }
    const summary = await openConnectionSession(conn, secrets);
    if (summary) {
      onConnected?.(conn);
    }
  }

  function handleConnect(conn: ConnectionConfig): void {
    if (sessionForConn(conn.id)) {
      onConnected?.(conn);
      return;
    }
    if (conn.password_mode === 'ask_every_time') {
      askPassConn = conn;
      askMysqlPw = '';
      askSshPw = '';
      askPassOpen = true;
      return;
    }
    void connectAndNotify(conn);
  }

  function openConnContextMenu(event: MouseEvent, conn: ConnectionConfig): void {
    event.preventDefault();
    const active = sessionForConn(conn.id);
    const moveChildren: ContextMenuItem[] = [
      {
        id: 'move-root',
        label: t('connections.moveToRoot'),
        action: () => void moveConnectionToFolder(conn.id, null),
      },
      ...folders.map((f) => ({
        id: `move-${f.id}`,
        label: f.name,
        action: () => void moveConnectionToFolder(conn.id, f.id),
      })),
    ];

    ctxItems = [
      active
        ? {
            id: 'disconnect',
            label: t('connections.disconnect'),
            icon: 'stop',
            action: () => void closeSession(active.session_id),
          }
        : {
            id: 'connect',
            label: t('connections.connect'),
            icon: 'execute',
            action: () => handleConnect(conn),
          },
      { id: 'sep1', label: '', separator: true },
      {
        id: 'edit',
        label: t('connections.edit'),
        icon: 'edit',
        action: () => onEditConnection(conn),
      },
      {
        id: 'duplicate',
        label: t('connections.duplicate'),
        icon: 'copy',
        action: () => void cloneConnection(conn.id, false),
      },
      {
        id: 'move',
        label: t('connections.moveToFolder'),
        icon: 'folder',
        children: moveChildren,
      },
      {
        id: 'copy-uri',
        label: t('connections.copyUri'),
        icon: 'copy',
        action: () => {
          void navigator.clipboard?.writeText(formatConnectionUri(conn));
          pushToast(t('connections.uriCopied'), 'info');
        },
      },
      { id: 'sep2', label: '', separator: true },
      {
        id: 'delete',
        label: t('connections.delete'),
        icon: 'trash',
        danger: true,
        action: () => {
          deleteConnTarget = conn;
          deleteConnOpen = true;
        },
      },
    ];
    ctxX = event.clientX;
    ctxY = event.clientY;
    ctxOpen = true;
  }

  function openFolderContextMenu(event: MouseEvent, folder: FolderRecord): void {
    event.preventDefault();
    ctxItems = [
      {
        id: 'new-conn',
        label: t('connections.newConnection'),
        icon: 'plus',
        action: () => onNewConnection(folder.id),
      },
      {
        id: 'new-sub',
        label: t('connections.newFolder'),
        icon: 'folder',
        action: () => {
          editingFolderId = null;
          newFolderParentId = folder.id;
          newFolderName = '';
          newFolderOpen = true;
        },
      },
      {
        id: 'rename',
        label: t('connections.edit'),
        icon: 'edit',
        action: () => {
          editingFolderId = folder.id;
          newFolderParentId = folder.parent_id;
          newFolderName = folder.name;
          newFolderOpen = true;
        },
      },
      {
        id: 'move-root',
        label: t('connections.moveToRoot'),
        icon: 'folder-open',
        disabled: !folder.parent_id,
        action: () => void moveFolderToParent(folder.id, null),
      },
      { id: 'sep', label: '', separator: true },
      {
        id: 'delete-folder',
        label: t('connections.delete'),
        icon: 'trash',
        danger: true,
        action: () => {
          deleteFolderTarget = folder;
          deleteFolderOpen = true;
        },
      },
    ];
    ctxX = event.clientX;
    ctxY = event.clientY;
    ctxOpen = true;
  }

  async function submitFolder(): Promise<void> {
    if (!newFolderName.trim()) return;
    try {
      await createOrUpdateFolder({
        id: editingFolderId ?? '',
        parent_id: newFolderParentId,
        name: newFolderName.trim(),
        sort_order: 0n,
      });
      newFolderOpen = false;
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }
</script>

<div class="qf-conn-list qf-conn-list-{mode}">
  {#if mode === 'home'}
    <div class="qf-home-top-bar">
      <div class="qf-home-top-left">
        <h1 class="qf-home-heading">{t('shell.homeConnectionsTitle')}</h1>
        <Button variant="primary" size="sm" icon="plus" onclick={() => onNewConnection(null)}>
          {t('connections.newConnection')}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          icon="folder"
          onclick={() => {
            editingFolderId = null;
            newFolderParentId = null;
            newFolderName = '';
            newFolderOpen = true;
          }}
        >
          {t('connections.newFolder')}
        </Button>
      </div>
      <div class="qf-home-search">
        <Input bind:value={search} placeholder={t('connections.searchPlaceholder')} />
      </div>
    </div>
  {:else}
    <div class="qf-conn-toolbar">
      <Input bind:value={search} placeholder={t('connections.searchPlaceholder')} />
      <IconButton
        icon="folder"
        label={t('connections.newFolder')}
        size={14}
        onclick={() => {
          editingFolderId = null;
          newFolderParentId = null;
          newFolderName = '';
          newFolderOpen = true;
        }}
      />
      <Button variant="primary" size="sm" icon="plus" onclick={() => onNewConnection(null)}>
        {t('connections.newConnection')}
      </Button>
    </div>
  {/if}

  {#if connections.length === 0 && folders.length === 0}
    <EmptyState
      icon="connection"
      title={t('shell.connectionsEmptyTitle')}
      description={t('shell.connectionsEmptyDesc')}
    >
      {#snippet actions()}
        <Button variant="primary" icon="plus" onclick={() => onNewConnection(null)}>
          {t('connections.newConnection')}
        </Button>
      {/snippet}
    </EmptyState>
  {:else if mode === 'home'}
    {#snippet renderHomeTile(conn: ConnectionConfig)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="qf-conn-tile {sessionForConn(conn.id) ? 'is-connected' : ''}"
        style:border-top-color={conn.color_tag ?? undefined}
        ondblclick={() => handleConnect(conn)}
        oncontextmenu={(e) => openConnContextMenu(e, conn)}
      >
        <div class="qf-tile-head">
          <Icon name="server" size={16} />
          <strong class="qf-tile-name">{conn.name}</strong>
          <div class="qf-tile-badges">
            {#if conn.method === 'tcp_over_ssh'}
              <span class="qf-badge" title="SSH Tunnel">SSH</span>
            {/if}
            {#if conn.tls.mode !== 'disabled'}
              <span class="qf-badge" title="TLS">TLS</span>
            {/if}
          </div>
        </div>
        <div class="qf-tile-sub">{conn.mysql.username}@{conn.mysql.host}:{conn.mysql.port}</div>
        {#if progress?.connectionId === conn.id}
          <div class="qf-tile-prog">
            <ProgressBar value={progress.percent} max={100} />
            <div class="qf-tile-prog-row">
              <span>{progress.step} ({progress.percent}%)</span>
              <Button variant="ghost" size="sm" onclick={() => void cancelActiveConnect()}>
                {t('common.cancel')}
              </Button>
            </div>
          </div>
        {:else}
          <div class="qf-tile-actions">
            {#if sessionForConn(conn.id)}
              <Button variant="primary" size="sm" onclick={() => onConnected?.(conn)}>
                {t('activity.workspace')}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                onclick={() => {
                  const s = sessionForConn(conn.id);
                  if (s) void closeSession(s.session_id);
                }}
              >
                {t('connections.disconnect')}
              </Button>
            {:else}
              <Button variant="primary" size="sm" onclick={() => handleConnect(conn)}>
                {t('connections.connect')}
              </Button>
            {/if}
            <IconButton
              icon="more-horizontal"
              label={t('connections.edit')}
              size={14}
              onclick={(e) => openConnContextMenu(e, conn)}
            />
          </div>
        {/if}
      </div>
    {/snippet}

    <div class="qf-home-sections">
      {#each folders as folder (folder.id)}
        {@const folderConns = filteredConnections.filter((c) => c.folder_id === folder.id)}
        {#if !search.trim() || folderConns.length > 0}
          <section class="qf-home-folder-group">
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="qf-home-folder-header"
              oncontextmenu={(e) => openFolderContextMenu(e, folder)}
            >
              <button
                type="button"
                class="qf-home-folder-toggle"
                onclick={() => toggleFolderCollapsed(folder.id)}
              >
                <Icon
                  name={isFolderCollapsed(folder.id) ? 'chevron-right' : 'chevron-down'}
                  size={14}
                />
                <Icon name={isFolderCollapsed(folder.id) ? 'folder' : 'folder-open'} size={15} />
                <span>{folder.name}</span>
                <span class="qf-badge">{folderConns.length}</span>
              </button>
              <Button
                variant="ghost"
                size="sm"
                icon="plus"
                onclick={() => onNewConnection(folder.id)}
              >
                {t('connections.newConnection')}
              </Button>
            </div>
            {#if !isFolderCollapsed(folder.id)}
              <div class="qf-tile-grid">
                {#each folderConns as conn (conn.id)}
                  {@render renderHomeTile(conn)}
                {/each}
              </div>
            {/if}
          </section>
        {/if}
      {/each}

      {#if ungroupedConnections.length > 0}
        {#if folders.length > 0}
          <div class="qf-home-section-label">{t('shell.ungroupedConnections')}</div>
        {/if}
        <div class="qf-tile-grid">
          {#each ungroupedConnections as conn (conn.id)}
            {@render renderHomeTile(conn)}
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <!-- Sidebar Tree View -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="qf-conn-tree"
      ondragover={(e) => e.preventDefault()}
      ondrop={() => {
        if (draggingConnId) {
          void moveConnectionToFolder(draggingConnId, null);
          draggingConnId = null;
        }
      }}
    >
      {#snippet renderBranch(parentId: string | null, depth: number)}
        {#each folders.filter((f) => f.parent_id === parentId) as folder (folder.id)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="qf-tree-folder"
            style:padding-left="{depth * 14 + 6}px"
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => {
              e.stopPropagation();
              if (draggingConnId) {
                void moveConnectionToFolder(draggingConnId, folder.id);
                draggingConnId = null;
              }
            }}
            oncontextmenu={(e) => openFolderContextMenu(e, folder)}
          >
            <button
              type="button"
              class="qf-tree-btn"
              onclick={() => toggleFolderCollapsed(folder.id)}
            >
              <Icon
                name={isFolderCollapsed(folder.id) ? 'chevron-right' : 'chevron-down'}
                size={12}
              />
              <Icon name={isFolderCollapsed(folder.id) ? 'folder' : 'folder-open'} size={14} />
              <span>{folder.name}</span>
            </button>
          </div>
          {#if !isFolderCollapsed(folder.id)}
            {@render renderBranch(folder.id, depth + 1)}
          {/if}
        {/each}

        {#each filteredConnections.filter((c) => (c.folder_id ?? null) === parentId) as conn (conn.id)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="qf-tree-conn {sessionForConn(conn.id) ? 'is-connected' : ''}"
            style:padding-left="{depth * 14 + 22}px"
            draggable="true"
            ondragstart={() => (draggingConnId = conn.id)}
            ondblclick={() => handleConnect(conn)}
            oncontextmenu={(e) => openConnContextMenu(e, conn)}
          >
            <Icon name={sessionForConn(conn.id) ? 'success' : 'connection'} size={14} />
            <span class="qf-tree-conn-name">{conn.name}</span>
            <span class="qf-tree-conn-host">{conn.mysql.host}:{conn.mysql.port}</span>
          </div>
        {/each}
      {/snippet}

      {@render renderBranch(null, 0)}
    </div>
  {/if}
</div>

<ContextMenu
  bind:open={ctxOpen}
  x={ctxX}
  y={ctxY}
  items={ctxItems}
  onClose={() => (ctxOpen = false)}
/>

<Dialog
  bind:open={newFolderOpen}
  title={t('connections.newFolder')}
  width="380px"
  onClose={() => (newFolderOpen = false)}
>
  <Input label={t('connections.folderName')} bind:value={newFolderName} />
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (newFolderOpen = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" onclick={() => void submitFolder()}>{t('common.save')}</Button>
  {/snippet}
</Dialog>

<ConfirmDialog
  bind:open={deleteConnOpen}
  title={t('connections.deleteConnTitle')}
  message={t('connections.deleteConnMsg', { name: deleteConnTarget?.name ?? '' })}
  danger
  onConfirm={() => {
    if (deleteConnTarget) void removeConnection(deleteConnTarget.id);
  }}
/>

<Dialog
  bind:open={deleteFolderOpen}
  title={t('connections.deleteFolderTitle')}
  width="420px"
  onClose={() => (deleteFolderOpen = false)}
>
  <p class="qf-modal-text">
    {t('connections.deleteFolderMsg', { name: deleteFolderTarget?.name ?? '' })}
  </p>
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (deleteFolderOpen = false)}>{t('common.cancel')}</Button>
    <Button
      variant="secondary"
      onclick={() => {
        if (deleteFolderTarget) void removeFolder(deleteFolderTarget.id, false);
        deleteFolderOpen = false;
      }}
    >
      {t('connections.deleteFolderKeep')}
    </Button>
    <Button
      variant="danger"
      onclick={() => {
        if (deleteFolderTarget) void removeFolder(deleteFolderTarget.id, true);
        deleteFolderOpen = false;
      }}
    >
      {t('connections.deleteFolderAll')}
    </Button>
  {/snippet}
</Dialog>

<Dialog
  bind:open={askPassOpen}
  title={t('connections.askPasswordTitle')}
  width="380px"
  onClose={() => (askPassOpen = false)}
>
  <div class="qf-ask-pw">
    <PasswordInput label={t('connections.mysqlPassword')} bind:value={askMysqlPw} />
    {#if askPassConn?.method === 'tcp_over_ssh'}
      <PasswordInput label={t('connections.sshPassword')} bind:value={askSshPw} />
    {/if}
  </div>
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (askPassOpen = false)}>{t('common.cancel')}</Button>
    <Button
      variant="primary"
      onclick={() => {
        const target = askPassConn;
        askPassOpen = false;
        if (target) {
          void connectAndNotify(target, {
            mysql_password: askMysqlPw || null,
            ssh_password: askSshPw || null,
            ssh_key_passphrase: null,
          });
        }
      }}
    >
      {t('connections.connect')}
    </Button>
  {/snippet}
</Dialog>

{#if hostKeyPrompt}
  <Dialog
    open={true}
    title={t('connections.hostKeyTitle')}
    width="460px"
    onClose={dismissHostKeyPrompt}
  >
    <p class="qf-modal-text">
      {t('connections.hostKeyMsg', { host: hostKeyPrompt.host, port: hostKeyPrompt.port })}
    </p>
    <div class="qf-fp-box">
      <strong>{t('connections.hostKeyFingerprint')} ({hostKeyPrompt.keyType}):</strong>
      <code>{hostKeyPrompt.fingerprint}</code>
    </div>
    {#snippet footer()}
      <Button variant="ghost" onclick={dismissHostKeyPrompt}>{t('common.cancel')}</Button>
      <Button variant="primary" onclick={() => void hostKeyPrompt?.onTrust()}>
        {t('connections.hostKeyTrust')}
      </Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .qf-conn-list {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    height: 100%;
  }

  .qf-conn-toolbar {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-3);
  }

  .qf-home-top-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--qf-space-3);
    padding: var(--qf-space-4) var(--qf-space-5) var(--qf-space-2);
    border-bottom: var(--qf-border-width) solid var(--border);
    background: var(--bg-panel);
  }

  .qf-home-top-left {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    flex-wrap: wrap;
  }

  .qf-home-heading {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    color: var(--fg-default);
  }

  .qf-home-search {
    min-width: 260px;
    flex: 0 1 340px;
  }

  .qf-home-sections {
    flex: 1;
    overflow-y: auto;
    padding: var(--qf-space-4) var(--qf-space-5);
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-5);
  }

  .qf-home-folder-group {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-home-folder-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px;
    border-radius: var(--radius-control);
    background: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
  }

  .qf-home-folder-toggle {
    display: flex;
    align-items: center;
    gap: 8px;
    background: transparent;
    border: none;
    color: var(--fg-default);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    padding: 4px;
  }

  .qf-home-section-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--fg-muted);
    padding: 0 4px;
  }

  .qf-tile-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: var(--qf-space-4);
  }

  .qf-conn-tile {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    padding: var(--qf-space-4);
    background: var(--bg-panel);
    border: var(--qf-border-width) solid var(--border);
    border-top-width: 3px;
    border-radius: var(--radius-panel);
  }

  .qf-conn-tile.is-connected {
    border-color: var(--success);
  }

  .qf-tile-head {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-tile-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-tile-badges {
    display: flex;
    gap: var(--qf-space-1);
  }

  .qf-badge {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: var(--radius-control);
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    color: var(--fg-muted);
  }

  .qf-tile-sub {
    font-size: 11px;
    color: var(--fg-muted);
    font-family: var(--editor-font-family);
  }

  .qf-tile-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .qf-tile-prog {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-1);
  }

  .qf-tile-prog-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-conn-tree {
    flex: 1;
    overflow-y: auto;
    padding-bottom: var(--qf-space-4);
  }

  .qf-tree-folder,
  .qf-tree-conn {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    height: var(--tree-row-h);
    padding-right: var(--qf-space-3);
    cursor: pointer;
  }

  .qf-tree-folder:hover,
  .qf-tree-conn:hover {
    background: var(--bg-hover);
  }

  .qf-tree-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
    border: none;
    background: transparent;
    color: var(--fg-default);
    cursor: pointer;
    padding: 0;
  }

  .qf-tree-conn.is-connected {
    color: var(--success);
  }

  .qf-tree-conn-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .qf-tree-conn-host {
    font-size: 10px;
    color: var(--fg-muted);
  }

  .qf-modal-text {
    margin: 0;
    line-height: 1.5;
  }

  .qf-ask-pw {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-fp-box {
    margin-top: var(--qf-space-3);
    padding: var(--qf-space-3);
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-1);
    word-break: break-all;
  }
</style>
