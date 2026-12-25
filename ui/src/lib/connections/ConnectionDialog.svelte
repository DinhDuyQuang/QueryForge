<script lang="ts">
  import { open as openFileDialog } from '@tauri-apps/plugin-dialog';
  import {
    Button,
    ConfirmDialog,
    Dialog,
    Input,
    NumberInput,
    PasswordInput,
    ProgressBar,
    Select,
    pushToast,
  } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { getErrorExplanation, t, translateError } from '../i18n/index.svelte';
  import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';
  import type { ConnectionMethod } from '../ipc/bindings/ConnectionMethod';
  import type { PasswordMode } from '../ipc/bindings/PasswordMode';
  import type { SshAuth } from '../ipc/bindings/SshAuth';
  import type { TestReport } from '../ipc/bindings/TestReport';
  import type { TlsMode } from '../ipc/bindings/TlsMode';
  import { normalizeAppError } from '../ipc/client';
  import { clearConnectionSecrets, testConnection, trustSshHostKey } from '../ipc/connections';
  import { ACCENT_PALETTE } from '../themes/skins';
  import { getFolders, saveConnectionProfile } from './store.svelte';

  interface Props {
    open: boolean;
    initial?: ConnectionConfig | null;
    defaultFolderId?: string | null;
    onClose: () => void;
    onSaved?: (saved: ConnectionConfig) => void;
  }

  let {
    open = $bindable(),
    initial = null,
    defaultFolderId = null,
    onClose,
    onSaved,
  }: Props = $props();

  type TabId = 'params' | 'ssl' | 'advanced';
  let activeTab = $state<TabId>('params');

  let connId = $state('');
  let name = $state('');
  let folderId = $state<string>('');
  let method = $state<ConnectionMethod>('tcp');
  let host = $state('127.0.0.1');
  let port = $state(3306);
  let username = $state('root');
  let mysqlPassword = $state('');
  let defaultSchema = $state('');

  let sshHost = $state('');
  let sshPort = $state(22);
  let sshUsername = $state('');
  let sshAuthKind = $state<'password' | 'key_file' | 'key_file_with_passphrase'>('password');
  let sshPassword = $state('');
  let sshKeyPath = $state('');
  let sshPassphrase = $state('');

  let tlsMode = $state<TlsMode>('preferred');
  let tlsCaPath = $state('');
  let tlsCertPath = $state('');
  let tlsKeyPath = $state('');

  let rowLimit = $state(1000);
  let colorTag = $state('');
  let passwordMode = $state<PasswordMode>('store');

  let dirty = $state(false);
  let unsavedConfirmOpen = $state(false);
  let saving = $state(false);
  let testing = $state(false);
  let testProgress = $state(0);
  let testReport = $state<TestReport | null>(null);
  let nameError = $state('');

  const folders = $derived(getFolders());
  const isEditing = $derived(Boolean(connId));
  const summaryErrorInfo = $derived(
    testReport?.summary_error ? getErrorExplanation(testReport.summary_error) : null,
  );

  function loadFromInitial(): void {
    const src = initial;
    connId = src?.id ?? '';
    name = src?.name ?? '';
    folderId = src?.folder_id ?? defaultFolderId ?? '';
    method = src?.method ?? 'tcp';
    host = src?.mysql.host ?? '127.0.0.1';
    port = src?.mysql.port ?? 3306;
    username = src?.mysql.username ?? 'root';
    defaultSchema = src?.mysql.default_schema ?? '';
    mysqlPassword = '';

    sshHost = src?.ssh?.host ?? '';
    sshPort = src?.ssh?.port ?? 22;
    sshUsername = src?.ssh?.username ?? '';
    sshPassword = '';
    sshPassphrase = '';
    if (src?.ssh?.auth.kind === 'key_file') {
      sshAuthKind = 'key_file';
      sshKeyPath = src.ssh.auth.path;
    } else if (src?.ssh?.auth.kind === 'key_file_with_passphrase') {
      sshAuthKind = 'key_file_with_passphrase';
      sshKeyPath = src.ssh.auth.path;
    } else {
      sshAuthKind = 'password';
      sshKeyPath = '';
    }

    tlsMode = src?.tls.mode ?? 'preferred';
    tlsCaPath = src?.tls.ca_path ?? '';
    tlsCertPath = src?.tls.cert_path ?? '';
    tlsKeyPath = src?.tls.key_path ?? '';

    rowLimit = src?.row_limit ?? 1000;
    colorTag = src?.color_tag ?? '';
    passwordMode = src?.password_mode ?? 'store';

    activeTab = 'params';
    dirty = false;
    testReport = null;
    nameError = '';
  }

  $effect(() => {
    if (open) {
      loadFromInitial();
    }
  });

  function buildConfig(): ConnectionConfig {
    let sshAuth: SshAuth = { kind: 'password' };
    if (sshAuthKind === 'key_file') {
      sshAuth = { kind: 'key_file', path: sshKeyPath.trim() };
    } else if (sshAuthKind === 'key_file_with_passphrase') {
      sshAuth = { kind: 'key_file_with_passphrase', path: sshKeyPath.trim() };
    }

    return {
      id: connId,
      name: name.trim(),
      folder_id: folderId || null,
      method,
      mysql: {
        host: host.trim(),
        port,
        username: username.trim(),
        default_schema: defaultSchema.trim() || null,
      },
      ssh:
        method === 'tcp_over_ssh'
          ? {
              host: sshHost.trim(),
              port: sshPort,
              username: sshUsername.trim(),
              auth: sshAuth,
            }
          : null,
      tls: {
        mode: tlsMode,
        ca_path: tlsCaPath.trim() || null,
        cert_path: tlsCertPath.trim() || null,
        key_path: tlsKeyPath.trim() || null,
      },
      row_limit: rowLimit,
      color_tag: colorTag || null,
      password_mode: passwordMode,
      sort_order: initial?.sort_order ?? 0n,
    };
  }

  function buildSecrets() {
    return {
      mysql_password: mysqlPassword || null,
      ssh_password: sshPassword || null,
      ssh_key_passphrase: sshPassphrase || null,
    };
  }

  async function pickFile(assign: (path: string) => void): Promise<void> {
    try {
      const selected = await openFileDialog({ multiple: false, directory: false });
      if (typeof selected === 'string') {
        assign(selected);
        dirty = true;
      }
    } catch {
      // ignore outside Tauri
    }
  }

  async function handleTest(): Promise<void> {
    if (!name.trim()) {
      nameError = t('errors.Validation.Required');
      return;
    }
    nameError = '';
    testing = true;
    testProgress = 10;
    testReport = null;
    try {
      const cfg = buildConfig();
      const rep = await testConnection(cfg, buildSecrets(), (ev) => {
        if (ev.type === 'progress' && ev.progress.percent !== null) {
          testProgress = ev.progress.percent;
        }
      });
      testReport = rep;
      testProgress = 100;
    } catch (err) {
      const appErr = normalizeAppError(err);
      testReport = {
        success: false,
        steps: [],
        server_info: null,
        summary_error: appErr,
      };
    } finally {
      testing = false;
    }
  }

  async function handleTrustFromTest(): Promise<void> {
    const err = testReport?.summary_error;
    if (!err || err.code !== 'Ssh.HostKeyUnknown' || !sshHost.trim()) return;
    await trustSshHostKey(
      sshHost.trim(),
      sshPort,
      err.params.key_type ?? 'ssh-ed25519',
      err.params.fingerprint ?? '',
    );
    await handleTest();
  }

  async function handleSave(): Promise<void> {
    if (!name.trim()) {
      nameError = t('errors.Validation.Required');
      activeTab = 'params';
      return;
    }
    nameError = '';
    saving = true;
    try {
      const saved = await saveConnectionProfile(buildConfig(), buildSecrets());
      dirty = false;
      open = false;
      onSaved?.(saved);
      onClose();
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      saving = false;
    }
  }

  async function handleClearPassword(): Promise<void> {
    if (!connId) return;
    try {
      await clearConnectionSecrets(connId);
      mysqlPassword = '';
      sshPassword = '';
      sshPassphrase = '';
      pushToast(t('connections.passwordCleared'), 'info');
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  function requestClose(): void {
    if (dirty) {
      unsavedConfirmOpen = true;
      return;
    }
    open = false;
    onClose();
  }
</script>

<Dialog
  bind:open
  title={isEditing ? t('connections.editConnection') : t('connections.newConnection')}
  width="600px"
  onClose={requestClose}
>
  <form
    class="qf-conn-form"
    onsubmit={(e) => {
      e.preventDefault();
      void handleSave();
    }}
  >
    <div class="qf-conn-tabs" role="tablist">
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'params'}
        class="qf-conn-tab {activeTab === 'params' ? 'is-active' : ''}"
        onclick={() => (activeTab = 'params')}
      >
        {t('connections.tabParameters')}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'ssl'}
        class="qf-conn-tab {activeTab === 'ssl' ? 'is-active' : ''}"
        onclick={() => (activeTab = 'ssl')}
      >
        {t('connections.tabSsl')}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={activeTab === 'advanced'}
        class="qf-conn-tab {activeTab === 'advanced' ? 'is-active' : ''}"
        onclick={() => (activeTab = 'advanced')}
      >
        {t('connections.tabAdvanced')}
      </button>
    </div>

    {#if activeTab === 'params'}
      <div class="qf-conn-grid">
        <Input
          label={t('connections.nameLabel')}
          bind:value={name}
          error={nameError}
          oninput={() => (dirty = true)}
        />
        <Select
          label={t('connections.methodLabel')}
          value={method}
          options={[
            { value: 'tcp', label: t('connections.methodTcp') },
            { value: 'tcp_over_ssh', label: t('connections.methodSsh') },
          ]}
          onchange={(v) => {
            method = v as ConnectionMethod;
            dirty = true;
          }}
        />

        {#if method === 'tcp_over_ssh'}
          <div class="qf-section-box">
            <div class="qf-row-2-1">
              <Input
                label={t('connections.sshHost')}
                bind:value={sshHost}
                oninput={() => (dirty = true)}
              />
              <NumberInput
                label={t('connections.sshPort')}
                bind:value={sshPort}
                min={1}
                max={65535}
                onchange={() => (dirty = true)}
              />
            </div>
            <div class="qf-row-2">
              <Input
                label={t('connections.sshUser')}
                bind:value={sshUsername}
                oninput={() => (dirty = true)}
              />
              <Select
                label={t('connections.sshAuthLabel')}
                value={sshAuthKind}
                options={[
                  { value: 'password', label: t('connections.sshAuthPassword') },
                  { value: 'key_file', label: t('connections.sshAuthKey') },
                  {
                    value: 'key_file_with_passphrase',
                    label: t('connections.sshAuthKeyPassphrase'),
                  },
                ]}
                onchange={(v) => {
                  sshAuthKind = v as typeof sshAuthKind;
                  dirty = true;
                }}
              />
            </div>

            {#if sshAuthKind === 'password'}
              <PasswordInput
                label={t('connections.sshPassword')}
                bind:value={sshPassword}
                placeholder={isEditing ? t('connections.passwordKeepHint') : ''}
              />
            {:else}
              <div class="qf-file-row">
                <Input
                  label={t('connections.sshKeyFile')}
                  bind:value={sshKeyPath}
                  oninput={() => (dirty = true)}
                />
                <Button variant="secondary" onclick={() => void pickFile((p) => (sshKeyPath = p))}>
                  {t('connections.browse')}
                </Button>
              </div>
              {#if sshAuthKind === 'key_file_with_passphrase'}
                <PasswordInput
                  label={t('connections.sshPassphrase')}
                  bind:value={sshPassphrase}
                  placeholder={isEditing ? t('connections.passwordKeepHint') : ''}
                />
              {/if}
            {/if}
          </div>
        {/if}

        <div class="qf-row-2-1">
          <Input
            label={t('connections.mysqlHost')}
            bind:value={host}
            oninput={() => (dirty = true)}
          />
          <NumberInput
            label={t('connections.mysqlPort')}
            bind:value={port}
            min={1}
            max={65535}
            onchange={() => (dirty = true)}
          />
        </div>

        <div class="qf-row-2">
          <Input
            label={t('connections.mysqlUser')}
            bind:value={username}
            oninput={() => (dirty = true)}
          />
          <PasswordInput
            label={t('connections.mysqlPassword')}
            bind:value={mysqlPassword}
            placeholder={isEditing ? t('connections.passwordKeepHint') : ''}
          />
        </div>

        {#if isEditing}
          <div class="qf-inline-actions">
            <Button variant="ghost" size="sm" onclick={() => void handleClearPassword()}>
              {t('connections.clearSavedPassword')}
            </Button>
          </div>
        {/if}
      </div>
    {:else if activeTab === 'ssl'}
      <div class="qf-conn-grid">
        <Select
          label={t('connections.tlsMode')}
          value={tlsMode}
          options={[
            { value: 'disabled', label: t('connections.tlsDisabled') },
            { value: 'preferred', label: t('connections.tlsPreferred') },
            { value: 'required', label: t('connections.tlsRequired') },
            { value: 'verify_ca', label: t('connections.tlsVerifyCa') },
            { value: 'verify_identity', label: t('connections.tlsVerifyIdentity') },
          ]}
          onchange={(v) => {
            tlsMode = v as TlsMode;
            dirty = true;
          }}
        />
        <div class="qf-file-row">
          <Input
            label={t('connections.tlsCaPath')}
            bind:value={tlsCaPath}
            oninput={() => (dirty = true)}
          />
          <Button variant="secondary" onclick={() => void pickFile((p) => (tlsCaPath = p))}>
            {t('connections.browse')}
          </Button>
        </div>
        <div class="qf-file-row">
          <Input
            label={t('connections.tlsCertPath')}
            bind:value={tlsCertPath}
            oninput={() => (dirty = true)}
          />
          <Button variant="secondary" onclick={() => void pickFile((p) => (tlsCertPath = p))}>
            {t('connections.browse')}
          </Button>
        </div>
        <div class="qf-file-row">
          <Input
            label={t('connections.tlsKeyPath')}
            bind:value={tlsKeyPath}
            oninput={() => (dirty = true)}
          />
          <Button variant="secondary" onclick={() => void pickFile((p) => (tlsKeyPath = p))}>
            {t('connections.browse')}
          </Button>
        </div>
      </div>
    {:else}
      <div class="qf-conn-grid">
        <Input
          label={t('connections.defaultSchema')}
          bind:value={defaultSchema}
          oninput={() => (dirty = true)}
        />
        <div class="qf-row-2">
          <NumberInput
            label={t('connections.rowLimit')}
            bind:value={rowLimit}
            min={1}
            max={1000000}
            onchange={() => (dirty = true)}
          />
          <Select
            label={t('connections.folderLabel')}
            value={folderId}
            options={[
              { value: '', label: t('connections.moveToRoot') },
              ...folders.map((f) => ({ value: f.id, label: f.name })),
            ]}
            onchange={(v) => {
              folderId = v;
              dirty = true;
            }}
          />
        </div>
        <Select
          label={t('connections.passwordMode')}
          value={passwordMode}
          options={[
            { value: 'store', label: t('connections.passwordStore') },
            { value: 'ask_every_time', label: t('connections.passwordAsk') },
          ]}
          onchange={(v) => {
            passwordMode = v as PasswordMode;
            dirty = true;
          }}
        />
        <div class="qf-color-row">
          <span class="qf-sub-label">{t('connections.colorTag')}</span>
          <div class="qf-swatches">
            <button
              type="button"
              class="qf-swatch-none {!colorTag ? 'is-active' : ''}"
              onclick={() => {
                colorTag = '';
                dirty = true;
              }}
            >
              {t('common.none')}
            </button>
            {#each ACCENT_PALETTE as swatch (swatch.id)}
              <button
                type="button"
                class="qf-swatch {colorTag === swatch.hex ? 'is-active' : ''}"
                style:background-color={swatch.hex}
                aria-label={swatch.label}
                onclick={() => {
                  colorTag = swatch.hex;
                  dirty = true;
                }}
              ></button>
            {/each}
          </div>
        </div>
      </div>
    {/if}

    {#if testing}
      <div class="qf-test-box">
        <span class="qf-test-label">{t('connections.testing')}</span>
        <ProgressBar value={testProgress} max={100} />
      </div>
    {/if}

    {#if testReport}
      <div class="qf-test-report {testReport.success ? 'is-ok' : 'is-fail'}">
        <div class="qf-test-header">
          <Icon name={testReport.success ? 'success' : 'error'} size={16} />
          <strong>
            {testReport.success ? t('connections.testSuccess') : t('connections.testFailed')}
          </strong>
          {#if testReport.server_info}
            <span class="qf-server-meta">
              MySQL {testReport.server_info.version}
              {#if testReport.server_info.tls_cipher}
                • TLS ({testReport.server_info.tls_cipher})
              {/if}
            </span>
          {/if}
        </div>

        {#if testReport.steps.length > 0}
          <ul class="qf-step-list">
            {#each testReport.steps as st (st.step)}
              <li class="qf-step-item">
                <Icon name={st.status === 'passed' ? 'check' : 'close'} size={12} />
                <span class="qf-step-name">{st.step}</span>
                <span class="qf-step-ms">{st.duration_ms} ms</span>
              </li>
            {/each}
          </ul>
        {/if}

        {#if testReport.summary_error && summaryErrorInfo}
          <div class="qf-err-detail">
            <div class="qf-err-title">{summaryErrorInfo.code}: {summaryErrorInfo.title}</div>
            {#if summaryErrorInfo.detail}
              <div class="qf-err-raw">{summaryErrorInfo.detail}</div>
            {/if}
            <div class="qf-err-cols">
              <div>
                <strong>{t('connections.possibleCauses')}</strong>
                <ul>
                  {#each summaryErrorInfo.causes as c (c)}
                    <li>{c}</li>
                  {/each}
                </ul>
              </div>
              <div>
                <strong>{t('connections.suggestedFixes')}</strong>
                <ul>
                  {#each summaryErrorInfo.fixes as f (f)}
                    <li>{f}</li>
                  {/each}
                </ul>
              </div>
            </div>
            {#if testReport.summary_error.code === 'Ssh.HostKeyUnknown'}
              <Button variant="primary" size="sm" onclick={() => void handleTrustFromTest()}>
                {t('connections.hostKeyTrust')}
              </Button>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </form>

  {#snippet footer()}
    <div class="qf-footer-split">
      <Button variant="secondary" loading={testing} onclick={() => void handleTest()}>
        {t('connections.testConnection')}
      </Button>
      <div class="qf-footer-right">
        <Button variant="ghost" onclick={requestClose}>{t('common.cancel')}</Button>
        <Button variant="primary" loading={saving} onclick={() => void handleSave()}>
          {t('common.save')}
        </Button>
      </div>
    </div>
  {/snippet}
</Dialog>

<ConfirmDialog
  bind:open={unsavedConfirmOpen}
  title={t('connections.unsavedTitle')}
  message={t('connections.unsavedMsg')}
  danger
  onConfirm={() => {
    dirty = false;
    open = false;
    onClose();
  }}
/>

<style>
  .qf-conn-form {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-4);
  }

  .qf-conn-tabs {
    display: flex;
    gap: var(--qf-space-2);
    border-bottom: var(--qf-border-width) solid var(--border);
    padding-bottom: var(--qf-space-3);
  }

  .qf-conn-tab {
    border: none;
    background: transparent;
    color: var(--fg-muted);
    padding: var(--qf-space-2) var(--qf-space-4);
    border-radius: var(--radius-control);
    cursor: pointer;
  }

  .qf-conn-tab.is-active {
    background: var(--bg-active);
    color: var(--fg-default);
    font-weight: 600;
  }

  .qf-conn-grid {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-section-box {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    padding: var(--qf-space-4);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-panel);
    background: var(--bg-elevated);
  }

  .qf-row-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--qf-space-3);
  }

  .qf-row-2-1 {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: var(--qf-space-3);
  }

  .qf-file-row {
    display: flex;
    align-items: flex-end;
    gap: var(--qf-space-2);
  }

  .qf-inline-actions {
    display: flex;
    justify-content: flex-end;
  }

  .qf-color-row {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
  }

  .qf-sub-label {
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-swatches {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
  }

  .qf-swatch {
    width: 20px;
    height: 20px;
    border-radius: var(--qf-radius-full);
    border: 2px solid transparent;
    cursor: pointer;
  }

  .qf-swatch.is-active {
    border-color: var(--fg-default);
  }

  .qf-swatch-none {
    padding: 2px 8px;
    font-size: 11px;
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg-app);
    color: var(--fg-muted);
    cursor: pointer;
  }

  .qf-swatch-none.is-active {
    border-color: var(--accent);
    color: var(--fg-default);
  }

  .qf-test-box {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
  }

  .qf-test-label {
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-test-report {
    padding: var(--qf-space-4);
    border-radius: var(--radius-panel);
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    font-size: 12px;
  }

  .qf-test-report.is-ok {
    border-left: 3px solid var(--success);
  }

  .qf-test-report.is-fail {
    border-left: 3px solid var(--danger);
  }

  .qf-test-header {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
  }

  .qf-server-meta {
    margin-left: auto;
    color: var(--fg-muted);
    font-size: 11px;
  }

  .qf-step-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .qf-step-item {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    color: var(--fg-muted);
  }

  .qf-step-name {
    flex: 1;
  }

  .qf-err-detail {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
    padding-top: var(--qf-space-2);
    border-top: var(--qf-border-width) solid var(--border);
  }

  .qf-err-title {
    font-weight: 600;
    color: var(--danger);
  }

  .qf-err-raw {
    font-family: var(--editor-font-family);
    font-size: 11px;
    color: var(--fg-muted);
    word-break: break-word;
  }

  .qf-err-cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--qf-space-3);
  }

  .qf-err-cols ul {
    margin: 4px 0 0;
    padding-left: 16px;
  }

  .qf-footer-split {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }

  .qf-footer-right {
    display: flex;
    gap: var(--qf-space-2);
  }
</style>
