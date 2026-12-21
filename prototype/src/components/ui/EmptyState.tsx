import type { ReactNode } from 'react';
import { Icon, type IconName } from './Icon';

export function EmptyState({ icon = 'folder', title, description, action }: { icon?: IconName; title: string; description: string; action?: ReactNode }) {
  return (
    <div className="grid min-h-[320px] place-items-center rounded-xl border border-dashed border-[var(--border)] bg-[var(--surface-2)] p-8 text-center">
      <div className="max-w-md">
        <div className="mx-auto mb-4 grid h-14 w-14 place-items-center rounded-xl bg-[var(--surface-3)] text-[var(--accent)] text-2xl"><Icon name={icon} /></div>
        <h3 className="mb-2">{title}</h3>
        <p className="muted text-sm">{description}</p>
        {action && <div className="mt-5 flex justify-center">{action}</div>}
      </div>
    </div>
  );
}
