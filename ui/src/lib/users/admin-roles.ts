/**
 * MySQL Workbench Administrative Roles -> MySQL 8 Global Privileges mapping (`P9-T05`).
 *
 * Reference: MySQL Workbench "Users and Privileges -> Administrative Roles"
 * (https://dev.mysql.com/doc/workbench/en/wb-mysql-connections-navigator-management-users-and-privileges.html)
 * combined with MySQL 8.0/8.4 global static & dynamic privileges.
 */

import { SvelteSet } from 'svelte/reactivity';
import type { PasswordPolicyInfo } from '../ipc/bindings/PasswordPolicyInfo';

export interface AdminRoleDef {
  id: string;
  label: string;
  description: string;
  privileges: readonly string[];
}

export const ADMIN_ROLES: readonly AdminRoleDef[] = [
  {
    id: 'DBA',
    label: 'DBA',
    description: 'Full database administrator rights across all objects and server operations.',
    privileges: ['ALL PRIVILEGES'],
  },
  {
    id: 'MaintenanceAdmin',
    label: 'MaintenanceAdmin',
    description: 'Server maintenance, table/log flushing, replication and event management.',
    privileges: [
      'EVENT',
      'LOCK TABLES',
      'RELOAD',
      'REPLICATION CLIENT',
      'SHOW DATABASES',
      'SHUTDOWN',
      'SUPER',
    ],
  },
  {
    id: 'ProcessAdmin',
    label: 'ProcessAdmin',
    description: 'Inspect and terminate active server threads and processes.',
    privileges: ['PROCESS', 'SUPER', 'CONNECTION_ADMIN'],
  },
  {
    id: 'UserAdmin',
    label: 'UserAdmin',
    description: 'Create, alter, drop accounts and manage roles.',
    privileges: ['CREATE USER', 'RELOAD', 'ROLE_ADMIN'],
  },
  {
    id: 'SecurityAdmin',
    label: 'SecurityAdmin',
    description: 'Manage accounts, roles, privileges, and audit/security settings.',
    privileges: ['CREATE USER', 'RELOAD', 'SUPER', 'ROLE_ADMIN'],
  },
  {
    id: 'MonitorAdmin',
    label: 'MonitorAdmin',
    description: 'Read-only server monitoring and process/replication inspection.',
    privileges: ['PROCESS', 'REPLICATION CLIENT', 'SHOW DATABASES'],
  },
  {
    id: 'DBManager',
    label: 'DBManager',
    description: 'Full data & DDL privileges across all databases without user admin rights.',
    privileges: [
      'ALTER',
      'ALTER ROUTINE',
      'CREATE',
      'CREATE ROUTINE',
      'CREATE TEMPORARY TABLES',
      'CREATE VIEW',
      'DELETE',
      'DROP',
      'EVENT',
      'EXECUTE',
      'INDEX',
      'INSERT',
      'LOCK TABLES',
      'REFERENCES',
      'SELECT',
      'SHOW VIEW',
      'TRIGGER',
      'UPDATE',
    ],
  },
  {
    id: 'DBDesigner',
    label: 'DBDesigner',
    description: 'Create and alter schema objects, views, routines, and triggers.',
    privileges: [
      'ALTER',
      'ALTER ROUTINE',
      'CREATE',
      'CREATE ROUTINE',
      'CREATE VIEW',
      'DROP',
      'INDEX',
      'REFERENCES',
      'SHOW DATABASES',
      'SHOW VIEW',
      'TRIGGER',
    ],
  },
  {
    id: 'ReplicationAdmin',
    label: 'ReplicationAdmin',
    description: 'Manage replication sources, replicas, and binlog readers.',
    privileges: ['REPLICATION CLIENT', 'REPLICATION SLAVE', 'REPLICATION_SLAVE_ADMIN'],
  },
  {
    id: 'BackupAdmin',
    label: 'BackupAdmin',
    description: 'Perform consistent backups, flush tables, and read all data.',
    privileges: [
      'EVENT',
      'LOCK TABLES',
      'RELOAD',
      'SELECT',
      'SHOW DATABASES',
      'SHOW VIEW',
      'TRIGGER',
      'BACKUP_ADMIN',
    ],
  },
];

/**
 * Returns the list of matching role IDs whose privileges are all present in `selected`.
 * If `selected` is non-empty and does not match any role exactly (or matches no role),
 * callers can display "Custom".
 */
export function matchAdminRoles(
  selected: readonly string[],
  availablePrivileges?: readonly string[],
): { matched: string[]; isCustom: boolean } {
  const selSet = new SvelteSet(selected.map((p) => p.toUpperCase()));
  if (selSet.size === 0) {
    return { matched: [], isCustom: false };
  }

  const availSet = availablePrivileges
    ? new SvelteSet(availablePrivileges.map((p) => p.toUpperCase()))
    : null;

  const matched: string[] = [];
  const covered = new SvelteSet<string>();

  for (const role of ADMIN_ROLES) {
    const effective = role.privileges.filter((p) =>
      p === 'ALL PRIVILEGES' || !availSet ? true : availSet.has(p),
    );
    if (effective.length > 0 && effective.every((p) => selSet.has(p))) {
      matched.push(role.id);
      for (const p of effective) covered.add(p);
    }
  }

  const hasExtra = [...selSet].some((p) => !covered.has(p));
  const isCustom = matched.length === 0 || hasExtra;
  return { matched, isCustom };
}

export function toggleAdminRole(
  current: readonly string[],
  roleId: string,
  enable: boolean,
  availablePrivileges?: readonly string[],
): string[] {
  const role = ADMIN_ROLES.find((r) => r.id === roleId);
  if (!role) return [...current];

  const availSet = availablePrivileges
    ? new SvelteSet(availablePrivileges.map((p) => p.toUpperCase()))
    : null;
  const rolePrivs = role.privileges.filter((p) =>
    p === 'ALL PRIVILEGES' || !availSet ? true : availSet.has(p),
  );

  const next = new SvelteSet(current.map((p) => p.toUpperCase()));
  if (enable) {
    for (const p of rolePrivs) next.add(p);
  } else {
    for (const p of rolePrivs) next.delete(p);
  }
  return [...next].sort();
}

export interface PasswordStrengthResult {
  score: 0 | 1 | 2 | 3 | 4;
  labelKey: string;
  policyViolations: string[];
}

export function evaluatePasswordStrength(
  password: string,
  policy?: PasswordPolicyInfo | null,
): PasswordStrengthResult {
  const policyViolations: string[] = [];
  if (policy?.installed) {
    const minLen = policy.length ?? 8;
    if (password.length < minLen) {
      policyViolations.push(`min length ${minLen}`);
    }
    const upper = (password.match(/[A-Z]/g) ?? []).length;
    const lower = (password.match(/[a-z]/g) ?? []).length;
    const digits = (password.match(/[0-9]/g) ?? []).length;
    const special = (password.match(/[^A-Za-z0-9]/g) ?? []).length;
    if (policy.mixed_case_count && Math.min(upper, lower) < policy.mixed_case_count) {
      policyViolations.push(`mixed case >= ${policy.mixed_case_count}`);
    }
    if (policy.number_count && digits < policy.number_count) {
      policyViolations.push(`digits >= ${policy.number_count}`);
    }
    if (policy.special_char_count && special < policy.special_char_count) {
      policyViolations.push(`special chars >= ${policy.special_char_count}`);
    }
  }

  if (!password) {
    return { score: 0, labelKey: 'users.pwdEmpty', policyViolations };
  }
  let pts = 0;
  if (password.length >= 8) pts++;
  if (password.length >= 12) pts++;
  if (/[a-z]/.test(password) && /[A-Z]/.test(password)) pts++;
  if (/[0-9]/.test(password) && /[^A-Za-z0-9]/.test(password)) pts++;

  const score = Math.min(4, Math.max(1, pts)) as 1 | 2 | 3 | 4;
  const labelMap: Record<1 | 2 | 3 | 4, string> = {
    1: 'users.pwdWeak',
    2: 'users.pwdFair',
    3: 'users.pwdGood',
    4: 'users.pwdStrong',
  };
  return { score, labelKey: labelMap[score], policyViolations };
}

export const SCHEMA_OBJECT_PRIVS = [
  'SELECT',
  'INSERT',
  'UPDATE',
  'DELETE',
  'EXECUTE',
  'SHOW VIEW',
] as const;

export const SCHEMA_DDL_PRIVS = [
  'CREATE',
  'ALTER',
  'REFERENCES',
  'INDEX',
  'CREATE VIEW',
  'CREATE ROUTINE',
  'ALTER ROUTINE',
  'EVENT',
  'DROP',
  'TRIGGER',
] as const;

export const SCHEMA_OTHER_PRIVS = ['CREATE TEMPORARY TABLES', 'LOCK TABLES'] as const;

export const ALL_SCHEMA_PRIVS = [
  ...SCHEMA_OBJECT_PRIVS,
  ...SCHEMA_DDL_PRIVS,
  ...SCHEMA_OTHER_PRIVS,
] as const;
