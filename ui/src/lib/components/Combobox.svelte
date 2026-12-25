<script lang="ts">
  export interface ComboboxOption {
    value: string;
    label: string;
  }

  interface Props {
    value: string;
    options: readonly ComboboxOption[];
    placeholder?: string;
    label?: string;
    onchange?: (value: string) => void;
  }

  let { value = $bindable(''), options, placeholder = '', label, onchange }: Props = $props();

  let open = $state(false);
  let activeIdx = $state(0);
  const listboxId = `qf-combo-list-${Math.random().toString(36).slice(2, 8)}`;

  const filtered = $derived(
    options.filter((opt) => opt.label.toLowerCase().includes(value.trim().toLowerCase())),
  );

  function selectOption(opt: ComboboxOption): void {
    value = opt.value;
    open = false;
    onchange?.(opt.value);
  }

  function handleKeyDown(event: KeyboardEvent): void {
    if (!open && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      open = true;
      return;
    }
    if (!open) return;

    if (event.key === 'ArrowDown') {
      event.preventDefault();
      activeIdx = Math.min(filtered.length - 1, activeIdx + 1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      activeIdx = Math.max(0, activeIdx - 1);
    } else if (event.key === 'Enter' && filtered[activeIdx]) {
      event.preventDefault();
      selectOption(filtered[activeIdx]!);
    } else if (event.key === 'Escape') {
      open = false;
    }
  }
</script>

<div class="qf-combo">
  {#if label}
    <span class="qf-label">{label}</span>
  {/if}
  <input
    type="text"
    role="combobox"
    aria-expanded={open}
    aria-controls={listboxId}
    aria-autocomplete="list"
    bind:value
    {placeholder}
    class="qf-input"
    onfocus={() => (open = true)}
    onblur={() => setTimeout(() => (open = false), 150)}
    oninput={() => {
      open = true;
      activeIdx = 0;
      onchange?.(value);
    }}
    onkeydown={handleKeyDown}
  />
  {#if open && filtered.length > 0}
    <ul id={listboxId} class="qf-combo-list" role="listbox">
      {#each filtered as opt, idx (opt.value)}
        <li role="option" aria-selected={idx === activeIdx}>
          <button
            type="button"
            class="qf-combo-item {idx === activeIdx ? 'is-active' : ''}"
            onmousedown={() => selectOption(opt)}
          >
            {opt.label}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .qf-combo {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
  }

  .qf-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-muted);
  }

  .qf-input {
    height: var(--input-h);
    padding: 0 var(--qf-space-4);
    border-radius: var(--radius-control);
    border: var(--qf-border-width) solid var(--border);
    background-color: var(--bg-app);
    color: var(--fg-default);
    outline: none;
  }

  .qf-input:focus {
    border-color: var(--accent);
  }

  .qf-combo-list {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    margin: var(--qf-space-1) 0 0;
    padding: var(--qf-space-1);
    list-style: none;
    max-height: 200px;
    overflow-y: auto;
    background: var(--bg-elevated);
    border: var(--qf-border-width) solid var(--border-strong);
    border-radius: var(--radius-control);
    box-shadow: var(--qf-shadow-md);
    z-index: var(--qf-z-dropdown);
  }

  .qf-combo-item {
    width: 100%;
    text-align: left;
    padding: var(--qf-space-2) var(--qf-space-4);
    border: none;
    background: transparent;
    color: var(--fg-default);
    border-radius: var(--radius-control);
    cursor: pointer;
  }

  .qf-combo-item.is-active,
  .qf-combo-item:hover {
    background: var(--bg-hover);
  }
</style>
