import type { ReactNode } from 'react';

type Tone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger';

export function Chip({ children, tone = 'neutral', title, className = '' }: { children: ReactNode; tone?: Tone; title?: string; className?: string }) {
  const toneClass = tone === 'accent' ? 'chip-accent' : tone === 'ok' ? 'chip-ok' : tone === 'warn' ? 'chip-warn' : tone === 'danger' ? 'chip-danger' : '';
  return <span className={`chip ${toneClass} ${className}`} title={title}>{children}</span>;
}
