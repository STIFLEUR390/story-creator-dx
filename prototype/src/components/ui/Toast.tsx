import { useAppStore } from '../../store/useAppStore';
import { Icon } from './Icon';
import type { IconName } from './Icon';

const icons: Record<string, IconName> = { info: 'info', success: 'check', error: 'alert' };

export function ToastHost() {
  const toasts = useAppStore((s) => s.toasts);
  const dismiss = useAppStore((s) => s.dismissToast);
  if (!toasts.length) return null;
  return (
    <div className="fixed bottom-5 right-5 z-[100] flex w-[min(92vw,360px)] flex-col gap-2" role="status" aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className="animate-in flex items-start gap-3 rounded-lg border border-[var(--border)] bg-[var(--surface-2)] p-3 shadow-lg">
          <span className={toast.kind === 'error' ? 'text-[var(--danger)]' : toast.kind === 'success' ? 'text-[var(--ok)]' : 'text-[var(--accent)]'}>
            <Icon name={icons[toast.kind] ?? 'info'} />
          </span>
          <span className="flex-1 text-sm">{toast.message}</span>
          <button type="button" className="btn btn-ghost btn-sm btn-icon" aria-label="Fermer la notification" onClick={() => dismiss(toast.id)}><Icon name="x" /></button>
        </div>
      ))}
    </div>
  );
}
