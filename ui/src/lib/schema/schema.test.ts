import '@testing-library/jest-dom/vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { buildObjectContextMenu, type ObjectMenuHandlers } from './contextMenu';
import ReviewSqlDialog from './ReviewSqlDialog.svelte';
import { matchesWildcard } from './store.svelte';

afterEach(() => {
  cleanup();
});

function noopHandlers(): ObjectMenuHandlers {
  return {
    onSetDefaultSchema: vi.fn(),
    onFilterSchema: vi.fn(),
    onOpenSchemaInspector: vi.fn(),
    onCreateSchema: vi.fn(),
    onAlterSchema: vi.fn(),
    onDropSchema: vi.fn(),
    onCreateTable: vi.fn(),
    onCreateTableLike: vi.fn(),
    onAlterTable: vi.fn(),
    onOpenTableInspector: vi.fn(),
    onSelectRows: vi.fn(),
    onMaintenance: vi.fn(),
    onTruncateTable: vi.fn(),
    onDropTable: vi.fn(),
    onCreateView: vi.fn(),
    onAlterView: vi.fn(),
    onDropView: vi.fn(),
    onCreateRoutine: vi.fn(),
    onAlterRoutine: vi.fn(),
    onDropRoutine: vi.fn(),
    onCopyOrSend: vi.fn(),
    onRefresh: vi.fn(),
  };
}

describe('Schema Navigator & Object Management', () => {
  it('builds context menus with proper disabled/when states for schema and table', () => {
    const h = noopHandlers();
    const sysSchemaMenu = buildObjectContextMenu(
      { kind: 'schema', schema: 'mysql', isSystemSchema: true, isDefaultSchema: false },
      h,
    );
    expect(sysSchemaMenu.find((i) => i.id === 'drop-schema')?.disabled).toBe(true);
    expect(sysSchemaMenu.find((i) => i.id === 'alter-schema')?.disabled).toBe(true);

    const userTableMenu = buildObjectContextMenu(
      { kind: 'table', schema: 'qf_test', name: 'orders', isSystemSchema: false },
      h,
    );
    expect(userTableMenu.find((i) => i.id === 'select-rows')?.disabled).toBeFalsy();
    expect(userTableMenu.find((i) => i.id === 'alter-table')?.disabled).toBeFalsy();
    expect(userTableMenu.find((i) => i.id === 'drop')?.danger).toBe(true);
  });

  it('filters 5,000 table names with wildcard under 50 ms', () => {
    const tables = Array.from({ length: 5000 }, (_, i) => `user_orders_${i}`);
    const t0 = performance.now();
    const matched = tables.filter((name) => matchesWildcard(name, 'user_orders_49*'));
    const elapsed = performance.now() - t0;

    expect(matched.length).toBeGreaterThan(0);
    expect(elapsed).toBeLessThan(50);
  });

  it('renders ReviewSqlDialog with danger warning on DROP statements', () => {
    render(ReviewSqlDialog, {
      props: {
        open: true,
        sessionId: 's1',
        schema: 'qf_test',
        statements: ['DROP TABLE `qf_test`.`orders`'],
        onClose: () => {},
      },
    });
    expect(screen.getByRole('dialog', { name: 'Review SQL' })).toBeInTheDocument();
    expect(screen.getByText(/Destructive operation detected/i)).toBeInTheDocument();
  });
});
