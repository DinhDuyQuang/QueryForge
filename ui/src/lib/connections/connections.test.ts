import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';
import ConnectionDialog from './ConnectionDialog.svelte';
import { formatConnectionUri } from './uri';

afterEach(() => {
  cleanup();
});

describe('Connections module', () => {
  it('formats MySQL URI without any password', () => {
    const conn: ConnectionConfig = {
      id: 'c1',
      name: 'Prod',
      folder_id: null,
      method: 'tcp',
      mysql: {
        host: 'db.internal',
        port: 3307,
        username: 'admin',
        default_schema: 'app_db',
      },
      ssh: null,
      tls: { mode: 'preferred', ca_path: null, cert_path: null, key_path: null },
      row_limit: 1000,
      color_tag: null,
      password_mode: 'store',
      sort_order: 0n,
    };

    const uri = formatConnectionUri(conn);
    expect(uri).toBe('mysql://admin@db.internal:3307/app_db');
    expect(uri).not.toContain('pass');
  });

  it('renders ConnectionDialog and validates required Connection Name', async () => {
    render(ConnectionDialog, {
      props: {
        open: true,
        onClose: () => {},
      },
    });

    expect(screen.getByRole('dialog', { name: 'New Connection' })).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getByText('Required field is missing.')).toBeInTheDocument();
  });
});
