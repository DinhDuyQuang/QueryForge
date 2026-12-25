import { invokeCommand } from './client';
import type { CurrentUserCapabilities } from './bindings/CurrentUserCapabilities';
import type { ServerPrivilegeInfo } from './bindings/ServerPrivilegeInfo';
import type { UserAccountDetail } from './bindings/UserAccountDetail';
import type { UserAccountDraft } from './bindings/UserAccountDraft';
import type { UserAccountSummary } from './bindings/UserAccountSummary';
import type { UserApplyReport } from './bindings/UserApplyReport';
import type { UserQuickAction } from './bindings/UserQuickAction';
import type { UserSqlPlan } from './bindings/UserSqlPlan';

export function usersGetCapabilities(sessionId: string): Promise<CurrentUserCapabilities> {
  return invokeCommand<CurrentUserCapabilities>('users_get_capabilities', { sessionId });
}

export function usersListPrivileges(sessionId: string): Promise<ServerPrivilegeInfo[]> {
  return invokeCommand<ServerPrivilegeInfo[]>('users_list_privileges', { sessionId });
}

export function usersListAccounts(sessionId: string): Promise<UserAccountSummary[]> {
  return invokeCommand<UserAccountSummary[]>('users_list_accounts', { sessionId });
}

export function usersGetDetail(
  sessionId: string,
  user: string,
  host: string,
): Promise<UserAccountDetail> {
  return invokeCommand<UserAccountDetail>('users_get_detail', { sessionId, user, host });
}

export function usersPreviewChanges(
  sessionId: string,
  draft: UserAccountDraft,
): Promise<UserSqlPlan> {
  return invokeCommand<UserSqlPlan>('users_preview_changes', { sessionId, draft });
}

export function usersApplyChanges(
  sessionId: string,
  draft: UserAccountDraft,
): Promise<UserApplyReport> {
  return invokeCommand<UserApplyReport>('users_apply_changes', { sessionId, draft });
}

export function usersPreviewQuickAction(action: UserQuickAction): Promise<UserSqlPlan> {
  return invokeCommand<UserSqlPlan>('users_preview_quick_action', { action });
}

export function usersQuickAction(
  sessionId: string,
  action: UserQuickAction,
): Promise<UserApplyReport> {
  return invokeCommand<UserApplyReport>('users_quick_action', { sessionId, action });
}
