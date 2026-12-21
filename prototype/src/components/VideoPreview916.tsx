import { useEffect, useState } from 'react';
import type { ScenePlan, SubtitleTemplate } from '../types';
import { Button } from './ui/Button';
import { Icon } from './ui/Icon';
import { SubtitleOverlay } from './SubtitleOverlay';
import { formatDuration } from '../lib/utils';

interface VideoPreviewProps {
  plans: ScenePlan[];
  template?: SubtitleTemplate;
  animation?: string;
  showSafeZone?: boolean;
  className?: string;
}

export function VideoPreview916({ plans, template = 'base', animation = 'kenburns', showSafeZone = false, className = '' }: VideoPreviewProps) {
  const [playing, setPlaying] = useState(false);
  const [index, setIndex] = useState(0);
  const [elapsed, setElapsed] = useState(0);

  useEffect(() => { if (index >= plans.length) setIndex(0); }, [index, plans.length]);

  useEffect(() => {
    if (!playing || plans.length === 0) return;
    const duration = Math.max(1200, Math.min(6000, (plans[index]?.durationSec ?? 3.6) * 1000));
    const tick = window.setInterval(() => setElapsed((e) => e + 100), 100);
    const next = window.setTimeout(() => { setIndex((i) => (i + 1) % plans.length); setElapsed(0); }, duration);
    return () => { window.clearInterval(tick); window.clearTimeout(next); };
  }, [playing, index, plans]);

  const plan = plans[index];
  const duration = Math.max(1.2, Math.min(6, plan?.durationSec ?? 3.6));
  const totalMs = plans.reduce((sum, p) => sum + Math.max(1200, Math.min(6000, p.durationSec * 1000)), 0);
  const beforeMs = plans.slice(0, index).reduce((sum, p) => sum + Math.max(1200, Math.min(6000, p.durationSec * 1000)), 0);

  return (
    <div className={`flex flex-col gap-2 ${className}`}>
      <div
        className="relative mx-auto aspect-[9/16] w-full max-w-[360px] overflow-hidden rounded-xl border border-[var(--border)] bg-[#05090c]"
        role="img"
        aria-label={`Aperçu vidéo 9:16, plan ${index + 1} sur ${plans.length}`}
        tabIndex={0}
        onKeyDown={(event) => {
          if (event.key === ' ' || event.key === 'Enter') { event.preventDefault(); setPlaying((p) => !p); }
          if (event.key === 'ArrowRight') setIndex((i) => (i + 1) % Math.max(1, plans.length));
          if (event.key === 'ArrowLeft') setIndex((i) => (i - 1 + plans.length) % Math.max(1, plans.length));
        }}
      >
        {plan?.imageUrl ? (
          <img
            key={`${plan.sceneId}-${index}`}
            src={plan.imageUrl}
            alt={`Plan ${index + 1}`}
            className={`h-full w-full object-cover ${playing && animation === 'kenburns' ? 'animate-[kenburns_4s_ease-out_both]' : ''}`}
            style={{ animationDuration: `${duration}s` }}
          />
        ) : (
          <div className="grid h-full place-items-center text-sm text-[var(--muted)]">Aucun plan disponible</div>
        )}
        {showSafeZone && <div className="pointer-events-none absolute inset-[12%] border border-dashed border-white/40" aria-hidden="true" />}
        <SubtitleOverlay text={plan?.text ?? ''} template={template} />
        <div className="absolute left-3 top-3 rounded bg-black/55 px-2 py-1 text-[11px] font-semibold text-white">
          {String(index + 1).padStart(2, '0')} / {String(plans.length).padStart(2, '0')}
        </div>
      </div>
      <style>{'@keyframes kenburns { from { transform: scale(1); } to { transform: scale(1.09) translate(-1%, -1%); } }'}</style>
      <div className="flex items-center gap-2">
        <Button variant="primary" small icon={playing ? 'pause' : 'play'} onClick={() => setPlaying((p) => !p)}>{playing ? 'Pause' : 'Lecture'}</Button>
        <Button small icon="left" aria-label="Plan précédent" onClick={() => setIndex((i) => (i - 1 + plans.length) % Math.max(1, plans.length))} />
        <Button small icon="right" aria-label="Plan suivant" onClick={() => setIndex((i) => (i + 1) % Math.max(1, plans.length))} />
        <span className="muted ml-auto text-xs">{formatDuration(beforeMs + elapsed)} / {formatDuration(totalMs)}</span>
      </div>
    </div>
  );
}
