<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import {
    Button,
    Checkbox,
    EmptyState,
    IconButton,
    Input,
    NumberInput,
    PasswordInput,
    Select,
    Switch,
    Tabs,
    pushToast,
  } from '../components';
  import type { TabItem } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t, translateError } from '../i18n/index.svelte';
  import type { AccountId } from '../ipc/bindings/AccountId';
  import type { CurrentUserCapabilities } from '../ipc/bindings/CurrentUserCapabilities';
  import type { ObjectGrantEntry } from '../ipc/bindings/ObjectGrantEntry';
  import type { PasswordExpireMode } from '../ipc/bindings/PasswordExpireMode';
  import type { SchemaGrantEntry } from '../ipc/bindings/SchemaGrantEntry';
  import type { ServerPrivilegeInfo } from '../ipc/bindings/ServerPrivilegeInfo';
  import type { SessionSummary } from '../ipc/bindings/SessionSummary';
  import type { UserAccountDetail } from '../ipc/bindings/UserAccountDetail';
  import type { UserAccountDraft } from '../ipc/bindings/UserAccountDraft';
  import type { UserAccountSummary } from '../ipc/bindings/UserAccountSummary';
  import type { UserApplyReport } from '../ipc/bindings/UserApplyReport';
  import type { UserQuickAction } from '../ipc/bindings/UserQuickAction';
  import type { UserSqlPlan } from '../ipc/bindings/UserSqlPlan';
  import { normalizeAppError } from '../ipc/client';
  import { metaListColumns, metaListSchemas, metaListTables } from '../ipc/meta';
  import {
    usersApplyChanges,
    usersGetCapabilities,
    usersGetDetail,
    usersListAccounts,
    usersListPrivileges,
    usersPreviewChanges,
    usersPreviewQuickAction,
    usersQuickAction,
  } from '../ipc/users';
  import {
    ADMIN_ROLES,
    ALL_SCHEMA_PRIVS,
    SCHEMA_DDL_PRIVS,
    SCHEMA_OBJECT_PRIVS,
    SCHEMA_OTHER_PRIVS,
    evaluatePasswordStrength,
    matchAdminRoles,
    toggleAdminRole,
  } from './admin-roles';
  import UserReviewSqlDialog from './UserReviewSqlDialog.svelte';

  interface Props {
    session: SessionSummary | null;
  }

  let { session }: Props = $props();

  let loading = $state(false);
  let capabilities = $state<CurrentUserCapabilities | null>(null);
  let privileges = $state<ServerPrivilegeInfo[]>([]);
  let accounts = $state<UserAccountSummary[]>([]);
  let availableSchemas = $state<string[]>([]);
  let searchQuery = $state('');

  let selectedKey = $state<string | null>(null);
  let originalDetail = $state<UserAccountDetail | null>(null);
  let draft = $state<UserAccountDraft | null>(null);
  let passwordInput = $state('');
  let confirmPassword = $state('');
  let activeTab = $state('login');

  // Password expire UI state
  let expireChoice = $state<'unchanged' | 'default' | 'never' | 'now' | 'interval'>('unchanged');
  let expireDays = $state(90);

  // TLS UI state
  let tlsKind = $state<'none' | 'ssl' | 'x509' | 'specified'>('none');
  let tlsCipher = $state('');
  let tlsIssuer = $state('');
  let tlsSubject = $state('');

  // Schema privilege entry selection
  let selectedSchemaIdx = $state<number>(-1);
  let newSchemaMode = $state<'existing' | 'pattern' | 'all'>('existing');
  let newSchemaSelect = $state('');
  let newSchemaPattern = $state('');

  // Table/Column privilege helper state
  let objSchema = $state('');
  let objTables = $state<string[]>([]);
  let objTable = $state('');
  let objColumns = $state<string[]>([]);
  let objPrivs = $state<string[]>([]);
  let objColPriv = $state<'SELECT' | 'INSERT' | 'UPDATE' | 'REFERENCES'>('SELECT');
  let objSelectedCols = $state<string[]>([]);

  // Default roles UI state
  let defaultRoleMode = $state<'none' | 'all' | 'list'>('none');
  let defaultRoleKeys = $state<string[]>([]);

  // Review SQL dialog state
  let reviewOpen = $state(false);
  let reviewPlan = $state<UserSqlPlan | null>(null);
  let pendingQuickAction = $state<UserQuickAction | null>(null);

  const sessionId = $derived(session?.session_id ?? '');
  const canEdit = $derived(capabilities?.can_manage_users ?? false);

  function accountKey(u: string, h: string): string {
    return `${u}\0${h}`;
  }

  function detailToDraft(d: UserAccountDetail): UserAccountDraft {
    return {
      is_new: false,
      is_role: d.is_role,
      original_user: d.user,
      original_host: d.host,
      user: d.user,
      host: d.host,
      plugin: d.plugin,
      password: null,
      account_locked: d.account_locked,
      password_expire: null,
      max_questions: d.max_questions,
      max_updates: d.max_updates,
      max_connections: d.max_connections,
      max_user_connections: d.max_user_connections,
      tls: d.tls,
      global_privileges: [...d.global_privileges],
      global_grant_option: d.global_grant_option,
      schema_grants: d.schema_grants.map((s) => ({
        schema: s.schema,
        privileges: [...s.privileges],
        with_grant_option: s.with_grant_option,
      })),
      object_grants: d.object_grants.map((o) => ({
        ...o,
        privileges: [...o.privileges],
        column_privileges: o.column_privileges.map((c) => ({
          privilege: c.privilege,
          columns: [...c.columns],
        })),
      })),
      assigned_roles: d.assigned_roles.map((r) => ({ ...r })),
      default_roles_spec: null,
    };
  }

  function syncAuxFromDetail(d: UserAccountDetail): void {
    passwordInput = '';
    confirmPassword = '';
    expireChoice = 'unchanged';
    expireDays = 90;
    tlsKind = d.tls.kind;
    if (d.tls.kind === 'specified') {
      tlsCipher = d.tls.cipher;
      tlsIssuer = d.tls.issuer;
      tlsSubject = d.tls.subject;
    } else {
      tlsCipher = '';
      tlsIssuer = '';
      tlsSubject = '';
    }
    selectedSchemaIdx = d.schema_grants.length > 0 ? 0 : -1;
    defaultRoleKeys = d.default_roles.map((r) => accountKey(r.user, r.host));
    defaultRoleMode = d.default_roles.length > 0 ? 'list' : 'none';
  }

  async function loadAll(): Promise<void> {
    if (!sessionId) {
      capabilities = null;
      accounts = [];
      privileges = [];
      draft = null;
      originalDetail = null;
      return;
    }
    loading = true;
    try {
      const [caps, privs, accs, schemas] = await Promise.all([
        usersGetCapabilities(sessionId),
        usersListPrivileges(sessionId),
        usersListAccounts(sessionId),
        metaListSchemas(sessionId, false).catch(() => []),
      ]);
      capabilities = caps;
      privileges = privs;
      accounts = accs;
      availableSchemas = schemas.map((s) => s.name);
      if (availableSchemas.length > 0 && !newSchemaSelect) {
        newSchemaSelect = availableSchemas[0] ?? '';
        objSchema = availableSchemas[0] ?? '';
      }

      if (selectedKey) {
        const match = accs.find((a) => accountKey(a.user, a.host) === selectedKey);
        if (match) {
          await selectAccount(match.user, match.host);
        } else {
          selectedKey = null;
          draft = null;
          originalDetail = null;
        }
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void sessionId;
    selectedKey = null;
    draft = null;
    originalDetail = null;
    void loadAll();
  });

  async function selectAccount(user: string, host: string): Promise<void> {
    if (!sessionId) return;
    selectedKey = accountKey(user, host);
    try {
      const detail = await usersGetDetail(sessionId, user, host);
      originalDetail = detail;
      draft = detailToDraft(detail);
      syncAuxFromDetail(detail);
      if (detail.is_role && activeTab === 'limits') {
        activeTab = 'admin';
      }
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  function startNewAccount(isRole: boolean): void {
    const defPlugin = capabilities?.default_auth_plugin ?? 'caching_sha2_password';
    selectedKey = null;
    originalDetail = null;
    passwordInput = '';
    confirmPassword = '';
    expireChoice = 'unchanged';
    tlsKind = 'none';
    tlsCipher = '';
    tlsIssuer = '';
    tlsSubject = '';
    selectedSchemaIdx = -1;
    defaultRoleMode = 'none';
    defaultRoleKeys = [];
    draft = {
      is_new: true,
      is_role: isRole,
      original_user: null,
      original_host: null,
      user: isRole ? 'new_role' : 'new_user',
      host: '%',
      plugin: defPlugin,
      password: null,
      account_locked: false,
      password_expire: null,
      max_questions: 0,
      max_updates: 0,
      max_connections: 0,
      max_user_connections: 0,
      tls: { kind: 'none' },
      global_privileges: [],
      global_grant_option: false,
      schema_grants: [],
      object_grants: [],
      assigned_roles: [],
      default_roles_spec: null,
    };
    activeTab = isRole ? 'admin' : 'login';
  }

  function revertDraft(): void {
    if (originalDetail) {
      draft = detailToDraft(originalDetail);
      syncAuxFromDetail(originalDetail);
    } else if (draft?.is_new) {
      startNewAccount(draft.is_role);
    }
  }

  function buildFinalDraft(): UserAccountDraft | null {
    if (!draft) return null;
    let password_expire: PasswordExpireMode | null = null;
    if (expireChoice === 'default') password_expire = { kind: 'default' };
    else if (expireChoice === 'never') password_expire = { kind: 'never' };
    else if (expireChoice === 'now') password_expire = { kind: 'now' };
    else if (expireChoice === 'interval')
      password_expire = { kind: 'interval', days: Math.max(1, expireDays) };

    const tls =
      tlsKind === 'ssl'
        ? ({ kind: 'ssl' } as const)
        : tlsKind === 'x509'
          ? ({ kind: 'x509' } as const)
          : tlsKind === 'specified'
            ? ({
                kind: 'specified',
                cipher: tlsCipher,
                issuer: tlsIssuer,
                subject: tlsSubject,
              } as const)
            : ({ kind: 'none' } as const);

    let default_roles_spec = draft.default_roles_spec;
    if (capabilities?.supports_roles && !draft.is_role) {
      const roles: AccountId[] = defaultRoleKeys.map((k) => {
        const [u = '', h = '%'] = k.split('\0');
        return { user: u, host: h };
      });
      if (defaultRoleMode === 'all') {
        default_roles_spec = { kind: 'all' };
      } else if (defaultRoleMode === 'none') {
        default_roles_spec =
          originalDetail && originalDetail.default_roles.length > 0 ? { kind: 'none' } : null;
      } else {
        default_roles_spec = { kind: 'list', roles };
      }
    }

    return {
      ...draft,
      password: passwordInput.length > 0 ? passwordInput : null,
      password_expire,
      tls,
      default_roles_spec,
    };
  }

  async function openReviewForDraft(): Promise<void> {
    if (!sessionId || !draft) return;
    if (!draft.user.trim()) {
      pushToast(t('users.errEmptyUsername'), 'warning');
      return;
    }
    if (passwordInput !== confirmPassword) {
      pushToast(t('users.errPasswordMismatch'), 'warning');
      return;
    }
    if (
      draft.max_questions < 0 ||
      draft.max_updates < 0 ||
      draft.max_connections < 0 ||
      draft.max_user_connections < 0
    ) {
      pushToast(t('users.errInvalidLimits'), 'warning');
      return;
    }
    const finalDraft = buildFinalDraft();
    if (!finalDraft) return;
    try {
      pendingQuickAction = null;
      reviewPlan = await usersPreviewChanges(sessionId, finalDraft);
      reviewOpen = true;
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  async function triggerQuickAction(action: UserQuickAction): Promise<void> {
    try {
      pendingQuickAction = action;
      reviewPlan = await usersPreviewQuickAction(action);
      reviewOpen = true;
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }

  async function executeReviewedSql(): Promise<UserApplyReport> {
    if (pendingQuickAction) {
      return usersQuickAction(sessionId, pendingQuickAction);
    }
    const finalDraft = buildFinalDraft();
    if (!finalDraft) {
      return { success: false, partial_applied: false, results: [] };
    }
    return usersApplyChanges(sessionId, finalDraft);
  }

  async function handleApplied(): Promise<void> {
    if (pendingQuickAction?.kind === 'drop') {
      selectedKey = null;
      draft = null;
      originalDetail = null;
    } else if (draft) {
      selectedKey = accountKey(draft.user, draft.host);
    }
    await loadAll();
  }

  const filteredAccounts = $derived(
    accounts.filter((a) => {
      if (!searchQuery.trim()) return true;
      const q = searchQuery.toLowerCase();
      return (
        a.user.toLowerCase().includes(q) ||
        a.host.toLowerCase().includes(q) ||
        a.plugin.toLowerCase().includes(q)
      );
    }),
  );

  const selectedSummary = $derived(
    selectedKey ? (accounts.find((a) => accountKey(a.user, a.host) === selectedKey) ?? null) : null,
  );

  const availableRoles = $derived(
    accounts.filter(
      (a) =>
        a.is_role && (!draft || accountKey(a.user, a.host) !== accountKey(draft.user, draft.host)),
    ),
  );

  const tabItems = $derived.by((): TabItem[] => {
    const items: TabItem[] = [];
    if (!draft?.is_role) {
      items.push({ id: 'login', label: t('users.tabLogin'), icon: 'user' });
      items.push({ id: 'limits', label: t('users.tabLimits'), icon: 'lock' });
    }
    items.push({ id: 'admin', label: t('users.tabAdmin'), icon: 'role' });
    items.push({ id: 'schema', label: t('users.tabSchema'), icon: 'schema' });
    if (capabilities?.supports_roles) {
      items.push({ id: 'roles', label: t('users.tabRoles'), icon: 'users' });
    }
    return items;
  });

  const availPrivNames = $derived(privileges.map((p) => p.name));
  const roleMatch = $derived(
    draft
      ? matchAdminRoles(draft.global_privileges, availPrivNames)
      : { matched: [], isCustom: false },
  );

  const pwdStrength = $derived(
    evaluatePasswordStrength(passwordInput, capabilities?.password_policy),
  );

  const activeSchemaEntry = $derived(
    draft && selectedSchemaIdx >= 0 ? (draft.schema_grants[selectedSchemaIdx] ?? null) : null,
  );

  const staticPrivs = $derived(privileges.filter((p) => !p.is_dynamic));
  const dynamicPrivs = $derived(privileges.filter((p) => p.is_dynamic));

  function toggleGlobalPriv(priv: string, checked: boolean): void {
    if (!draft) return;
    const set = new SvelteSet(draft.global_privileges);
    if (checked) set.add(priv);
    else set.delete(priv);
    draft.global_privileges = [...set].sort();
  }

  function addSchemaEntry(): void {
    if (!draft) return;
    const schemaName =
      newSchemaMode === 'all'
        ? '*'
        : newSchemaMode === 'existing'
          ? newSchemaSelect.trim()
          : newSchemaPattern.trim();
    if (!schemaName) return;
    const existingIdx = draft.schema_grants.findIndex((s) => s.schema === schemaName);
    if (existingIdx >= 0) {
      selectedSchemaIdx = existingIdx;
      return;
    }
    const next: SchemaGrantEntry = {
      schema: schemaName,
      privileges: ['SELECT'],
      with_grant_option: false,
    };
    draft.schema_grants = [...draft.schema_grants, next];
    selectedSchemaIdx = draft.schema_grants.length - 1;
  }

  function removeSchemaEntry(idx: number): void {
    if (!draft) return;
    draft.schema_grants = draft.schema_grants.filter((_, i) => i !== idx);
    selectedSchemaIdx = draft.schema_grants.length > 0 ? 0 : -1;
  }

  function toggleSchemaPriv(idx: number, priv: string, checked: boolean): void {
    if (!draft) return;
    const entry = draft.schema_grants[idx];
    if (!entry) return;
    const set = new SvelteSet(entry.privileges);
    if (checked) set.add(priv);
    else set.delete(priv);
    entry.privileges = [...set].sort();
  }

  function setAllSchemaPrivs(idx: number, selectAll: boolean): void {
    if (!draft) return;
    const entry = draft.schema_grants[idx];
    if (!entry) return;
    entry.privileges = selectAll ? [...ALL_SCHEMA_PRIVS] : [];
  }

  async function loadTablesForObjSchema(schema: string): Promise<void> {
    objSchema = schema;
    objTable = '';
    objColumns = [];
    objSelectedCols = [];
    if (!sessionId || !schema) {
      objTables = [];
      return;
    }
    try {
      const tbls = await metaListTables(sessionId, schema);
      objTables = tbls.map((t) => t.name);
      if (objTables.length > 0) {
        await loadColsForObjTable(objTables[0] ?? '');
      }
    } catch {
      objTables = [];
    }
  }

  async function loadColsForObjTable(table: string): Promise<void> {
    objTable = table;
    objSelectedCols = [];
    if (!sessionId || !objSchema || !table) {
      objColumns = [];
      return;
    }
    try {
      const cols = await metaListColumns(sessionId, objSchema, table);
      objColumns = cols.map((c) => c.name);
    } catch {
      objColumns = [];
    }
  }

  function addObjectGrant(): void {
    if (!draft || !objSchema || !objTable) return;
    const entry: ObjectGrantEntry = {
      scope_kind: 'table',
      schema: objSchema,
      object_name: objTable,
      privileges: [...objPrivs],
      column_privileges:
        objSelectedCols.length > 0
          ? [{ privilege: objColPriv, columns: [...objSelectedCols] }]
          : [],
      with_grant_option: false,
    };
    const idx = draft.object_grants.findIndex(
      (o) => o.scope_kind === 'table' && o.schema === objSchema && o.object_name === objTable,
    );
    if (idx >= 0) {
      draft.object_grants = draft.object_grants.map((o, i) => (i === idx ? entry : o));
    } else {
      draft.object_grants = [...draft.object_grants, entry];
    }
  }

  function toggleAssignedRole(u: string, h: string, checked: boolean): void {
    if (!draft) return;
    if (checked) {
      if (!draft.assigned_roles.some((r) => r.role_user === u && r.role_host === h)) {
        draft.assigned_roles = [
          ...draft.assigned_roles,
          { role_user: u, role_host: h, with_admin_option: false },
        ];
      }
    } else {
      draft.assigned_roles = draft.assigned_roles.filter(
        (r) => !(r.role_user === u && r.role_host === h),
      );
      defaultRoleKeys = defaultRoleKeys.filter((k) => k !== accountKey(u, h));
    }
  }
</script>

<div class="qf-users-ws">
  {#if !session}
    <EmptyState
      icon="users"
      title={t('users.noSessionTitle')}
      description={t('users.noSessionDesc')}
    />
  {:else}
    <div class="qf-users-split">
      <!-- Left Pane: Account & Role list -->
      <section class="qf-users-list-pane">
        <header class="qf-users-pane-head">
          <div class="qf-users-title">
            <Icon name="users" size={16} />
            <span>{t('users.title')}</span>
          </div>
          <div class="qf-users-head-actions">
            <IconButton
              icon="refresh"
              label={t('common.refresh')}
              size={14}
              onclick={() => void loadAll()}
            />
          </div>
        </header>

        <div class="qf-users-search">
          <Input bind:value={searchQuery} placeholder={t('users.searchPlaceholder')} />
        </div>

        <div class="qf-users-toolbar">
          <Button
            variant="primary"
            size="sm"
            icon="plus"
            disabled={!canEdit}
            onclick={() => startNewAccount(false)}
          >
            {t('users.addAccount')}
          </Button>
          {#if capabilities?.supports_roles}
            <Button
              variant="secondary"
              size="sm"
              icon="role"
              disabled={!canEdit}
              onclick={() => startNewAccount(true)}
            >
              {t('users.addRole')}
            </Button>
          {/if}
        </div>

        {#if capabilities?.missing_privilege_reason}
          <div class="qf-users-readonly-banner">
            <Icon name="warning" size={14} />
            <span>{capabilities.missing_privilege_reason}</span>
          </div>
        {/if}

        <div class="qf-users-table-wrap">
          {#if loading && accounts.length === 0}
            <p class="qf-muted-pad">{t('common.loading')}</p>
          {:else if filteredAccounts.length === 0}
            <p class="qf-muted-pad">{t('users.emptyList')}</p>
          {:else}
            <table class="qf-users-table">
              <thead>
                <tr>
                  <th>{t('users.colUser')}</th>
                  <th>{t('users.colHost')}</th>
                  <th>{t('users.colPlugin')}</th>
                  <th>{t('users.colStatus')}</th>
                </tr>
              </thead>
              <tbody>
                {#each filteredAccounts as acc (accountKey(acc.user, acc.host))}
                  <tr
                    class={selectedKey === accountKey(acc.user, acc.host) ? 'is-selected' : ''}
                    onclick={() => void selectAccount(acc.user, acc.host)}
                  >
                    <td class="qf-acc-name">
                      <Icon name={acc.is_role ? 'role' : 'user'} size={13} />
                      <span>{acc.user || "''"}</span>
                      {#if acc.is_current_user}
                        <span class="qf-badge qf-badge-info">{t('users.badgeCurrent')}</span>
                      {/if}
                    </td>
                    <td class="qf-mono">{acc.host}</td>
                    <td class="qf-mono qf-muted-cell">{acc.plugin}</td>
                    <td>
                      {#if acc.is_role}
                        <span class="qf-badge">{t('users.badgeRole')}</span>
                      {:else if acc.account_locked}
                        <span class="qf-badge qf-badge-err">{t('users.badgeLocked')}</span>
                      {:else if acc.password_expired}
                        <span class="qf-badge qf-badge-warn">{t('users.badgeExpired')}</span>
                      {:else}
                        <span class="qf-badge qf-badge-ok">{t('users.badgeActive')}</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </div>

        {#if selectedSummary && canEdit}
          <footer class="qf-users-list-actions">
            <Button
              variant="ghost"
              size="sm"
              onclick={() =>
                void triggerQuickAction({
                  kind: selectedSummary.account_locked ? 'unlock' : 'lock',
                  user: selectedSummary.user,
                  host: selectedSummary.host,
                })}
            >
              {selectedSummary.account_locked ? t('users.unlock') : t('users.lock')}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onclick={() =>
                void triggerQuickAction({
                  kind: 'expire_password',
                  user: selectedSummary.user,
                  host: selectedSummary.host,
                })}
            >
              {t('users.expirePwd')}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onclick={() =>
                void triggerQuickAction({
                  kind: 'revoke_all',
                  user: selectedSummary.user,
                  host: selectedSummary.host,
                })}
            >
              {t('users.revokeAll')}
            </Button>
            <Button
              variant="danger"
              size="sm"
              icon="trash"
              onclick={() =>
                void triggerQuickAction({
                  kind: 'drop',
                  user: selectedSummary.user,
                  host: selectedSummary.host,
                  is_role: selectedSummary.is_role,
                })}
            >
              {t('common.delete')}
            </Button>
          </footer>
        {/if}
      </section>

      <!-- Right Pane: Detail Tabs -->
      <section class="qf-users-detail-pane">
        {#if !draft}
          <EmptyState
            icon="user"
            title={t('users.selectPromptTitle')}
            description={t('users.selectPromptDesc')}
          />
        {:else}
          {#if selectedSummary?.is_current_user}
            <div class="qf-self-warn">
              <Icon name="warning" size={14} />
              <span>{t('users.selfEditWarning')}</span>
            </div>
          {/if}

          <Tabs items={tabItems} activeId={activeTab} onSelect={(id) => (activeTab = id)} />

          <div class="qf-users-tab-body">
            {#if activeTab === 'login' && !draft.is_role}
              <div class="qf-form-grid">
                <label class="qf-field">
                  <span>{t('users.loginName')}</span>
                  <Input bind:value={draft.user} disabled={!canEdit} />
                </label>

                <div class="qf-field">
                  <span>{t('users.fromHost')}</span>
                  <div class="qf-host-row">
                    <Input bind:value={draft.host} disabled={!canEdit} />
                    <div class="qf-host-presets">
                      {#each ['%', 'localhost', '127.0.0.1', '192.168.1.%'] as preset (preset)}
                        <Button
                          variant="ghost"
                          size="sm"
                          disabled={!canEdit}
                          onclick={() => {
                            if (draft) draft.host = preset;
                          }}
                        >
                          {preset}
                        </Button>
                      {/each}
                    </div>
                  </div>
                </div>

                <label class="qf-field">
                  <span>{t('users.authPlugin')}</span>
                  <Select
                    bind:value={draft.plugin}
                    disabled={!canEdit}
                    options={(capabilities?.auth_plugins ?? ['caching_sha2_password']).map((p) => ({
                      value: p,
                      label: p,
                    }))}
                  />
                  {#if !capabilities?.mysql_native_password_enabled}
                    <small class="qf-hint">{t('users.nativePluginDisabledNote')}</small>
                  {/if}
                </label>

                <div class="qf-field">
                  <span>{t('users.password')}</span>
                  <PasswordInput
                    bind:value={passwordInput}
                    disabled={!canEdit}
                    placeholder={draft.is_new ? '' : t('users.passwordKeepExisting')}
                  />
                  {#if passwordInput}
                    <div class="qf-pwd-meter">
                      <div class="qf-pwd-bar level-{pwdStrength.score}"></div>
                      <span>{t(pwdStrength.labelKey)}</span>
                    </div>
                    {#if pwdStrength.policyViolations.length > 0}
                      <small class="qf-err-hint">
                        {t('users.policyRequired')}: {pwdStrength.policyViolations.join(', ')}
                      </small>
                    {/if}
                  {/if}
                </div>

                <label class="qf-field">
                  <span>{t('users.confirmPassword')}</span>
                  <PasswordInput bind:value={confirmPassword} disabled={!canEdit} />
                </label>

                <div class="qf-field">
                  <span>{t('users.accountStatus')}</span>
                  <Switch
                    bind:checked={draft.account_locked}
                    disabled={!canEdit}
                    label={t('users.accountLocked')}
                  />
                </div>

                <div class="qf-field">
                  <span>{t('users.passwordExpire')}</span>
                  <div class="qf-inline-row">
                    <Select
                      bind:value={expireChoice}
                      disabled={!canEdit}
                      options={[
                        { value: 'unchanged', label: t('users.expireUnchanged') },
                        { value: 'default', label: 'DEFAULT' },
                        { value: 'never', label: 'NEVER' },
                        { value: 'now', label: 'NOW' },
                        { value: 'interval', label: 'INTERVAL N DAY' },
                      ]}
                    />
                    {#if expireChoice === 'interval'}
                      <NumberInput
                        bind:value={expireDays}
                        min={1}
                        max={36500}
                        disabled={!canEdit}
                      />
                    {/if}
                  </div>
                </div>

                <div class="qf-field">
                  <span>{t('users.requireTls')}</span>
                  <Select
                    bind:value={tlsKind}
                    disabled={!canEdit}
                    options={[
                      { value: 'none', label: 'NONE' },
                      { value: 'ssl', label: 'SSL' },
                      { value: 'x509', label: 'X509' },
                      { value: 'specified', label: 'SPECIFIED' },
                    ]}
                  />
                  {#if tlsKind === 'specified'}
                    <div class="qf-tls-spec">
                      <Input bind:value={tlsCipher} placeholder="CIPHER" disabled={!canEdit} />
                      <Input bind:value={tlsIssuer} placeholder="ISSUER" disabled={!canEdit} />
                      <Input bind:value={tlsSubject} placeholder="SUBJECT" disabled={!canEdit} />
                    </div>
                  {/if}
                </div>
              </div>
            {:else if activeTab === 'limits' && !draft.is_role}
              <div class="qf-form-grid">
                <p class="qf-hint">{t('users.limitsHint')}</p>
                <label class="qf-field">
                  <span>{t('users.maxQueries')}</span>
                  <NumberInput bind:value={draft.max_questions} min={0} disabled={!canEdit} />
                </label>
                <label class="qf-field">
                  <span>{t('users.maxUpdates')}</span>
                  <NumberInput bind:value={draft.max_updates} min={0} disabled={!canEdit} />
                </label>
                <label class="qf-field">
                  <span>{t('users.maxConnections')}</span>
                  <NumberInput bind:value={draft.max_connections} min={0} disabled={!canEdit} />
                </label>
                <label class="qf-field">
                  <span>{t('users.maxUserConnections')}</span>
                  <NumberInput
                    bind:value={draft.max_user_connections}
                    min={0}
                    disabled={!canEdit}
                  />
                </label>
              </div>
            {:else if activeTab === 'admin'}
              <div class="qf-admin-tab">
                <div class="qf-admin-roles-col">
                  <div class="qf-sec-head">
                    <h4>{t('users.adminRoles')}</h4>
                    {#if roleMatch.isCustom}
                      <span class="qf-badge qf-badge-warn">Custom</span>
                    {/if}
                  </div>
                  <div class="qf-check-list">
                    {#each ADMIN_ROLES as role (role.id)}
                      <Checkbox
                        checked={roleMatch.matched.includes(role.id)}
                        disabled={!canEdit}
                        label={role.label}
                        onchange={(checked) => {
                          if (!draft) return;
                          draft.global_privileges = toggleAdminRole(
                            draft.global_privileges,
                            role.id,
                            checked,
                            availPrivNames,
                          );
                        }}
                      />
                    {/each}
                  </div>
                </div>

                <div class="qf-admin-privs-col">
                  <div class="qf-sec-head">
                    <h4>{t('users.globalPrivileges')}</h4>
                    <Checkbox
                      bind:checked={draft.global_grant_option}
                      disabled={!canEdit}
                      label="GRANT OPTION"
                    />
                  </div>
                  <div class="qf-priv-grid">
                    {#each staticPrivs as p (p.name)}
                      <label class="qf-priv-item" title={p.comment}>
                        <Checkbox
                          checked={draft.global_privileges.includes(p.name)}
                          disabled={!canEdit}
                          label={p.name}
                          onchange={(c) => toggleGlobalPriv(p.name, c)}
                        />
                        {#if p.is_deprecated}
                          <span class="qf-badge qf-badge-warn">deprecated</span>
                        {/if}
                      </label>
                    {/each}
                  </div>

                  {#if dynamicPrivs.length > 0}
                    <h4 class="qf-subhead">{t('users.dynamicPrivileges')}</h4>
                    <div class="qf-priv-grid">
                      {#each dynamicPrivs as p (p.name)}
                        <Checkbox
                          checked={draft.global_privileges.includes(p.name)}
                          disabled={!canEdit}
                          label={p.name}
                          onchange={(c) => toggleGlobalPriv(p.name, c)}
                        />
                      {/each}
                    </div>
                  {/if}
                </div>
              </div>
            {:else if activeTab === 'schema'}
              <div class="qf-schema-tab">
                <div class="qf-schema-add-bar">
                  <Select
                    bind:value={newSchemaMode}
                    disabled={!canEdit}
                    options={[
                      { value: 'existing', label: t('users.schemaExisting') },
                      { value: 'pattern', label: t('users.schemaPattern') },
                      { value: 'all', label: t('users.schemaAll') },
                    ]}
                  />
                  {#if newSchemaMode === 'existing'}
                    <Select
                      bind:value={newSchemaSelect}
                      disabled={!canEdit}
                      options={availableSchemas.map((s) => ({ value: s, label: s }))}
                    />
                  {:else if newSchemaMode === 'pattern'}
                    <Input bind:value={newSchemaPattern} placeholder="app\_%" disabled={!canEdit} />
                  {/if}
                  <Button
                    variant="secondary"
                    size="sm"
                    icon="plus"
                    disabled={!canEdit}
                    onclick={addSchemaEntry}
                  >
                    {t('users.addEntry')}
                  </Button>
                </div>

                {#if draft.schema_grants.length > 0}
                  <div class="qf-schema-entries">
                    {#each draft.schema_grants as entry, idx (entry.schema)}
                      <div
                        class={`qf-schema-chip ${selectedSchemaIdx === idx ? 'is-active' : ''}`}
                        role="button"
                        tabindex="0"
                        onclick={() => (selectedSchemaIdx = idx)}
                        onkeydown={(e) => {
                          if (e.key === 'Enter') selectedSchemaIdx = idx;
                        }}
                      >
                        <span>{entry.schema === '*' ? '* (All)' : entry.schema}</span>
                        {#if canEdit}
                          <button
                            type="button"
                            class="qf-chip-del"
                            aria-label="Remove"
                            onclick={(e) => {
                              e.stopPropagation();
                              removeSchemaEntry(idx);
                            }}
                          >
                            ×
                          </button>
                        {/if}
                      </div>
                    {/each}
                  </div>
                {/if}

                {#if activeSchemaEntry}
                  <div class="qf-schema-privs-panel">
                    <div class="qf-sec-head">
                      <span>{activeSchemaEntry.schema}</span>
                      <div class="qf-inline-row">
                        <Button
                          variant="ghost"
                          size="sm"
                          disabled={!canEdit}
                          onclick={() => setAllSchemaPrivs(selectedSchemaIdx, true)}
                        >
                          {t('users.selectAll')}
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          disabled={!canEdit}
                          onclick={() => setAllSchemaPrivs(selectedSchemaIdx, false)}
                        >
                          {t('users.unselectAll')}
                        </Button>
                      </div>
                    </div>

                    <div class="qf-schema-groups">
                      <div>
                        <h5>{t('users.groupObjectRights')}</h5>
                        {#each SCHEMA_OBJECT_PRIVS as p (p)}
                          <Checkbox
                            checked={activeSchemaEntry.privileges.includes(p)}
                            disabled={!canEdit}
                            label={p}
                            onchange={(c) => toggleSchemaPriv(selectedSchemaIdx, p, c)}
                          />
                        {/each}
                      </div>
                      <div>
                        <h5>{t('users.groupDdlRights')}</h5>
                        {#each SCHEMA_DDL_PRIVS as p (p)}
                          <Checkbox
                            checked={activeSchemaEntry.privileges.includes(p)}
                            disabled={!canEdit}
                            label={p}
                            onchange={(c) => toggleSchemaPriv(selectedSchemaIdx, p, c)}
                          />
                        {/each}
                      </div>
                      <div>
                        <h5>{t('users.groupOtherRights')}</h5>
                        {#each SCHEMA_OTHER_PRIVS as p (p)}
                          <Checkbox
                            checked={activeSchemaEntry.privileges.includes(p)}
                            disabled={!canEdit}
                            label={p}
                            onchange={(c) => toggleSchemaPriv(selectedSchemaIdx, p, c)}
                          />
                        {/each}
                        <Checkbox
                          bind:checked={activeSchemaEntry.with_grant_option}
                          disabled={!canEdit}
                          label="GRANT OPTION"
                        />
                      </div>
                    </div>
                  </div>
                {/if}

                <!-- Table & Column Privileges -->
                <div class="qf-obj-privs">
                  <h4>{t('users.tableColumnGrants')}</h4>
                  <div class="qf-inline-row">
                    <Select
                      value={objSchema}
                      disabled={!canEdit}
                      options={availableSchemas.map((s) => ({ value: s, label: s }))}
                      onchange={(v) => void loadTablesForObjSchema(v)}
                    />
                    <Select
                      value={objTable}
                      disabled={!canEdit}
                      options={objTables.map((tb) => ({ value: tb, label: tb }))}
                      onchange={(v) => void loadColsForObjTable(v)}
                    />
                    <Select
                      bind:value={objColPriv}
                      disabled={!canEdit}
                      options={[
                        { value: 'SELECT', label: 'SELECT (cols)' },
                        { value: 'INSERT', label: 'INSERT (cols)' },
                        { value: 'UPDATE', label: 'UPDATE (cols)' },
                        { value: 'REFERENCES', label: 'REFERENCES (cols)' },
                      ]}
                    />
                    <Button
                      variant="secondary"
                      size="sm"
                      disabled={!canEdit || !objTable}
                      onclick={addObjectGrant}
                    >
                      {t('users.applyTableGrant')}
                    </Button>
                  </div>
                  {#if objColumns.length > 0}
                    <div class="qf-col-checks">
                      {#each objColumns as col (col)}
                        <Checkbox
                          checked={objSelectedCols.includes(col)}
                          disabled={!canEdit}
                          label={col}
                          onchange={(c) => {
                            if (c) objSelectedCols = [...objSelectedCols, col];
                            else objSelectedCols = objSelectedCols.filter((x) => x !== col);
                          }}
                        />
                      {/each}
                    </div>
                  {/if}
                  {#if draft.object_grants.length > 0}
                    <ul class="qf-obj-list">
                      {#each draft.object_grants as og, oi (`${og.scope_kind}.${og.schema}.${og.object_name}`)}
                        <li>
                          <span class="qf-mono">
                            {og.scope_kind.toUpperCase()} `{og.schema}`.`{og.object_name}`:
                            {og.privileges.join(', ')}
                            {og.column_privileges
                              .map((cp) => `${cp.privilege}(${cp.columns.join(', ')})`)
                              .join('; ')}
                          </span>
                          {#if canEdit}
                            <Button
                              variant="ghost"
                              size="sm"
                              onclick={() => {
                                if (draft) {
                                  draft.object_grants = draft.object_grants.filter(
                                    (_, i) => i !== oi,
                                  );
                                }
                              }}
                            >
                              {t('common.delete')}
                            </Button>
                          {/if}
                        </li>
                      {/each}
                    </ul>
                  {/if}
                </div>
              </div>
            {:else if activeTab === 'roles' && capabilities?.supports_roles}
              <div class="qf-roles-tab">
                <h4>{t('users.assignedRoles')}</h4>
                {#if availableRoles.length === 0}
                  <p class="qf-hint">{t('users.noRolesAvailable')}</p>
                {:else}
                  <div class="qf-roles-list">
                    {#each availableRoles as r (accountKey(r.user, r.host))}
                      <div class="qf-role-row">
                        <Checkbox
                          checked={draft.assigned_roles.some(
                            (ar) => ar.role_user === r.user && ar.role_host === r.host,
                          )}
                          disabled={!canEdit}
                          label={`'${r.user}'@'${r.host}'`}
                          onchange={(c) => toggleAssignedRole(r.user, r.host, c)}
                        />
                      </div>
                    {/each}
                  </div>
                {/if}

                {#if !draft.is_role}
                  <h4 class="qf-subhead">{t('users.defaultRoles')}</h4>
                  <Select
                    bind:value={defaultRoleMode}
                    disabled={!canEdit}
                    options={[
                      { value: 'none', label: 'NONE' },
                      { value: 'all', label: 'ALL' },
                      { value: 'list', label: t('users.defaultRolesSelected') },
                    ]}
                  />
                  {#if defaultRoleMode === 'list'}
                    <div class="qf-roles-list">
                      {#each draft.assigned_roles as ar (accountKey(ar.role_user, ar.role_host))}
                        <Checkbox
                          checked={defaultRoleKeys.includes(accountKey(ar.role_user, ar.role_host))}
                          disabled={!canEdit}
                          label={`'${ar.role_user}'@'${ar.role_host}'`}
                          onchange={(c) => {
                            const k = accountKey(ar.role_user, ar.role_host);
                            if (c) defaultRoleKeys = [...defaultRoleKeys, k];
                            else defaultRoleKeys = defaultRoleKeys.filter((x) => x !== k);
                          }}
                        />
                      {/each}
                    </div>
                  {/if}
                {/if}
              </div>
            {/if}
          </div>

          <footer class="qf-users-detail-footer">
            <Button variant="ghost" disabled={!canEdit} onclick={revertDraft}>
              {t('users.revert')}
            </Button>
            <Button variant="primary" disabled={!canEdit} onclick={() => void openReviewForDraft()}>
              {t('users.reviewApply')}
            </Button>
          </footer>
        {/if}
      </section>
    </div>
  {/if}
</div>

<UserReviewSqlDialog
  bind:open={reviewOpen}
  plan={reviewPlan}
  onClose={() => (reviewOpen = false)}
  onExecute={executeReviewedSql}
  onApplied={handleApplied}
/>

<style>
  .qf-users-ws {
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-base);
  }
  .qf-users-split {
    display: grid;
    grid-template-columns: 360px 1fr;
    height: 100%;
    overflow: hidden;
  }
  .qf-users-list-pane {
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    overflow: hidden;
  }
  .qf-users-pane-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .qf-users-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    font-size: var(--text-sm);
  }
  .qf-users-search,
  .qf-users-toolbar {
    padding: 8px 10px 0;
    display: flex;
    gap: 6px;
  }
  .qf-users-readonly-banner,
  .qf-self-warn {
    margin: 8px 10px 0;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--status-warn-bg);
    border: 1px solid var(--status-warn);
    color: var(--status-warn);
    font-size: var(--text-xs);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .qf-users-table-wrap {
    flex: 1;
    overflow: auto;
    margin-top: 8px;
  }
  .qf-users-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-xs);
  }
  .qf-users-table th {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-muted);
    position: sticky;
    top: 0;
    background: var(--bg-surface);
  }
  .qf-users-table td {
    padding: 6px 8px;
    border-bottom: 1px solid var(--border-subtle);
    cursor: pointer;
  }
  .qf-users-table tr:hover td {
    background: var(--bg-hover);
  }
  .qf-users-table tr.is-selected td {
    background: var(--bg-selected);
  }
  .qf-acc-name {
    display: flex;
    align-items: center;
    gap: 5px;
    font-weight: 500;
  }
  .qf-mono {
    font-family: var(--font-mono);
  }
  .qf-muted-cell,
  .qf-muted-pad {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .qf-muted-pad {
    padding: 16px;
  }
  .qf-badge {
    display: inline-block;
    padding: 1px 5px;
    border-radius: var(--radius-xs);
    font-size: 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }
  .qf-badge-ok {
    color: var(--status-ok);
  }
  .qf-badge-warn {
    color: var(--status-warn);
  }
  .qf-badge-err {
    color: var(--status-error);
  }
  .qf-badge-info {
    color: var(--accent);
  }
  .qf-users-list-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 8px;
    border-top: 1px solid var(--border-subtle);
  }
  .qf-users-detail-pane {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .qf-users-tab-body {
    flex: 1;
    overflow: auto;
    padding: 14px 16px;
  }
  .qf-users-detail-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-surface);
  }
  .qf-form-grid {
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-width: 560px;
  }
  .qf-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }
  .qf-host-row,
  .qf-inline-row {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .qf-host-presets {
    display: flex;
    gap: 2px;
  }
  .qf-tls-spec {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-top: 4px;
  }
  .qf-pwd-meter {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: var(--text-xs);
  }
  .qf-pwd-bar {
    height: 4px;
    width: 120px;
    border-radius: 2px;
    background: var(--border-subtle);
  }
  .qf-pwd-bar.level-1 {
    background: var(--status-error);
  }
  .qf-pwd-bar.level-2 {
    background: var(--status-warn);
  }
  .qf-pwd-bar.level-3,
  .qf-pwd-bar.level-4 {
    background: var(--status-ok);
  }
  .qf-hint {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin: 0;
  }
  .qf-err-hint {
    font-size: var(--text-xs);
    color: var(--status-error);
  }
  .qf-admin-tab {
    display: grid;
    grid-template-columns: 220px 1fr;
    gap: 16px;
  }
  .qf-sec-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }
  .qf-sec-head h4,
  .qf-subhead {
    margin: 0;
    font-size: var(--text-sm);
  }
  .qf-subhead {
    margin-top: 14px;
    margin-bottom: 8px;
  }
  .qf-check-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .qf-priv-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 6px;
  }
  .qf-priv-item {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .qf-schema-add-bar {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-bottom: 10px;
  }
  .qf-schema-entries {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 12px;
  }
  .qf-schema-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-surface);
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .qf-schema-chip.is-active {
    border-color: var(--accent);
    background: var(--bg-selected);
  }
  .qf-chip-del {
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    padding: 0 2px;
  }
  .qf-schema-privs-panel {
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    padding: 12px;
    margin-bottom: 14px;
  }
  .qf-schema-groups {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
  }
  .qf-schema-groups h5 {
    margin: 0 0 6px;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .qf-obj-privs {
    border-top: 1px solid var(--border-subtle);
    padding-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .qf-obj-privs h4 {
    margin: 0;
    font-size: var(--text-sm);
  }
  .qf-col-checks {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .qf-obj-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .qf-obj-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: var(--text-xs);
    padding: 4px 8px;
    background: var(--bg-surface);
    border-radius: var(--radius-xs);
  }
  .qf-roles-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 6px;
  }
</style>
