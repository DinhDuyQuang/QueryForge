export type ToastKind = 'info' | 'success' | 'warning' | 'error';

export interface ToastItem {
  id: string;
  kind: ToastKind;
  message: string;
}

let toasts = $state<ToastItem[]>([]);

export function getToasts(): readonly ToastItem[] {
  return toasts;
}

export function pushToast(message: string, kind: ToastKind = 'info', durationMs = 4000): string {
  const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
  toasts = [...toasts, { id, kind, message }];
  if (durationMs > 0) {
    setTimeout(() => dismissToast(id), durationMs);
  }
  return id;
}

export function dismissToast(id: string): void {
  toasts = toasts.filter((t) => t.id !== id);
}
