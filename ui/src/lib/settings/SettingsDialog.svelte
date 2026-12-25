<script lang="ts">
  import { Button, Dialog, Input, NumberInput, Select, Switch, pushToast } from '../components';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { t } from '../i18n/index.svelte';
  import { listCommands } from '../commands/registry.svelte';
  import { BUILTIN_THEMES } from '../themes/builtins';
  import { CODE_FONT_PRESETS, UI_FONT_PRESETS } from '../themes/fonts';
  import { exportThemeJson, resolveTheme, validateThemeJson } from '../themes/manager';
  import { ACCENT_PALETTE, SKIN_PRESETS, type SkinPresetId } from '../themes/skins';
  import {
    addCustomTheme,
    getAppSettings,
    getCustomThemes,
    patchSettings,
    resetSettingsSection,
    type SettingsGroupKey,
  } from './store.svelte';

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open = $bindable(), onClose }: Props = $props();

  type CategoryId =
    'general' | 'appearance' | 'editor' | 'query' | 'grid' | 'security' | 'shortcuts';

  const CATEGORIES: readonly { id: CategoryId; labelKey: string; icon: IconName }[] = [
    { id: 'general', labelKey: 'settings.categories.general', icon: 'settings' },
    { id: 'appearance', labelKey: 'settings.categories.appearance', icon: 'palette' },
    { id: 'editor', labelKey: 'settings.categories.editor', icon: 'code' },
    { id: 'query', labelKey: 'settings.categories.query', icon: 'execute' },
    { id: 'grid', labelKey: 'settings.categories.grid', icon: 'grid' },
    { id: 'security', labelKey: 'settings.categories.security', icon: 'shield' },
    { id: 'shortcuts', labelKey: 'settings.categories.shortcuts', icon: 'keyboard' },
  ];

  let activeCategory = $state<CategoryId>('general');
  let search = $state('');
  let themeFileInput = $state<HTMLInputElement | null>(null);

  const settings = $derived(getAppSettings());
  const customThemes = $derived(getCustomThemes());
  const commands = $derived(listCommands());

  const filteredCategories = $derived(
    CATEGORIES.filter((cat) => {
      const q = search.trim().toLowerCase();
      if (!q) return true;
      return t(cat.labelKey).toLowerCase().includes(q) || cat.id.includes(q);
    }),
  );

  const themeOptions = $derived([
    { value: 'system', label: t('settings.appearance.themeSystem') },
    ...BUILTIN_THEMES.map((th) => ({ value: th.id, label: th.name })),
    ...customThemes.map((th) => ({ value: th.id, label: `${th.name} (Custom)` })),
  ]);

  function applySkinPreset(presetId: string): void {
    const preset = SKIN_PRESETS.find((p) => p.id === (presetId as SkinPresetId));
    if (!preset) return;
    void patchSettings({
      ui: {
        skin: preset.id,
        density: preset.density,
        corner_style: preset.corner_style,
        accent: preset.accent,
      },
    });
  }

  async function handleImportTheme(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = validateThemeJson(JSON.parse(text));
      addCustomTheme(parsed);
      await patchSettings({ ui: { theme: parsed.id } });
      pushToast(`Theme "${parsed.name}" imported`, 'success');
    } catch (err) {
      pushToast(err instanceof Error ? err.message : 'Invalid theme JSON', 'error');
    } finally {
      input.value = '';
    }
  }

  function handleExportTheme(): void {
    const active = resolveTheme(settings.ui.theme, customThemes);
    const json = exportThemeJson(active);
    const blob = new Blob([json], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${active.id.replace(/^custom:/, '')}.queryforge-theme.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  function currentResetGroup(): SettingsGroupKey | null {
    if (activeCategory === 'general') return 'ui';
    if (activeCategory === 'appearance') return 'ui';
    if (activeCategory === 'editor') return 'editor';
    if (activeCategory === 'query') return 'query';
    if (activeCategory === 'grid') return 'grid';
    if (activeCategory === 'security') return 'security';
    return null;
  }

  const resetGroup = $derived(currentResetGroup());
</script>

<Dialog bind:open title={t('settings.title')} width="780px" {onClose}>
  <div class="qf-settings">
    <aside class="qf-settings-nav">
      <Input bind:value={search} placeholder={t('settings.searchPlaceholder')} />
      <ul class="qf-settings-list">
        {#each filteredCategories as cat (cat.id)}
          <li>
            <button
              type="button"
              class="qf-settings-nav-btn {activeCategory === cat.id ? 'is-active' : ''}"
              onclick={() => (activeCategory = cat.id)}
            >
              <Icon name={cat.icon} size={14} />
              <span>{t(cat.labelKey)}</span>
            </button>
          </li>
        {/each}
      </ul>
    </aside>

    <section class="qf-settings-body">
      {#if activeCategory === 'general'}
        <div class="qf-settings-group">
          <Select
            label={t('settings.general.language')}
            value={settings.ui.language}
            options={[
              { value: 'en', label: 'English' },
              { value: 'vi', label: 'Tiếng Việt' },
            ]}
            onchange={(language) => void patchSettings({ ui: { language } })}
          />
          <p class="qf-hint">{t('settings.general.languageDesc')}</p>

          <Switch
            checked={settings.ui.restore_session}
            label={t('settings.general.restoreSession')}
            onchange={(restore_session) => void patchSettings({ ui: { restore_session } })}
          />
          <p class="qf-hint">{t('settings.general.restoreSessionDesc')}</p>
        </div>
      {:else if activeCategory === 'appearance'}
        <div class="qf-settings-group">
          <div class="qf-row-inline">
            <div class="qf-grow">
              <Select
                label={t('settings.appearance.theme')}
                value={settings.ui.theme}
                options={themeOptions}
                onchange={(theme) => void patchSettings({ ui: { theme } })}
              />
            </div>
            <Button variant="secondary" icon="import" onclick={() => themeFileInput?.click()}>
              {t('settings.appearance.importTheme')}
            </Button>
            <Button variant="secondary" icon="export" onclick={handleExportTheme}>
              {t('settings.appearance.exportTheme')}
            </Button>
            <input
              bind:this={themeFileInput}
              type="file"
              accept=".json,application/json"
              class="qf-hidden-input"
              onchange={handleImportTheme}
            />
          </div>

          <Select
            label={t('settings.appearance.skinPreset')}
            value={settings.ui.skin}
            options={[
              { value: 'compact-pro', label: t('settings.appearance.skinCompactPro') },
              { value: 'balanced', label: t('settings.appearance.skinBalanced') },
              { value: 'comfort', label: t('settings.appearance.skinComfort') },
              { value: 'focus', label: t('settings.appearance.skinFocus') },
            ]}
            onchange={applySkinPreset}
          />

          <div class="qf-grid-2">
            <Select
              label={t('settings.appearance.density')}
              value={settings.ui.density}
              options={[
                { value: 'compact', label: t('settings.appearance.densityCompact') },
                { value: 'default', label: t('settings.appearance.densityDefault') },
                { value: 'comfortable', label: t('settings.appearance.densityComfortable') },
              ]}
              onchange={(density) => void patchSettings({ ui: { density } })}
            />
            <Select
              label={t('settings.appearance.cornerStyle')}
              value={settings.ui.corner_style}
              options={[
                { value: 'rounded', label: t('settings.appearance.cornerRounded') },
                { value: 'sharp', label: t('settings.appearance.cornerSharp') },
              ]}
              onchange={(corner_style) => void patchSettings({ ui: { corner_style } })}
            />
          </div>

          <div class="qf-accent-row">
            <span class="qf-sub-label">{t('settings.appearance.accentColor')}</span>
            <div class="qf-swatches">
              {#each ACCENT_PALETTE as swatch (swatch.id)}
                <button
                  type="button"
                  class="qf-swatch {settings.ui.accent.toLowerCase() === swatch.hex
                    ? 'is-active'
                    : ''}"
                  style:background-color={swatch.hex}
                  aria-label={swatch.label}
                  title={swatch.label}
                  onclick={() => void patchSettings({ ui: { accent: swatch.hex } })}
                ></button>
              {/each}
              <input
                type="color"
                aria-label={t('settings.appearance.accentColor')}
                value={settings.ui.accent}
                onchange={(e) =>
                  void patchSettings({
                    ui: { accent: (e.currentTarget as HTMLInputElement).value },
                  })}
              />
            </div>
          </div>

          <div class="qf-grid-2">
            <Select
              label={t('settings.appearance.uiFont')}
              value={settings.ui.font_family}
              options={UI_FONT_PRESETS.map((f) => ({ value: f.stack, label: f.label }))}
              onchange={(font_family) => void patchSettings({ ui: { font_family } })}
            />
            <NumberInput
              label={t('settings.appearance.uiFontSize')}
              value={settings.ui.font_size}
              min={11}
              max={16}
              onchange={(font_size) => void patchSettings({ ui: { font_size } })}
            />
          </div>

          <div class="qf-grid-2">
            <Select
              label={t('settings.appearance.editorFont')}
              value={settings.editor.font_family}
              options={CODE_FONT_PRESETS.map((f) => ({ value: f.stack, label: f.label }))}
              onchange={(font_family) => void patchSettings({ editor: { font_family } })}
            />
            <NumberInput
              label={t('settings.appearance.editorFontSize')}
              value={settings.editor.font_size}
              min={10}
              max={24}
              onchange={(font_size) => void patchSettings({ editor: { font_size } })}
            />
          </div>

          <Switch
            checked={settings.editor.ligatures}
            label={t('settings.appearance.ligatures')}
            onchange={(ligatures) => void patchSettings({ editor: { ligatures } })}
          />

          <Select
            label={t('settings.appearance.backgroundPreset')}
            value={settings.ui.background_preset}
            options={[
              { value: 'none', label: t('settings.appearance.bgNone') },
              { value: 'grid', label: t('settings.appearance.bgGrid') },
              { value: 'dots', label: t('settings.appearance.bgDots') },
              { value: 'waves', label: t('settings.appearance.bgWaves') },
              { value: 'mesh', label: t('settings.appearance.bgMesh') },
            ]}
            onchange={(background_preset) => void patchSettings({ ui: { background_preset } })}
          />

          <div class="qf-grid-2">
            <label class="qf-range-field">
              <span
                >{t('settings.appearance.backgroundOpacity', {
                  value: settings.ui.background_opacity,
                })}</span
              >
              <input
                type="range"
                min="0"
                max="30"
                value={settings.ui.background_opacity}
                onchange={(e) =>
                  void patchSettings({
                    ui: { background_opacity: Number((e.currentTarget as HTMLInputElement).value) },
                  })}
              />
            </label>
            <label class="qf-range-field">
              <span
                >{t('settings.appearance.backgroundBlur', {
                  value: settings.ui.background_blur,
                })}</span
              >
              <input
                type="range"
                min="0"
                max="20"
                value={settings.ui.background_blur}
                onchange={(e) =>
                  void patchSettings({
                    ui: { background_blur: Number((e.currentTarget as HTMLInputElement).value) },
                  })}
              />
            </label>
          </div>

          <Switch
            checked={settings.ui.background_in_editor}
            label={t('settings.appearance.backgroundInEditor')}
            onchange={(background_in_editor) =>
              void patchSettings({ ui: { background_in_editor } })}
          />
        </div>
      {:else if activeCategory === 'editor'}
        <div class="qf-settings-group">
          <NumberInput
            label={t('settings.editor.tabSize')}
            value={settings.editor.tab_size}
            min={1}
            max={8}
            onchange={(tab_size) => void patchSettings({ editor: { tab_size } })}
          />
          <Switch
            checked={settings.editor.word_wrap}
            label={t('settings.editor.wordWrap')}
            onchange={(word_wrap) => void patchSettings({ editor: { word_wrap } })}
          />
          <Switch
            checked={settings.editor.line_numbers}
            label={t('settings.editor.lineNumbers')}
            onchange={(line_numbers) => void patchSettings({ editor: { line_numbers } })}
          />
          <Switch
            checked={settings.editor.autocomplete}
            label={t('settings.editor.autocomplete')}
            onchange={(autocomplete) => void patchSettings({ editor: { autocomplete } })}
          />
          <Switch
            checked={settings.editor.uppercase_keywords}
            label={t('settings.editor.uppercaseKeywords')}
            onchange={(uppercase_keywords) =>
              void patchSettings({ editor: { uppercase_keywords } })}
          />
        </div>
      {:else if activeCategory === 'query'}
        <div class="qf-settings-group">
          <NumberInput
            label={t('settings.query.defaultRowLimit')}
            value={settings.query.default_row_limit}
            min={1}
            max={1000000}
            onchange={(default_row_limit) => void patchSettings({ query: { default_row_limit } })}
          />
          <Switch
            checked={settings.query.stop_on_error}
            label={t('settings.query.stopOnError')}
            onchange={(stop_on_error) => void patchSettings({ query: { stop_on_error } })}
          />
        </div>
      {:else if activeCategory === 'grid'}
        <div class="qf-settings-group">
          <Switch
            checked={settings.grid.show_row_numbers}
            label={t('settings.grid.showRowNumbers')}
            onchange={(show_row_numbers) => void patchSettings({ grid: { show_row_numbers } })}
          />
          <Switch
            checked={settings.grid.auto_count_total}
            label={t('settings.grid.autoCountTotal')}
            onchange={(auto_count_total) => void patchSettings({ grid: { auto_count_total } })}
          />
          <NumberInput
            label={t('settings.grid.countTimeout')}
            value={settings.grid.count_timeout_s}
            min={1}
            max={300}
            onchange={(count_timeout_s) => void patchSettings({ grid: { count_timeout_s } })}
          />
          <Input
            label={t('settings.grid.nullDisplay')}
            value={settings.grid.null_display}
            onchange={(e) => {
              const val = (e.currentTarget as HTMLInputElement).value.trim();
              if (val) void patchSettings({ grid: { null_display: val } });
            }}
          />
          <Select
            label={t('settings.grid.dateFormat')}
            value={settings.grid.date_format}
            options={[
              { value: 'iso', label: t('settings.grid.dateIso') },
              { value: 'locale', label: t('settings.grid.dateLocale') },
              { value: 'mysql', label: t('settings.grid.dateMysql') },
            ]}
            onchange={(date_format) => void patchSettings({ grid: { date_format } })}
          />
        </div>
      {:else if activeCategory === 'security'}
        <div class="qf-settings-group">
          <Select
            label={t('settings.security.secretBackend')}
            value={settings.security.secret_backend}
            options={[
              { value: 'auto', label: t('settings.security.backendAuto') },
              { value: 'keyring', label: t('settings.security.backendKeyring') },
              { value: 'vault', label: t('settings.security.backendVault') },
            ]}
            onchange={(secret_backend) => void patchSettings({ security: { secret_backend } })}
          />
        </div>
      {:else if activeCategory === 'shortcuts'}
        <table class="qf-shortcuts-table">
          <thead>
            <tr>
              <th>{t('settings.shortcuts.command')}</th>
              <th>{t('settings.shortcuts.context')}</th>
              <th>{t('settings.shortcuts.keybinding')}</th>
            </tr>
          </thead>
          <tbody>
            {#each commands as cmd (cmd.id)}
              <tr>
                <td>{t(cmd.labelKey)}</td>
                <td><code>{cmd.when ?? 'global'}</code></td>
                <td>
                  {#if cmd.keybinding}
                    <kbd>{cmd.keybinding}</kbd>
                  {:else}
                    <span class="qf-muted">{t('settings.shortcuts.unbound')}</span>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  </div>

  {#snippet footer()}
    {#if resetGroup}
      <Button variant="ghost" onclick={() => void resetSettingsSection(resetGroup)}>
        {t('common.reset')}
      </Button>
    {/if}
    <Button
      variant="primary"
      onclick={() => {
        open = false;
        onClose();
      }}
    >
      {t('common.close')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .qf-settings {
    display: grid;
    grid-template-columns: 200px 1fr;
    gap: var(--qf-space-5);
    min-height: 400px;
  }

  .qf-settings-nav {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-3);
    border-right: var(--qf-border-width) solid var(--border);
    padding-right: var(--qf-space-4);
  }

  .qf-settings-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-1);
  }

  .qf-settings-nav-btn {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
    width: 100%;
    height: var(--btn-h);
    padding: 0 var(--qf-space-3);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--fg-muted);
    cursor: pointer;
    text-align: left;
  }

  .qf-settings-nav-btn:hover {
    background: var(--bg-hover);
    color: var(--fg-default);
  }

  .qf-settings-nav-btn.is-active {
    background: var(--bg-active);
    color: var(--fg-default);
    font-weight: 600;
  }

  .qf-settings-body {
    overflow-y: auto;
    max-height: 440px;
    padding-right: var(--qf-space-2);
  }

  .qf-settings-group {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-4);
  }

  .qf-row-inline {
    display: flex;
    align-items: flex-end;
    gap: var(--qf-space-3);
  }

  .qf-grow {
    flex: 1;
  }

  .qf-grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--qf-space-4);
  }

  .qf-hint {
    margin: -4px 0 4px;
    font-size: 11px;
    color: var(--fg-muted);
  }

  .qf-hidden-input {
    display: none;
  }

  .qf-accent-row {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
  }

  .qf-sub-label {
    font-size: 12px;
    font-weight: 500;
    color: var(--fg-muted);
  }

  .qf-swatches {
    display: flex;
    align-items: center;
    gap: var(--qf-space-3);
  }

  .qf-swatch {
    width: 22px;
    height: 22px;
    border-radius: var(--qf-radius-full);
    border: 2px solid transparent;
    cursor: pointer;
  }

  .qf-swatch.is-active {
    border-color: var(--fg-default);
  }

  .qf-range-field {
    display: flex;
    flex-direction: column;
    gap: var(--qf-space-2);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .qf-shortcuts-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  .qf-shortcuts-table th,
  .qf-shortcuts-table td {
    padding: var(--qf-space-3);
    border-bottom: var(--qf-border-width) solid var(--border);
    text-align: left;
  }

  .qf-shortcuts-table th {
    color: var(--fg-muted);
    font-weight: 600;
  }

  .qf-muted {
    color: var(--fg-muted);
  }
</style>
