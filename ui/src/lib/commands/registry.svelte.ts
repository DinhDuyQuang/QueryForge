import { SvelteMap } from 'svelte/reactivity';
import type { IconName } from '../icons/icons';

export type CommandContext = 'global' | 'editor' | 'grid' | 'tree';

export interface CommandDefinition {
  id: string;
  labelKey: string;
  category: string;
  icon?: IconName;
  keybinding?: string;
  when?: CommandContext;
  handler: () => void;
}

const commandsMap = new SvelteMap<string, CommandDefinition>();
let activeContext = $state<CommandContext>('global');

export function setActiveContext(ctx: CommandContext): void {
  activeContext = ctx;
}

export function getActiveContext(): CommandContext {
  return activeContext;
}

export function registerCommand(def: CommandDefinition): () => void {
  commandsMap.set(def.id, def);
  return () => {
    commandsMap.delete(def.id);
  };
}

export function registerCommands(defs: readonly CommandDefinition[]): () => void {
  for (const def of defs) {
    commandsMap.set(def.id, def);
  }
  return () => {
    for (const def of defs) {
      commandsMap.delete(def.id);
    }
  };
}

export function listCommands(): CommandDefinition[] {
  return Array.from(commandsMap.values());
}

export function clearCommands(): void {
  commandsMap.clear();
}

/**
 * Normalizes a keybinding string (e.g. `Ctrl+Shift+P`) to canonical lowercase form.
 */
export function normalizeKeybinding(binding: string): string {
  const parts = binding
    .split('+')
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);
  const mods: string[] = [];
  let key = '';
  for (const part of parts) {
    if (part === 'ctrl' || part === 'cmd' || part === 'mod') {
      if (!mods.includes('mod')) mods.push('mod');
    } else if (part === 'shift') {
      if (!mods.includes('shift')) mods.push('shift');
    } else if (part === 'alt') {
      if (!mods.includes('alt')) mods.push('alt');
    } else {
      key = part;
    }
  }
  mods.sort();
  return [...mods, key].join('+');
}

export function eventToKeybinding(event: KeyboardEvent): string {
  const mods: string[] = [];
  if (event.ctrlKey || event.metaKey) mods.push('mod');
  if (event.shiftKey) mods.push('shift');
  if (event.altKey) mods.push('alt');
  mods.sort();

  let key = event.key.toLowerCase();
  if (key === ' ') key = 'space';
  if (key === '=') key = '+';
  return [...mods, key].join('+');
}

export interface KeybindingConflict {
  keybinding: string;
  context: CommandContext;
  commandIds: string[];
}

/**
 * Detects duplicate keybindings within the same `when` context.
 */
export function findKeybindingConflicts(
  cmds: readonly CommandDefinition[] = listCommands(),
): KeybindingConflict[] {
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  const buckets = new Map<string, string[]>();
  for (const cmd of cmds) {
    if (!cmd.keybinding) continue;
    const ctx = cmd.when ?? 'global';
    const norm = normalizeKeybinding(cmd.keybinding);
    const bucketKey = `${ctx}::${norm}`;
    const list = buckets.get(bucketKey) ?? [];
    list.push(cmd.id);
    buckets.set(bucketKey, list);
  }

  const conflicts: KeybindingConflict[] = [];
  for (const [bucketKey, ids] of buckets) {
    if (ids.length > 1) {
      const [ctx, keybinding] = bucketKey.split('::') as [CommandContext, string];
      conflicts.push({ keybinding, context: ctx, commandIds: ids });
    }
  }
  return conflicts;
}

/**
 * Installs a global keydown listener dispatching registered shortcuts.
 */
export function installCommandShortcuts(): () => void {
  const onKeyDown = (event: KeyboardEvent): void => {
    const combo = eventToKeybinding(event);
    const all = listCommands();

    // Prefer context-specific match first, then global match
    const match =
      all.find(
        (c) =>
          c.keybinding &&
          (c.when ?? 'global') === activeContext &&
          normalizeKeybinding(c.keybinding) === combo,
      ) ??
      all.find(
        (c) =>
          c.keybinding &&
          (c.when ?? 'global') === 'global' &&
          normalizeKeybinding(c.keybinding) === combo,
      );

    if (match) {
      event.preventDefault();
      event.stopPropagation();
      match.handler();
    }
  };

  window.addEventListener('keydown', onKeyDown, { capture: true });
  return () => window.removeEventListener('keydown', onKeyDown, { capture: true });
}
