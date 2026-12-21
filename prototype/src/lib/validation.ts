import type { PlatformId, Project, Scene } from '../types';

export class ValidationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'ValidationError';
  }
}

export function assertId(value: unknown, label = 'identifiant'): string {
  if (typeof value !== 'string' || !/^[A-Za-z0-9_-]{3,80}$/.test(value)) {
    throw new ValidationError(`${label} invalide`);
  }
  return value;
}

export function assertText(value: unknown, label: string, max = 20_000): string {
  if (typeof value !== 'string') throw new ValidationError(`${label} requis`);
  const text = value.trim();
  if (!text) throw new ValidationError(`${label} vide`);
  if (text.length > max) throw new ValidationError(`${label} trop long (max ${max} caractères)`);
  return text;
}

export function assertDuration(value: number, label = 'durée'): number {
  if (!Number.isFinite(value) || value < 0.5 || value > 600) {
    throw new ValidationError(`${label} invalide (0,5 à 600 s attendu)`);
  }
  return value;
}

export function assertDataUrl(value: unknown): string {
  if (typeof value !== 'string' || !/^(data:(image|audio)\/[a-z0-9.+-]+;base64,|blob:)/i.test(value)) {
    throw new ValidationError('Média invalide (dataURL ou blob attendu)');
  }
  if (value.length > 12_000_000) throw new ValidationError('Média trop volumineux (max 12 Mo)');
  return value;
}

export function validateImportedProject(raw: unknown): Project {
  if (!raw || typeof raw !== 'object') throw new ValidationError('Fichier projet invalide');
  const p = raw as Partial<Project>;
  assertId(p.id, 'id du projet');
  assertText(p.title, 'titre', 200);
  if (!Array.isArray(p.episodes)) throw new ValidationError('Épisodes manquants');
  for (const ep of p.episodes) {
    assertId(ep.id, 'id de l’épisode');
    if (!Array.isArray(ep.scenes)) throw new ValidationError('Scènes manquantes');
    for (const scene of ep.scenes as Scene[]) {
      assertId(scene.id, 'id de la scène');
      assertDuration(scene.durationSec);
      assertText(scene.text, 'texte de scène', 4000);
    }
  }
  const platforms = Array.isArray(p.platforms) ? p.platforms : [];
  const allowed: PlatformId[] = ['tiktok', 'youtube', 'instagram', 'facebook'];
  if (platforms.some((x) => !allowed.includes(x))) throw new ValidationError('Plateforme inconnue');
  return raw as Project;
}
