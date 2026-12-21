import type { Job, JobLog, JobType } from '../types';
import { hashString } from './mock-ai';
import { redact } from './redaction';
import { uid } from './utils';

const LOG_MESSAGES: Record<JobType, string[]> = {
  script: ['Analyse du récit source', 'Détection des phrases', 'Découpage en scènes', 'Rédaction des prompts', 'Scénario prêt'],
  images: ['Préparation des prompts', 'Génération des vignettes', 'Mise en cache des images', 'Contrôle des formats', 'Storyboard prêt'],
  voice: ['Chargement de la voix locale', 'Synthèse des lignes', 'Calcul des durées', 'Écriture des pistes audio', 'Narration prête'],
  sound: ['Normalisation loudnorm -16 LUFS', 'Ducking de la musique', 'Mixage de la bande son', 'Bande son prête'],
  render: ['Assemblage des plans 1080x1920', 'Application des transitions', 'Overlay des sous-titres', 'Vérification faststart', 'Rendu prêt'],
  export: ['Collecte des ressources', 'Écriture du manifeste', 'Génération de l’aperçu HTML', 'Export terminé'],
};

export function createJob(type: JobType, projectId?: string, label?: string): Job {
  return {
    id: uid('job'),
    projectId,
    type,
    label: label ?? type.toUpperCase(),
    status: 'queued',
    progress: 0,
    logs: [],
    startedAt: Date.now(),
  };
}

export function jobDurationMs(type: JobType): number {
  return 2000 + (hashString(type) % 3000);
}

export interface JobHooks {
  onProgress: (progress: number) => void;
  onLog: (log: JobLog) => void;
  onFinish: (status: 'done' | 'canceled') => void;
}

export interface JobHandle {
  abort: () => void;
}

/** File de jobs simulée : progression par intervalle, annulation effective via AbortController. */
export function runJob(job: Job, hooks: JobHooks): JobHandle {
  const controller = new AbortController();
  const duration = jobDurationMs(job.type);
  const start = Date.now();
  const messages = LOG_MESSAGES[job.type];
  let lastMilestone = -1;
  let finished = false;

  const finish = (status: 'done' | 'canceled'): void => {
    if (finished) return;
    finished = true;
    window.clearInterval(timer);
    hooks.onFinish(status);
  };

  const timer = window.setInterval(() => {
    if (controller.signal.aborted) {
      finish('canceled');
      return;
    }
    const progress = Math.min(100, Math.round(((Date.now() - start) / duration) * 100));
    hooks.onProgress(progress);
    const milestone = Math.min(messages.length - 1, Math.floor((progress / 100) * messages.length));
    if (milestone > lastMilestone) {
      lastMilestone = milestone;
      hooks.onLog({ at: Date.now(), level: 'info', message: redact(messages[milestone] ?? '') });
    }
    if (progress >= 100) finish('done');
  }, 120);

  controller.signal.addEventListener('abort', () => finish('canceled'), { once: true });
  return { abort: () => controller.abort() };
}
