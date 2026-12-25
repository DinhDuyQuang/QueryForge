<script lang="ts">
  import {
    Button,
    Combobox,
    Dialog,
    IconButton,
    Input,
    Select,
    Tabs,
    pushToast,
    type TabItem,
  } from '../components';
  import { t, translateError } from '../i18n/index.svelte';
  import type { ColumnSpec } from '../ipc/bindings/ColumnSpec';
  import type { ForeignKeySpec } from '../ipc/bindings/ForeignKeySpec';
  import type { IndexKind } from '../ipc/bindings/IndexKind';
  import type { IndexSpec } from '../ipc/bindings/IndexSpec';
  import type { TableModel } from '../ipc/bindings/TableModel';
  import type { TriggerSpec } from '../ipc/bindings/TriggerSpec';
  import { normalizeAppError } from '../ipc/client';
  import { ddlGenerateAlterTable, ddlGenerateCreateTable } from '../ipc/meta';
  import {
    getCachedColumns,
    getCachedForeignKeys,
    getCachedIndexes,
    getCachedTables,
    getCachedTriggers,
    loadTableDetails,
  } from './store.svelte';

  interface Props {
    open: boolean;
    sessionId: string;
    schemaName: string;
    tableName: string | null;
    onClose: () => void;
    onReviewSql: (statements: string[]) => void;
  }

  let {
    open = $bindable(),
    sessionId,
    schemaName,
    tableName,
    onClose,
    onReviewSql,
  }: Props = $props();

  const DATATYPE_SUGGESTIONS = [
    'BIGINT',
    'INT',
    'TINYINT(1)',
    'VARCHAR(255)',
    'VARCHAR(120)',
    'TEXT',
    'DATETIME',
    'TIMESTAMP',
    'DECIMAL(12,2)',
    'BOOLEAN',
    'JSON',
  ].map((d) => ({ value: d, label: d }));

  let activeTab = $state('columns');
  let name = $state('');
  let engine = $state('InnoDB');
  let charset = $state('utf8mb4');
  let comment = $state('');
  let columns = $state<ColumnSpec[]>([]);
  let indexes = $state<IndexSpec[]>([]);
  let foreignKeys = $state<ForeignKeySpec[]>([]);
  let triggers = $state<TriggerSpec[]>([]);
  let baselineModel = $state<TableModel | null>(null);

  const isEditing = $derived(Boolean(tableName));

  const tabItems: TabItem[] = [
    { id: 'columns', label: t('schema.tabColumns') },
    { id: 'indexes', label: t('schema.tabIndexes') },
    { id: 'fks', label: t('schema.tabForeignKeys') },
    { id: 'triggers', label: t('schema.tabTriggers') },
    { id: 'options', label: t('schema.tabOptions') },
  ];

  function newColumn(idx: number): ColumnSpec {
    return {
      name: idx === 0 ? 'id' : `col_${idx + 1}`,
      original_name: null,
      datatype: idx === 0 ? 'BIGINT' : 'VARCHAR(255)',
      primary_key: idx === 0,
      not_null: idx === 0,
      unique: false,
      binary: false,
      unsigned: idx === 0,
      zerofill: false,
      auto_increment: idx === 0,
      generated: false,
      generated_expr: null,
      generated_stored: false,
      default_expr: null,
      comment: null,
      charset: null,
      collation: null,
    };
  }

  function snapshotModel(): TableModel {
    return {
      schema: schemaName,
      name: name.trim(),
      columns: structuredClone($state.snapshot(columns)),
      indexes: structuredClone($state.snapshot(indexes)),
      foreign_keys: structuredClone($state.snapshot(foreignKeys)),
      triggers: structuredClone($state.snapshot(triggers)),
      options: {
        engine: engine || null,
        charset: charset || null,
        collation: null,
        comment: comment || null,
        row_format: null,
        auto_increment: null,
      },
    };
  }

  async function initEditor(): Promise<void> {
    activeTab = 'columns';
    if (!tableName) {
      name = '';
      engine = 'InnoDB';
      charset = 'utf8mb4';
      comment = '';
      columns = [newColumn(0)];
      indexes = [];
      foreignKeys = [];
      triggers = [];
      baselineModel = null;
      return;
    }

    await loadTableDetails(sessionId, schemaName, tableName);
    const tbl = getCachedTables(sessionId, schemaName).find((x) => x.name === tableName);
    const cols = getCachedColumns(sessionId, schemaName, tableName);
    const idxs = getCachedIndexes(sessionId, schemaName, tableName);
    const fks = getCachedForeignKeys(sessionId, schemaName, tableName);
    const trigs = getCachedTriggers(sessionId, schemaName).filter(
      (x) => x.table_name === tableName,
    );

    name = tableName;
    engine = tbl?.engine ?? 'InnoDB';
    charset = 'utf8mb4';
    comment = tbl?.comment ?? '';

    columns = cols.map((c) => ({
      name: c.name,
      original_name: c.name,
      datatype: c.column_type.toUpperCase(),
      primary_key: c.column_key === 'PRI',
      not_null: !c.nullable,
      unique: c.column_key === 'UNI',
      binary: false,
      unsigned: c.column_type.toUpperCase().includes('UNSIGNED'),
      zerofill: c.column_type.toUpperCase().includes('ZEROFILL'),
      auto_increment: c.extra.toLowerCase().includes('auto_increment'),
      generated: Boolean(c.generation_expression),
      generated_expr: c.generation_expression,
      generated_stored: c.extra.toUpperCase().includes('STORED'),
      default_expr: c.default_expr,
      comment: c.comment || null,
      charset: c.charset,
      collation: c.collation,
    }));

    indexes = idxs.map((i) => ({
      name: i.name,
      kind: (i.name === 'PRIMARY'
        ? 'primary'
        : !i.non_unique
          ? 'unique'
          : i.index_type === 'FULLTEXT'
            ? 'fulltext'
            : i.index_type === 'SPATIAL'
              ? 'spatial'
              : 'index') as IndexKind,
      columns: i.columns.map((ic) => ({
        column: ic.column,
        length: ic.sub_part,
        descending: ic.collation === 'D',
      })),
      visible: i.visible,
      comment: i.comment || null,
    }));

    foreignKeys = fks.map((f) => ({
      name: f.name,
      columns: [...f.columns],
      ref_schema: f.ref_schema || null,
      ref_table: f.ref_table,
      ref_columns: [...f.ref_columns],
      on_update: f.update_rule || null,
      on_delete: f.delete_rule || null,
    }));

    triggers = trigs.map((tr) => ({
      name: tr.name,
      timing: tr.timing,
      event: tr.event,
      body: tr.statement,
    }));

    baselineModel = snapshotModel();
  }

  $effect(() => {
    if (open) {
      void initEditor();
    }
  });

  async function handleApply(): Promise<void> {
    if (!name.trim()) {
      pushToast(t('errors.Validation.Required'), 'warning');
      return;
    }
    const model = snapshotModel();
    try {
      const stmts = baselineModel
        ? await ddlGenerateAlterTable(baselineModel, model)
        : await ddlGenerateCreateTable(model);
      if (stmts.length === 0) {
        pushToast(t('schema.noChanges'), 'info');
        return;
      }
      open = false;
      onReviewSql(stmts);
    } catch (err) {
      pushToast(translateError(normalizeAppError(err)), 'error');
    }
  }
</script>

<Dialog
  bind:open
  title={isEditing ? `${t('schema.alterTableTitle')}: ${tableName}` : t('schema.createTableTitle')}
  width="900px"
  {onClose}
>
  <div class="qf-te">
    <div class="qf-te-header">
      <Input label={t('schema.tableName')} bind:value={name} />
      <Select
        label="Engine"
        bind:value={engine}
        options={[
          { value: 'InnoDB', label: 'InnoDB' },
          { value: 'MyISAM', label: 'MyISAM' },
          { value: 'MEMORY', label: 'MEMORY' },
        ]}
      />
      <Select
        label={t('schema.charset')}
        bind:value={charset}
        options={[
          { value: 'utf8mb4', label: 'utf8mb4' },
          { value: 'utf8mb3', label: 'utf8mb3' },
          { value: 'latin1', label: 'latin1' },
        ]}
      />
    </div>

    <Tabs items={tabItems} activeId={activeTab} onSelect={(id) => (activeTab = id)} />

    <div class="qf-te-body">
      {#if activeTab === 'columns'}
        <div class="qf-te-actions">
          <Button
            variant="secondary"
            size="sm"
            icon="plus"
            onclick={() => (columns = [...columns, newColumn(columns.length)])}
          >
            {t('schema.addColumn')}
          </Button>
        </div>
        <table class="qf-te-grid">
          <thead>
            <tr>
              <th>Name</th>
              <th>Datatype</th>
              <th>PK</th>
              <th>NN</th>
              <th>UQ</th>
              <th>UN</th>
              <th>AI</th>
              <th>Default</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each columns as col, idx (idx)}
              <tr>
                <td><Input bind:value={col.name} /></td>
                <td><Combobox bind:value={col.datatype} options={DATATYPE_SUGGESTIONS} /></td>
                <td><input type="checkbox" bind:checked={col.primary_key} /></td>
                <td><input type="checkbox" bind:checked={col.not_null} /></td>
                <td><input type="checkbox" bind:checked={col.unique} /></td>
                <td><input type="checkbox" bind:checked={col.unsigned} /></td>
                <td><input type="checkbox" bind:checked={col.auto_increment} /></td>
                <td>
                  <input
                    class="qf-cell-input"
                    value={col.default_expr ?? ''}
                    oninput={(e) => {
                      const v = (e.currentTarget as HTMLInputElement).value;
                      col.default_expr = v || null;
                    }}
                  />
                </td>
                <td>
                  <IconButton
                    icon="trash"
                    label="Remove"
                    size={12}
                    onclick={() => (columns = columns.filter((_, i) => i !== idx))}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'indexes'}
        <div class="qf-te-actions">
          <Button
            variant="secondary"
            size="sm"
            icon="plus"
            onclick={() =>
              (indexes = [
                ...indexes,
                {
                  name: `idx_${indexes.length + 1}`,
                  kind: 'index',
                  columns: columns[0]
                    ? [{ column: columns[0].name, length: null, descending: false }]
                    : [],
                  visible: true,
                  comment: null,
                },
              ])}
          >
            {t('schema.addIndex')}
          </Button>
        </div>
        <table class="qf-te-grid">
          <thead
            ><tr><th>Name</th><th>Kind</th><th>Columns (comma)</th><th>Visible</th><th></th></tr
            ></thead
          >
          <tbody>
            {#each indexes as idxItem, i (i)}
              <tr>
                <td><Input bind:value={idxItem.name} /></td>
                <td>
                  <Select
                    bind:value={idxItem.kind}
                    options={[
                      { value: 'index', label: 'INDEX' },
                      { value: 'unique', label: 'UNIQUE' },
                      { value: 'primary', label: 'PRIMARY' },
                      { value: 'fulltext', label: 'FULLTEXT' },
                      { value: 'spatial', label: 'SPATIAL' },
                    ]}
                  />
                </td>
                <td>
                  <input
                    class="qf-cell-input"
                    value={idxItem.columns.map((c) => c.column).join(', ')}
                    onchange={(e) => {
                      const cols = (e.currentTarget as HTMLInputElement).value
                        .split(',')
                        .map((s) => s.trim())
                        .filter(Boolean)
                        .map((column) => ({ column, length: null, descending: false }));
                      idxItem.columns = cols;
                    }}
                  />
                </td>
                <td><input type="checkbox" bind:checked={idxItem.visible} /></td>
                <td>
                  <IconButton
                    icon="trash"
                    label="Remove"
                    size={12}
                    onclick={() => (indexes = indexes.filter((_, k) => k !== i))}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'fks'}
        <div class="qf-te-actions">
          <Button
            variant="secondary"
            size="sm"
            icon="plus"
            onclick={() =>
              (foreignKeys = [
                ...foreignKeys,
                {
                  name: `fk_${foreignKeys.length + 1}`,
                  columns: columns[0] ? [columns[0].name] : [],
                  ref_schema: schemaName,
                  ref_table: '',
                  ref_columns: ['id'],
                  on_update: 'NO ACTION',
                  on_delete: 'RESTRICT',
                },
              ])}
          >
            {t('schema.addForeignKey')}
          </Button>
        </div>
        <table class="qf-te-grid">
          <thead
            ><tr
              ><th>Name</th><th>Column</th><th>Ref Table</th><th>Ref Column</th><th>ON DELETE</th
              ><th></th></tr
            ></thead
          >
          <tbody>
            {#each foreignKeys as fk, i (i)}
              <tr>
                <td><Input bind:value={fk.name} /></td>
                <td>
                  <input
                    class="qf-cell-input"
                    value={fk.columns.join(', ')}
                    onchange={(e) =>
                      (fk.columns = (e.currentTarget as HTMLInputElement).value
                        .split(',')
                        .map((s) => s.trim())
                        .filter(Boolean))}
                  />
                </td>
                <td><Input bind:value={fk.ref_table} /></td>
                <td>
                  <input
                    class="qf-cell-input"
                    value={fk.ref_columns.join(', ')}
                    onchange={(e) =>
                      (fk.ref_columns = (e.currentTarget as HTMLInputElement).value
                        .split(',')
                        .map((s) => s.trim())
                        .filter(Boolean))}
                  />
                </td>
                <td>
                  <Select
                    value={fk.on_delete ?? 'RESTRICT'}
                    options={[
                      { value: 'RESTRICT', label: 'RESTRICT' },
                      { value: 'CASCADE', label: 'CASCADE' },
                      { value: 'SET NULL', label: 'SET NULL' },
                      { value: 'NO ACTION', label: 'NO ACTION' },
                    ]}
                    onchange={(v) => (fk.on_delete = v)}
                  />
                </td>
                <td>
                  <IconButton
                    icon="trash"
                    label="Remove"
                    size={12}
                    onclick={() => (foreignKeys = foreignKeys.filter((_, k) => k !== i))}
                  />
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if activeTab === 'triggers'}
        <div class="qf-te-actions">
          <Button
            variant="secondary"
            size="sm"
            icon="plus"
            onclick={() =>
              (triggers = [
                ...triggers,
                {
                  name: `tr_${name || 'table'}_${triggers.length + 1}`,
                  timing: 'BEFORE',
                  event: 'INSERT',
                  body: 'BEGIN\n  -- trigger body\nEND',
                },
              ])}
          >
            {t('schema.addTrigger')}
          </Button>
        </div>
        {#each triggers as tr, i (i)}
          <div class="qf-trig-card">
            <div class="qf-te-header">
              <Input label="Trigger" bind:value={tr.name} />
              <Select
                label="Timing"
                bind:value={tr.timing}
                options={[
                  { value: 'BEFORE', label: 'BEFORE' },
                  { value: 'AFTER', label: 'AFTER' },
                ]}
              />
              <Select
                label="Event"
                bind:value={tr.event}
                options={[
                  { value: 'INSERT', label: 'INSERT' },
                  { value: 'UPDATE', label: 'UPDATE' },
                  { value: 'DELETE', label: 'DELETE' },
                ]}
              />
            </div>
            <textarea class="qf-trig-body" bind:value={tr.body} rows={3}></textarea>
          </div>
        {/each}
      {:else}
        <Input label="Table Comment" bind:value={comment} />
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.cancel')}</Button>
    <Button variant="primary" onclick={() => void handleApply()}>{t('schema.reviewApply')}</Button>
  {/snippet}
</Dialog>

<style>
  .qf-te {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-te-header {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr;
    gap: var(--qf-space-3);
  }

  .qf-te-body {
    max-height: 380px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-te-actions {
    display: flex;
    justify-content: flex-end;
  }

  .qf-te-grid {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  .qf-te-grid th,
  .qf-te-grid td {
    padding: 4px;
    border-bottom: var(--qf-border-width) solid var(--border);
    text-align: left;
  }

  .qf-cell-input {
    width: 100%;
    height: var(--input-h);
    padding: 0 var(--qf-space-2);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg-app);
    color: var(--fg-default);
  }

  .qf-trig-card {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
    padding: var(--qf-space-3);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
  }

  .qf-trig-body {
    width: 100%;
    padding: var(--qf-space-2);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg-app);
    color: var(--fg-default);
    font-family: var(--editor-font-family);
    font-size: 12px;
  }
</style>
