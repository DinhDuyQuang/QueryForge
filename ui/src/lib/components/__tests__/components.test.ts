import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Button from '../Button.svelte';
import Switch from '../Switch.svelte';
import Tabs from '../Tabs.svelte';
import ConfirmDialog from '../ConfirmDialog.svelte';
import Tree, { type TreeNodeData } from '../Tree.svelte';
import ProgressBar from '../ProgressBar.svelte';
import EmptyState from '../EmptyState.svelte';

afterEach(() => {
  cleanup();
});

describe('Foundation UI Components', () => {
  it('renders Button and handles click & loading state', async () => {
    const onClick = vi.fn();
    const { rerender } = render(Button, {
      props: { variant: 'primary', onclick: onClick },
    });
    const btn = screen.getByRole('button');
    await fireEvent.click(btn);
    expect(onClick).toHaveBeenCalledTimes(1);

    await rerender({ variant: 'primary', loading: true, onclick: onClick });
    expect(btn).toBeDisabled();
    expect(btn).toHaveAttribute('aria-busy', 'true');
  });

  it('toggles Switch via aria-checked', async () => {
    render(Switch, { props: { checked: false, label: 'Auto Count' } });
    const sw = screen.getByRole('switch', { name: 'Auto Count' });
    expect(sw).toHaveAttribute('aria-checked', 'false');
    await fireEvent.click(sw);
    expect(sw).toHaveAttribute('aria-checked', 'true');
  });

  it('renders Tabs and invokes onSelect / onClose', async () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    render(Tabs, {
      props: {
        activeId: 't1',
        items: [
          { id: 't1', label: 'Query 1', closable: true },
          { id: 't2', label: 'Query 2', closable: true, dirty: true },
        ],
        onSelect,
        onClose,
      },
    });
    await fireEvent.click(screen.getByRole('tab', { name: /Query 2/i }));
    expect(onSelect).toHaveBeenCalledWith('t2');

    await fireEvent.click(screen.getByRole('button', { name: 'Close Query 1' }));
    expect(onClose).toHaveBeenCalledWith('t1');
  });

  it('handles ConfirmDialog confirm & cancel', async () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(ConfirmDialog, {
      props: {
        open: true,
        title: 'Drop Table',
        message: 'Are you sure?',
        danger: true,
        onConfirm,
        onCancel,
      },
    });
    expect(screen.getByRole('dialog', { name: 'Drop Table' })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Confirm' }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it('does not close Dialog on backdrop click or Escape, only via Close/Cancel buttons', async () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    const { container } = render(ConfirmDialog, {
      props: {
        open: true,
        title: 'Strict Dialog',
        message: 'Must click button to close.',
        onConfirm,
        onCancel,
      },
    });
    const backdrop = container.querySelector('.qf-dialog-backdrop') as HTMLElement;
    expect(backdrop).toBeInTheDocument();

    await fireEvent.click(backdrop);
    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByRole('dialog', { name: 'Strict Dialog' })).toBeInTheDocument();

    await fireEvent.keyDown(backdrop, { key: 'Escape' });
    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByRole('dialog', { name: 'Strict Dialog' })).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it('virtualizes 50,000 Tree nodes and renders only visible window', () => {
    const nodes: TreeNodeData[] = Array.from({ length: 50_000 }, (_, i) => ({
      id: `node-${i}`,
      label: `table_${i}`,
      icon: 'table',
    }));

    render(Tree, {
      props: {
        nodes,
        rowHeight: 22,
        viewportHeight: 330,
      },
    });

    const renderedItems = screen.getAllByRole('treeitem');
    expect(renderedItems.length).toBeGreaterThan(0);
    expect(renderedItems.length).toBeLessThan(40);
  });

  it('renders ProgressBar & EmptyState with ARIA roles', () => {
    render(ProgressBar, { props: { value: 45, max: 100, label: 'Exporting' } });
    const bar = screen.getByRole('progressbar', { name: 'Exporting' });
    expect(bar).toHaveAttribute('aria-valuenow', '45');

    render(EmptyState, {
      props: { title: 'No Tables', description: 'Create a table first.' },
    });
    expect(screen.getByText('No Tables')).toBeInTheDocument();
  });
});
