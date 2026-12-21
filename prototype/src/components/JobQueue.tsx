import type { Job } from '../types';
import { useJobs } from '../hooks/useJobs';
import { Button } from './ui/Button';
import { Chip } from './ui/Chip';
import { Icon } from './ui/Icon';
import { ProgressBar } from './ui/Progress';
import { formatDuration } from '../lib/utils';

const statusTone = { queued: 'neutral', running: 'accent', done: 'ok', failed: 'danger', canceled: 'warn' } as const;
const statusText = { queued: 'En attente', running: 'En cours', done: 'Terminé', failed: 'Échec', canceled: 'Annulé' } as const;

export function JobQueue({ projectId, compact = false }: { projectId?: string; compact?: boolean }) {
  const { jobs, cancelJob, retryJob, clearFinished } = useJobs(projectId);
  if (!jobs.length) return <p className="muted text-sm">Aucun job pour le moment. Lancez une génération pour voir la file.</p>;
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-2">
        <span className="muted text-xs">{jobs.length} job(s)</span>
        <Button variant="ghost" small icon="trash" onClick={clearFinished}>Nettoyer</Button>
      </div>
      <ul className="flex flex-col gap-3">
        {jobs.map((job: Job) => (
          <li key={job.id} className="panel-flat">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex min-w-0 items-center gap-2">
                <Icon name={job.type === 'voice' ? 'mic' : job.type === 'images' ? 'image' : job.type === 'render' ? 'film' : 'sparkles'} className="text-[var(--accent)]" />
                <span className="truncate text-sm font-semibold">{job.label}</span>
                <Chip tone={statusTone[job.status]}>{statusText[job.status]}</Chip>
              </div>
              <div className="flex items-center gap-1">
                {job.status === 'running' && <Button variant="danger" small icon="stop" onClick={() => cancelJob(job.id)}>Annuler</Button>}
                {(job.status === 'canceled' || job.status === 'failed') && <Button small icon="refresh" onClick={() => retryJob(job.id)}>Reprendre</Button>}
              </div>
            </div>
            <div className="mt-2"><ProgressBar value={job.progress} label={`Progression ${job.label}`} /></div>
            <div className="mt-1 flex justify-between text-[11px] text-[var(--muted)]">
              <span>{job.progress}%</span>
              <span>{formatDuration((job.finishedAt ?? Date.now()) - job.startedAt)}</span>
            </div>
            {!compact && job.logs.length > 0 && (
              <details className="mt-2">
                <summary className="cursor-pointer text-xs text-[var(--muted)]">Logs ({job.logs.length})</summary>
                <pre className="mt-2 max-h-32 overflow-auto scroll-thin rounded bg-[var(--bg)] p-2 text-[11px] leading-relaxed">{job.logs.map((l) => `[${new Date(l.at).toLocaleTimeString('fr-FR')}] ${l.message}`).join('\n')}</pre>
              </details>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
