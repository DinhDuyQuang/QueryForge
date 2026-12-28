import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import QueryHistoryWorkspace from './QueryHistoryWorkspace.svelte';

const mocks = vi.hoisted(() => ({
  historyList: vi.fn(),
  historyFacets: vi.fn(),
  historyDelete: vi.fn(),
  historyClear: vi.fn(),
}));

vi.mock('../ipc/history', () => ({
  historyList: mocks.historyList,
  historyFacets: mocks.historyFacets,
  historyDelete: mocks.historyDelete,
  historyClear: mocks.historyClear,
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('QueryHistoryWorkspace (Req 6)', () => {
  it('renders offline history, filters by connection & schema, and copies SQL', async () => {
    mocks.historyFacets.mockResolvedValue({
      connections: ['Localhost', 'Staging'],
      schemas: ['shop', 'billing'],
    });
    mocks.historyList.mockResolvedValue([
      {
        id: 'h1',
        connection_id: 'c1',
        connection_name: 'Localhost',
        schema_name: 'shop',
        sql_text: 'SELECT * FROM orders LIMIT 10;',
        row_count: 10,
        duration_ms: 23,
        status: 'success',
        error_message: null,
        executed_at: '1700000001000',
      },
    ]);

    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });

    render(QueryHistoryWorkspace, {
      props: {
        canOpenInEditor: false,
      },
    });

    await screen.findByText('SELECT * FROM orders LIMIT 10;');
    expect(screen.getByRole('cell', { name: 'Localhost' })).toBeInTheDocument();
    expect(screen.getByText('23 ms')).toBeInTheDocument();

    const copyBtn = screen.getByRole('button', { name: 'Copy SQL' });
    await fireEvent.click(copyBtn);
    expect(writeText).toHaveBeenCalledWith('SELECT * FROM orders LIMIT 10;');

    const connSelect = screen.getByLabelText('Connection') as HTMLSelectElement;
    await fireEvent.change(connSelect, { target: { value: 'Localhost' } });

    await waitFor(() => {
      expect(mocks.historyList).toHaveBeenLastCalledWith({
        connection_name: 'Localhost',
        schema_name: null,
        search: null,
      });
    });
  });
});
