import { describe, expect, it } from 'vitest';
import {
  ADMIN_ROLES,
  evaluatePasswordStrength,
  matchAdminRoles,
  toggleAdminRole,
} from './admin-roles';

describe('Users & Privileges role mapping & password strength', () => {
  it('matches DBA and UserAdmin roles and detects Custom when modified', () => {
    const dba = matchAdminRoles(['ALL PRIVILEGES']);
    expect(dba.matched).toContain('DBA');
    expect(dba.isCustom).toBe(false);

    const userAdmin = matchAdminRoles(['CREATE USER', 'RELOAD', 'ROLE_ADMIN']);
    expect(userAdmin.matched).toContain('UserAdmin');
    expect(userAdmin.isCustom).toBe(false);

    const custom = matchAdminRoles(['SELECT', 'PROCESS']);
    expect(custom.matched).toEqual([]);
    expect(custom.isCustom).toBe(true);
  });

  it('toggles administrative roles cleanly', () => {
    const added = toggleAdminRole([], 'MonitorAdmin', true);
    expect(added).toEqual(['PROCESS', 'REPLICATION CLIENT', 'SHOW DATABASES']);

    const removed = toggleAdminRole(added, 'MonitorAdmin', false);
    expect(removed).toEqual([]);
    expect(ADMIN_ROLES.length).toBeGreaterThanOrEqual(10);
  });

  it('evaluates password strength and validate_password policy constraints', () => {
    expect(evaluatePasswordStrength('').score).toBe(0);
    expect(evaluatePasswordStrength('abc').score).toBe(1);
    expect(evaluatePasswordStrength('StrongPass123!').score).toBe(4);

    const policyRes = evaluatePasswordStrength('weak', {
      installed: true,
      policy: 'MEDIUM',
      length: 8,
      mixed_case_count: 1,
      number_count: 1,
      special_char_count: 1,
    });
    expect(policyRes.policyViolations.length).toBeGreaterThanOrEqual(3);
  });
});
