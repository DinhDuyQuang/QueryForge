<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';

  interface Props {
    icon?: IconName;
    title: string;
    description?: string;
    actions?: Snippet;
  }

  let { icon = 'info', title, description, actions }: Props = $props();
</script>

<div class="qf-empty">
  <div class="qf-empty-icon">
    <Icon name={icon} size={28} />
  </div>
  <h3 class="qf-empty-title">{title}</h3>
  {#if description}
    <p class="qf-empty-desc">{description}</p>
  {/if}
  {#if actions}
    <div class="qf-empty-actions">
      {@render actions()}
    </div>
  {/if}
</div>

<style>
  .qf-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: var(--qf-space-7);
    gap: var(--qf-space-3);
    color: var(--fg-muted);
    height: 100%;
  }

  .qf-empty-icon {
    opacity: 0.7;
  }

  .qf-empty-title {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--fg-default);
  }

  .qf-empty-desc {
    margin: 0;
    max-width: 340px;
    font-size: 12px;
    line-height: 1.5;
  }

  .qf-empty-actions {
    margin-top: var(--qf-space-3);
    display: flex;
    gap: var(--qf-space-3);
  }
</style>
