import type { ConnectionConfig } from '../ipc/bindings/ConnectionConfig';

/**
 * Formats a connection as a MySQL URI without any password or secret.
 */
export function formatConnectionUri(conn: ConnectionConfig): string {
  const user = encodeURIComponent(conn.mysql.username || 'root');
  const host = conn.mysql.host.includes(':') ? `[${conn.mysql.host}]` : conn.mysql.host;
  const schema = conn.mysql.default_schema
    ? `/${encodeURIComponent(conn.mysql.default_schema)}`
    : '';
  return `mysql://${user}@${host}:${conn.mysql.port}${schema}`;
}
