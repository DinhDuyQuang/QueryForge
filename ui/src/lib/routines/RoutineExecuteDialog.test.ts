import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import RoutineExecuteDialog from './RoutineExecuteDialog.svelte';

const mocks = vi.hoisted(() => ({
  routineGetMetadata: vi.fn(),
  routineExecute: vi.fn(),
}));

vi.mock('../ipc/routines', () => ({
  routineGetMetadata: mocks.routineGetMetadata,
  routineExecute: mocks.routineExecute,
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe('RoutineExecuteDialog (Req 2)', () => {
  it('keeps inputs empty with example in placeholder, uses 460px width, and executes successfully', async () => {
    mocks.routineGetMetadata.mockResolvedValue({
      schema: 'shop',
      name: 'sp_get_user',
      routine_type: 'PROCEDURE',
      comment: '',
      return_type: null,
      params: [
        {
          ordinal_position: 1,
          mode: 'IN',
          name: 'p_user_id',
          data_type: 'int',
          dtd_identifier: 'int',
          char_max_length: null,
          numeric_precision: 10n,
          numeric_scale: 0n,
          datetime_precision: null,
          enum_values: [],
          description_en: 'Input parameter (integer)',
          description_vi: 'Tham số đầu vào (số nguyên)',
          format_hint_en: 'int: -2147483648 .. 2147483647',
          format_hint_vi: 'Số nguyên: -2147483648 .. 2147483647',
          example: '42',
        },
      ],
    });

    mocks.routineExecute.mockResolvedValue({
      task_id: 't-1',
      tab_id: 'tab-1',
      statements: [],
      total_duration_ms: 15n,
      completed_count: 1,
      failed_count: 0,
      cancelled: false,
      in_transaction: false,
      active_schema: 'shop',
    });

    const onExecuted = vi.fn();
    const onClose = vi.fn();

    render(RoutineExecuteDialog, {
      props: {
        open: true,
        sessionId: 'sess-1',
        tabId: 'tab-1',
        schemaName: 'shop',
        routineName: 'sp_get_user',
        routineType: 'PROCEDURE',
        onExecuted,
        onClose,
      },
    });

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveStyle({ width: '460px' });

    const input = (await screen.findByPlaceholderText(/42/)) as HTMLInputElement;
    expect(input.value).toBe('');

    await fireEvent.input(input, { target: { value: '7' } });
    const execBtn = screen.getByRole('button', { name: 'Execute' });
    await fireEvent.click(execBtn);

    await waitFor(() => {
      expect(mocks.routineExecute).toHaveBeenCalledTimes(1);
      expect(onExecuted).toHaveBeenCalledTimes(1);
      expect(onClose).toHaveBeenCalledTimes(1);
    });
  });
});
