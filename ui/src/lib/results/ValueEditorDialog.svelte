<script lang="ts">
  import { Button, Dialog } from '../components';
  import { t } from '../i18n/index.svelte';
  import type { CellValue } from '../ipc/bindings/CellValue';
  import type { ColumnMeta } from '../ipc/bindings/ColumnMeta';

  interface Props {
    open: boolean;
    column: ColumnMeta | null;
    value: CellValue;
    editable: boolean;
    onApply: (next: CellValue) => void;
    onClose: () => void;
  }

  let { open = $bindable(), column, value, editable, onApply, onClose }: Props = $props();

  let mode = $state<'text' | 'json' | 'hex' | 'image'>('text');
  let draft = $state('');
  let jsonError = $state<string | null>(null);

  const isBinary = $derived(value.t === 'Bytes' || Boolean(column?.is_binary));

  $effect(() => {
    if (!open) return;
    jsonError = null;
    if (value.t === 'Null') {
      draft = '';
      mode = 'text';
    } else if (value.t === 'Bytes') {
      draft = value.v;
      mode = 'hex';
    } else {
      draft = String(value.v);
      const trimmed = draft.trim();
      if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
        try {
          draft = JSON.stringify(JSON.parse(trimmed), null, 2);
          mode = 'json';
        } catch {
          mode = 'text';
        }
      } else {
        mode = 'text';
      }
    }
  });

  function formatJson(): void {
    try {
      draft = JSON.stringify(JSON.parse(draft), null, 2);
      jsonError = null;
    } catch (err) {
      jsonError = err instanceof Error ? err.message : 'Invalid JSON';
    }
  }

  function handleSave(): void {
    if (mode === 'json') {
      try {
        JSON.parse(draft);
        jsonError = null;
      } catch (err) {
        jsonError = err instanceof Error ? err.message : 'Invalid JSON';
        return;
      }
    }
    if (isBinary && mode === 'hex') {
      onApply({ t: 'Bytes', v: draft.startsWith('0x') ? draft : `0x${draft}` });
    } else {
      onApply({ t: 'Text', v: draft });
    }
    onClose();
  }
</script>

<Dialog
  bind:open
  title={`${t('results.valueEditor')} — ${column?.name ?? ''}`}
  width="640px"
  {onClose}
>
  <div class="qf-ve-bar">
    <div class="qf-ve-tabs">
      <button
        type="button"
        class="qf-ve-tab {mode === 'text' ? 'is-active' : ''}"
        onclick={() => (mode = 'text')}
      >
        Text
      </button>
      <button
        type="button"
        class="qf-ve-tab {mode === 'json' ? 'is-active' : ''}"
        onclick={() => (mode = 'json')}
      >
        JSON
      </button>
      <button
        type="button"
        class="qf-ve-tab {mode === 'hex' ? 'is-active' : ''}"
        onclick={() => (mode = 'hex')}
      >
        Hex
      </button>
    </div>
    <span class="qf-ve-meta">
      {column?.column_type ?? ''} · {draft.length} chars
    </span>
    {#if mode === 'json'}
      <Button variant="ghost" size="sm" onclick={formatJson}>{t('editor.format')}</Button>
    {/if}
  </div>

  {#if jsonError}
    <p class="qf-ve-err">{jsonError}</p>
  {/if}

  <textarea class="qf-ve-area" bind:value={draft} readonly={!editable} rows={14}></textarea>

  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
    {#if editable}
      <Button
        variant="secondary"
        disabled={column ? !column.is_nullable : false}
        onclick={() => {
          onApply({ t: 'Null' });
          onClose();
        }}
      >
        Set NULL
      </Button>
      <Button variant="primary" onclick={handleSave}>{t('common.save')}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .qf-ve-bar {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    margin-bottom: var(--qf-space-2);
  }

  .qf-ve-tabs {
    display: flex;
    gap: 2px;
  }

  .qf-ve-tab {
    border: var(--qf-border-width) solid var(--border);
    background: var(--bg-panel);
    color: var(--fg-muted);
    padding: 3px 8px;
    font-size: 12px;
    border-radius: var(--radius-control);
    cursor: pointer;
  }

  .qf-ve-tab.is-active {
    background: var(--accent-soft);
    color: var(--fg-default);
    font-weight: 600;
  }

  .qf-ve-meta {
    margin-left: auto;
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-ve-err {
    margin: 0 0 var(--qf-space-2);
    color: var(--danger);
    font-size: 12px;
  }

  .qf-ve-area {
    width: 100%;
    box-sizing: border-box;
    background-color: var(--bg-panel);
    color: var(--fg-default);
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    padding: var(--qf-space-3);
    font-family: var(--font-mono, monospace);
    font-size: 12px;
    resize: vertical;
  }
</style>
