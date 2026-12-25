<script lang="ts">
  import { Button, Dialog } from '../components';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte';
  import { metaGetCreateDdl } from '../ipc/meta';

  interface Props {
    open: boolean;
    sessionId: string;
    kind: 'view' | 'procedure' | 'function';
    schemaName: string;
    objectName: string | null;
    onClose: () => void;
    onReviewSql: (statements: string[]) => void;
  }

  let {
    open = $bindable(),
    sessionId,
    kind,
    schemaName,
    objectName,
    onClose,
    onReviewSql,
  }: Props = $props();

  let ddlText = $state('');
  const isAlter = $derived(Boolean(objectName));

  function starterTemplate(): string {
    const qSchema = `\`${schemaName.replaceAll('`', '``')}\``;
    if (kind === 'view') {
      return `CREATE OR REPLACE VIEW ${qSchema}.\`new_view\` AS\nSELECT 1 AS id;`;
    }
    if (kind === 'procedure') {
      return `CREATE PROCEDURE ${qSchema}.\`new_proc\`(IN p_id INT)\n-- @param p_id Sample parameter\nBEGIN\n  SELECT p_id AS result;\nEND`;
    }
    return `CREATE FUNCTION ${qSchema}.\`new_func\`(p_val INT)\nRETURNS INT\nDETERMINISTIC\n-- @param p_val Input value\nBEGIN\n  RETURN p_val;\nEND`;
  }

  $effect(() => {
    if (open) {
      if (!objectName) {
        ddlText = starterTemplate();
      } else {
        ddlText = '';
        void metaGetCreateDdl(sessionId, kind, schemaName, objectName)
          .then((res) => (ddlText = res))
          .catch(() => (ddlText = starterTemplate()));
      }
    }
  });

  function apply(): void {
    const trimmed = ddlText.trim();
    if (!trimmed) return;
    const stmts: string[] = [];
    if (isAlter && objectName && (kind === 'procedure' || kind === 'function')) {
      const kw = kind === 'procedure' ? 'PROCEDURE' : 'FUNCTION';
      const qObj = `\`${schemaName.replaceAll('`', '``')}\`.\`${objectName.replaceAll('`', '``')}\``;
      stmts.push(`DROP ${kw} IF EXISTS ${qObj}`);
    }
    stmts.push(trimmed.replace(/;+$/, ''));
    open = false;
    onReviewSql(stmts);
  }

  const title = $derived(
    kind === 'view'
      ? t('schema.ddlEditorView')
      : kind === 'procedure'
        ? t('schema.ddlEditorProc')
        : t('schema.ddlEditorFunc'),
  );
</script>

<Dialog bind:open {title} width="720px" {onClose}>
  <div class="qf-obj-ed">
    {#if isAlter && (kind === 'procedure' || kind === 'function')}
      <div class="qf-obj-warn">
        <Icon name="warning" size={14} />
        <span>{t('schema.grantLossWarning')}</span>
      </div>
    {/if}
    <textarea class="qf-obj-sql" bind:value={ddlText} rows={15}></textarea>
  </div>
  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.cancel')}</Button>
    <Button variant="primary" onclick={apply}>{t('schema.reviewApply')}</Button>
  {/snippet}
</Dialog>

<style>
  .qf-obj-ed {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
  }

  .qf-obj-warn {
    display: flex;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-3);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--warning);
    color: var(--warning);
    font-size: 12px;
  }

  .qf-obj-sql {
    width: 100%;
    padding: var(--qf-space-3);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-app);
    color: var(--fg-default);
    font-family: var(--editor-font-family);
    font-size: var(--editor-font-size);
    resize: vertical;
  }
</style>
