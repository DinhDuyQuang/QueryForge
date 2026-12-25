<script lang="ts">
  import Dialog from './Dialog.svelte';
  import Button from './Button.svelte';

  interface Props {
    open: boolean;
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    onConfirm: () => void;
    onCancel?: () => void;
  }

  let {
    open = $bindable(),
    title,
    message,
    confirmLabel = 'Confirm',
    cancelLabel = 'Cancel',
    danger = false,
    onConfirm,
    onCancel,
  }: Props = $props();

  function handleCancel(): void {
    open = false;
    onCancel?.();
  }

  function handleConfirm(): void {
    open = false;
    onConfirm();
  }
</script>

<Dialog bind:open {title} width="420px" onClose={onCancel}>
  <p class="qf-confirm-msg">{message}</p>
  {#snippet footer()}
    <Button variant="secondary" onclick={handleCancel}>{cancelLabel}</Button>
    <Button variant={danger ? 'danger' : 'primary'} onclick={handleConfirm}>
      {confirmLabel}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-confirm-msg {
    margin: 0;
    color: var(--fg-default);
    line-height: 1.5;
  }
</style>
