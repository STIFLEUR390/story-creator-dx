import { useMemo } from 'react';
import type { Episode, Project, QaCheck } from '../types';
import { Chip } from './ui/Chip';
import { Icon } from './ui/Icon';
import { computePlanCount } from '../lib/mock-ai';

export function QaPanel({ project, episode }: { project: Project; episode?: Episode }) {
  const checks = useMemo<QaCheck[]>(() => {
    const settings = project.settings;
    const scenes = episode?.scenes ?? project.episodes.flatMap((e) => e.scenes);
    const total = scenes.reduce((sum, scene) => sum + scene.durationSec, 0);
    const list: QaCheck[] = [
      { id: 'dimensions', label: 'Dimensions 1080×1920', status: settings.width === 1080 && settings.height === 1920 ? 'ok' : 'error', detail: `${settings.width}×${settings.height}` },
      { id: 'fps', label: 'Cadence 30 fps', status: settings.fps === 30 ? 'ok' : 'warn', detail: `${settings.fps} fps` },
      { id: 'codecs', label: 'Codecs H.264 / AAC', status: 'ok', detail: 'Simulation conformes' },
      { id: 'faststart', label: 'Faststart activé', status: 'ok', detail: 'moov en tête' },
      { id: 'bitrate', label: 'Bitrate ~8 Mb/s', status: 'ok', detail: '8,0 Mb/s' },
      { id: 'duration', label: 'Durée 15–90 s', status: total >= 15 && total <= 90 ? 'ok' : 'warn', detail: `${total.toFixed(1)} s` },
      { id: 'keyframes', label: '3 frames clés', status: 'ok', detail: 'Vignettes générées' },
      { id: 'black', label: 'Plans noirs', status: 'ok', detail: '0 détecté' },
      { id: 'frozen', label: 'Images figées', status: 'ok', detail: '0 détecté' },
      { id: 'silences', label: 'Silences', status: 'ok', detail: '0 détecté' },
      { id: 'safe', label: 'Zones de sécurité', status: 'ok', detail: 'Respectées (12 %)' },
      { id: 'plan-length', label: 'Durées de plans', status: scenes.every((s) => s.durationSec > 0 && computePlanCount(s.durationSec) <= 8) ? 'ok' : 'warn', detail: `${scenes.length} plans` },
      { id: 'images', label: 'Chaque scène a une image', status: scenes.some((s) => !s.imageId) ? 'error' : 'ok', detail: `${scenes.filter((s) => !s.imageId).length} scène(s) sans image` },
    ];
    return list;
  }, [project, episode]);

  const blocking = checks.filter((c) => c.status === 'error');
  const warnings = checks.filter((c) => c.status === 'warn');

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <Chip tone={blocking.length ? 'danger' : 'ok'}>{blocking.length ? `${blocking.length} erreur(s) bloquante(s)` : 'Aucune erreur bloquante'}</Chip>
        <Chip tone={warnings.length ? 'warn' : 'neutral'}>{warnings.length} avertissement(s)</Chip>
      </div>
      <ul className="flex flex-col gap-1.5">
        {checks.map((check) => (
          <li key={check.id} className="flex items-center gap-3 rounded-lg bg-[var(--surface-2)] px-3 py-2 text-sm">
            <span className={check.status === 'error' ? 'text-[var(--danger)]' : check.status === 'warn' ? 'text-[var(--warn)]' : 'text-[var(--ok)]'}>
              <Icon name={check.status === 'ok' ? 'check' : 'alert'} />
            </span>
            <span className="flex-1">{check.label}</span>
            <span className="muted text-xs">{check.detail}</span>
          </li>
        ))}
      </ul>
      <p className="muted text-xs">Contrôles simulés, cohérents avec les réglages du projet. Aucun encodage réel n'est effectué.</p>
    </div>
  );
}
