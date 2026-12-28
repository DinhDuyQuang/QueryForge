import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ResultSetData } from '../ipc/bindings/ResultSetData';
import ResultGrid from './ResultGrid.svelte';

if (typeof globalThis.ResizeObserver === 'undefined') {
  globalThis.ResizeObserver = class ResizeObserver {
    observe(): void {}
    unobserve(): void {}
    disconnect(): void {}
  };
}

vi.mock('../ipc/results', () => ({
  resultApplyEdits: vi.fn(),
  resultCountTotal: vi.fn().mockResolvedValue(null),
  resultDetectSource: vi.fn().mockResolvedValue({ editable: false, read_only_reason: null }),
  resultFetchPage: vi.fn(),
  resultGenerateEditSql: vi.fn(),
  resultGetRows: vi.fn(),
  resultQuickExport: vi.fn(),
  resultSort: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const SAMPLE_RS: ResultSetData = {
  result_id: 'rs-1',
  columns: [
    {
      name: 'id',
      org_name: 'id',
      table: 'customers',
      org_table: 'customers',
      schema: 'qf_test',
      column_type: 'BIGINT',
      is_nullable: false,
      is_primary_key: true,
      is_auto_increment: true,
      is_unsigned: true,
      is_binary: false,
      max_length: 20,
    },
    {
      name: 'customer_name',
      org_name: 'customer_name',
      table: 'customers',
      org_table: 'customers',
      schema: 'qf_test',
      column_type: 'VARCHAR',
      is_nullable: false,
      is_primary_key: false,
      is_auto_increment: false,
      is_unsigned: false,
      is_binary: false,
      max_length: 100,
    },
  ],
  rows: [
    [
      { t: 'Uint', v: '1' },
      { t: 'Text', v: 'Alice' },
    ],
  ],
  total_rows_fetched: 1,
  truncated: false,
  applied_limit: 1000,
};

describe('ResultGrid header context menu', () => {
  it('opens context menu on column header right-click and copies column name', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });

    render(ResultGrid, {
      props: {
        sessionId: '',
        tabId: 'tab-1',
        resultSet: SAMPLE_RS,
        originalSql: 'SELECT id, customer_name FROM customers;',
        durationMs: 12,
        fetchMs: 2,
      },
    });

    const header = screen.getByRole('columnheader', { name: /customer_name/i });
    await fireEvent.contextMenu(header, { clientX: 120, clientY: 80 });

    const copyColItem = await screen.findByRole('menuitem', { name: 'Copy Column Name' });
    await fireEvent.click(copyColItem);

    expect(writeText).toHaveBeenCalledWith('customer_name');
  });

  it('keeps cell right-click context menu working independently', async () => {
    render(ResultGrid, {
      props: {
        sessionId: '',
        tabId: 'tab-1',
        resultSet: SAMPLE_RS,
        originalSql: 'SELECT id, customer_name FROM customers;',
        durationMs: 12,
        fetchMs: 2,
      },
    });

    const cell = screen.getByRole('gridcell', { name: 'Alice' });
    await fireEvent.contextMenu(cell, { clientX: 140, clientY: 120 });

    expect(await screen.findByRole('menuitem', { name: 'Copy Cell' })).toBeInTheDocument();
  });
});
