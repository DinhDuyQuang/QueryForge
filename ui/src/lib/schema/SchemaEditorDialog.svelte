<script lang="ts">
  import { Button, Dialog, Input, Select } from '../components';
  import { t } from '../i18n/index.svelte';

  interface Props {
    open: boolean;
    mode: 'create' | 'alter';
    initialName?: string;
    initialCharset?: string;
    initialCollation?: string;
    onClose: () => void;
    onReviewSql: (statements: string[]) => void;
  }

  let {
    open = $bindable(),
    mode,
    initialName = '',
    initialCharset = 'utf8mb4',
    initialCollation = 'utf8mb4_unicode_ci',
    onClose,
    onReviewSql,
  }: Props = $props();

  let name = $state('');
  let charset = $state('utf8mb4');
  let collation = $state('utf8mb4_unicode_ci');

  $effect(() => {
    if (open) {
      name = initialName;
      charset = initialCharset || 'utf8mb4';
      collation = initialCollation || 'utf8mb4_unicode_ci';
    }
  });

  function buildSql(): string {
    const qName = `\`${name.trim().replaceAll('`', '``')}\``;
    const kw = mode === 'create' ? 'CREATE DATABASE' : 'ALTER DATABASE';
    return `${kw} ${qName} CHARACTER SET ${charset} COLLATE ${collation}`;
  }

  function submit(): void {
    if (!name.trim()) return;
    open = false;
    onReviewSql([buildSql()]);
  }
</script>

<Dialog
  bind:open
  title={mode === 'create' ? t('schema.createSchemaTitle') : t('schema.alterSchemaTitle')}
  width="440px"
  {onClose}
>
  <div class="qf-schema-form">
    <Input label={t('schema.schemaName')} bind:value={name} disabled={mode === 'alter'} />
    <Select
      label={t('schema.charset')}
      bind:value={charset}
      options={[
        { value: 'utf8mb4', label: 'utf8mb4' },
        { value: 'utf8mb3', label: 'utf8mb3' },
        { value: 'latin1', label: 'latin1' },
      ]}
    />
    <Select
      label={t('schema.collation')}
      bind:value={collation}
      options={[
        { value: 'utf8mb4_unicode_ci', label: 'utf8mb4_unicode_ci' },
        { value: 'utf8mb4_0900_ai_ci', label: 'utf8mb4_0900_ai_ci' },
        { value: 'utf8mb4_bin', label: 'utf8mb4_bin' },
        { value: 'latin1_swedish_ci', label: 'latin1_swedish_ci' },
      ]}
    />
  </div>
  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.cancel')}</Button>
    <Button variant="primary" disabled={!name.trim()} onclick={submit}>
      {t('schema.reviewApply')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-schema-form {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }
</style>
