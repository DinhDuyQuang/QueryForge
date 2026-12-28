<script lang="ts">
  import Button from '../components/Button.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Input from '../components/Input.svelte';
  import Icon from '../icons/Icon.svelte';
  import { t } from '../i18n/index.svelte';
  import { listCommands, type CommandDefinition } from './registry.svelte';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open = $bindable(), onClose }: Props = $props();
  let query = $state('');
  let activeIndex = $state(0);

  const commands = $derived(listCommands());
  const filtered = $derived(
    commands.filter((cmd) => {
      const q = query.trim().toLowerCase();
      if (!q) return true;
      const label = t(cmd.labelKey).toLowerCase();
      return (
        label.includes(q) ||
        cmd.category.toLowerCase().includes(q) ||
        cmd.id.toLowerCase().includes(q)
      );
    }),
  );

  $effect(() => {
    if (open) {
      query = '';
      activeIndex = 0;
    }
  });

  function runCommand(cmd: CommandDefinition): void {
    open = false;
    onClose();
    cmd.handler();
  }

  function handleKeyDown(event: KeyboardEvent): void {
    if (filtered.length === 0) return;
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      activeIndex = (activeIndex + 1) % filtered.length;
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      activeIndex = (activeIndex - 1 + filtered.length) % filtered.length;
    } else if (event.key === 'Enter' && filtered[activeIndex]) {
      event.preventDefault();
      runCommand(filtered[activeIndex]!);
    }
  }
</script>

<Dialog bind:open title={t('shell.openCommandPalette')} width="540px" {onClose}>
  <div class="qf-palette" role="presentation" onkeydown={handleKeyDown}>
    <Input
      bind:value={query}
      placeholder={t('commands.palettePlaceholder')}
      autofocus
      oninput={() => (activeIndex = 0)}
    />

    <ul class="qf-palette-list" role="listbox">
      {#if filtered.length === 0}
        <li class="qf-palette-empty">{t('commands.noMatches', { query })}</li>
      {:else}
        {#each filtered as cmd, idx (cmd.id)}
          <li role="option" aria-selected={idx === activeIndex}>
            <button
              type="button"
              class="qf-palette-item {idx === activeIndex ? 'is-active' : ''}"
              onmouseenter={() => (activeIndex = idx)}
              onclick={() => runCommand(cmd)}
            >
              {#if cmd.icon}
                <Icon name={cmd.icon} size={14} />
              {/if}
              <span class="qf-palette-cat">{cmd.category}</span>
              <span class="qf-palette-label">{t(cmd.labelKey)}</span>
              {#if cmd.keybinding}
                <kbd class="qf-kbd">{cmd.keybinding}</kbd>
              {/if}
            </button>
          </li>
        {/each}
      {/if}
    </ul>
  </div>
  {#snippet footer()}
    <Button variant="ghost" onclick={onClose}>{t('common.close')}</Button>
  {/snippet}
</Dialog>

<style>
  .qf-palette {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-4);
  }

  .qf-palette-list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 320px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-1);
  }

  .qf-palette-empty {
    padding: var(--qf-space-5);
    text-align: center;
    color: var(--fg-muted);
  }

  .qf-palette-item {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    width: 100%;
    padding: var(--qf-space-3) var(--qf-space-4);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-default);
    text-align: left;
    cursor: pointer;
  }

  .qf-palette-item.is-active,
  .qf-palette-item:hover {
    background-color: var(--bg-hover);
  }

  .qf-palette-cat {
    font-size: 11px;
    color: var(--fg-muted);
    min-width: 72px;
  }

  .qf-palette-label {
    flex: 1;
  }

  .qf-kbd {
    padding: 2px 6px;
    font-size: 11px;
    border: var(--qf-border-width) solid var(--border);
    border-radius: var(--radius-control);
    background-color: var(--bg-app);
    color: var(--fg-muted);
  }
</style>
