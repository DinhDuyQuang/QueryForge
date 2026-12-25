import '@testing-library/jest-dom/vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import App from './App.svelte';
import { findKeybindingConflicts } from './lib/commands/registry.svelte';

afterEach(() => {
  cleanup();
});

describe('App Shell', () => {
  it('renders QueryForge home connections screen & zero shortcut conflicts', () => {
    render(App);
    expect(screen.getByText('MySQL Connections')).toBeInTheDocument();
    expect(screen.getAllByText('New Connection').length).toBeGreaterThan(0);
    expect(findKeybindingConflicts()).toHaveLength(0);
  });
});
