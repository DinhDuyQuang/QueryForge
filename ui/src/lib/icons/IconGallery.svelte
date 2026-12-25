<script lang="ts">
  import { ALL_ICON_NAMES } from './icons';
  import Icon from './Icon.svelte';
  import Dialog from '../components/Dialog.svelte';
  import Input from '../components/Input.svelte';
  import { t } from '../i18n/index.svelte';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open = $bindable(), onClose }: Props = $props();
  let query = $state('');

  const filtered = $derived(
    ALL_ICON_NAMES.filter((name) => name.toLowerCase().includes(query.trim().toLowerCase())),
  );
</script>

<Dialog
  bind:open
  title={t('icons.galleryTitle', { count: ALL_ICON_NAMES.length })}
  width="720px"
  {onClose}
>
  <div class="gallery">
    <Input bind:value={query} placeholder={t('icons.searchPlaceholder')} />
    <div class="grid">
      {#each filtered as name (name)}
        <div class="tile" title={name}>
          <div class="previews">
            <Icon {name} size={16} />
            <Icon {name} size={24} />
          </div>
          <span class="name">{name}</span>
        </div>
      {/each}
    </div>
  </div>
</Dialog>

<style>
  .gallery {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-4);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: var(--qf-space-3);
    max-height: 420px;
    overflow-y: auto;
    padding: var(--qf-space-1);
  }

  .tile {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--qf-space-2);
    padding: var(--qf-space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--bg-elevated);
  }

  .previews {
    display: flex;
    align-items: center;
    gap: var(--qf-space-4);
    color: var(--fg-default);
  }

  .name {
    font-size: 11px;
    color: var(--fg-muted);
    word-break: break-all;
    text-align: center;
  }
</style>
