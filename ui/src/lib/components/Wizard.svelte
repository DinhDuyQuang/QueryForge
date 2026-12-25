<script lang="ts">
  import type { Snippet } from 'svelte';
  import Button from './Button.svelte';

  export interface WizardStep {
    id: string;
    title: string;
    canProceed?: boolean;
  }

  interface Props {
    steps: readonly WizardStep[];
    currentStep?: number;
    backLabel?: string;
    nextLabel?: string;
    finishLabel?: string;
    onFinish: () => void;
    stepContent: Snippet<[WizardStep, number]>;
  }

  let {
    steps,
    currentStep = $bindable(0),
    backLabel = 'Back',
    nextLabel = 'Next',
    finishLabel = 'Finish',
    onFinish,
    stepContent,
  }: Props = $props();

  const active = $derived(steps[currentStep]);
  const isFirst = $derived(currentStep <= 0);
  const isLast = $derived(currentStep >= steps.length - 1);
  const canNext = $derived(active?.canProceed ?? true);
</script>

<div class="qf-wizard">
  <ol class="qf-wizard-steps">
    {#each steps as step, idx (step.id)}
      <li
        class="qf-wizard-step {idx === currentStep
          ? 'is-current'
          : idx < currentStep
            ? 'is-done'
            : ''}"
      >
        <span class="qf-wizard-num">{idx + 1}</span>
        <span>{step.title}</span>
      </li>
    {/each}
  </ol>

  <div class="qf-wizard-body">
    {#if active}
      {@render stepContent(active, currentStep)}
    {/if}
  </div>

  <div class="qf-wizard-actions">
    <Button
      variant="secondary"
      disabled={isFirst}
      onclick={() => (currentStep = Math.max(0, currentStep - 1))}
    >
      {backLabel}
    </Button>
    {#if isLast}
      <Button variant="primary" disabled={!canNext} onclick={onFinish}>
        {finishLabel}
      </Button>
    {:else}
      <Button
        variant="primary"
        disabled={!canNext}
        onclick={() => (currentStep = Math.min(steps.length - 1, currentStep + 1))}
      >
        {nextLabel}
      </Button>
    {/if}
  </div>
</div>

<style>
  .qf-wizard {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-5);
  }

  .qf-wizard-steps {
    display: flex;
    gap: var(--qf-space-4);
    list-style: none;
    padding: 0;
    margin: 0;
    border-bottom: var(--qf-border-width) solid var(--border);
    padding-bottom: var(--qf-space-4);
  }

  .qf-wizard-step {
    display: inline-flex;
    align-items: center;
    gap: var(--qf-space-2);
    color: var(--fg-muted);
    font-size: 12px;
  }

  .qf-wizard-step.is-current {
    color: var(--fg-default);
    font-weight: 600;
  }

  .qf-wizard-num {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: var(--qf-radius-full);
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border);
    font-size: 11px;
  }

  .qf-wizard-step.is-current .qf-wizard-num {
    background: var(--accent);
    color: var(--fg-on-accent);
    border-color: var(--accent);
  }

  .qf-wizard-actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--qf-space-3);
  }
</style>
