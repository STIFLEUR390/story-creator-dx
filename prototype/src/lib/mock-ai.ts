import type { Episode, Scene, Subtitle, SubtitleTemplate } from '../types';
import { uid } from './utils';

export const WORDS_PER_SECOND = 2.5;
export const SCENE_TARGET_SEC = 3.6;

const EPISODE_TITLES = [
  'La rencontre', 'Le piège', 'La ruse', 'Le retournement', 'La leçon', 'Les lendemains', 'Un autre regard', 'Le dénouement',
];

export function hashString(input: string): number {
  let hash = 2166136261;
  for (let i = 0; i < input.length; i += 1) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

export function wordCount(text: string): number {
  const found = text.trim().match(/[\p{L}\p{N}'’-]+/gu);
  return found ? found.length : 0;
}

export function estimateSpeechMs(text: string): number {
  return Math.round((wordCount(text) / WORDS_PER_SECOND) * 1000);
}

export function splitSentences(text: string): string[] {
  const normalized = text.replace(/\s+/g, ' ').trim();
  if (!normalized) return [];
  const parts = normalized.split(/(?<=[.!?…])\s+/u).map((p) => p.trim()).filter(Boolean);
  if (parts.length > 1) return parts;
  const words = normalized.split(' ');
  const chunks: string[] = [];
  for (let i = 0; i < words.length; i += 12) chunks.push(words.slice(i, i + 12).join(' '));
  return chunks;
}

/** Nombre de plans (images) nécessaires pour couvrir une scène. */
export function computePlanCount(durationSec: number): number {
  if (!Number.isFinite(durationSec) || durationSec <= 0) return 1;
  return Math.max(1, Math.ceil(durationSec / SCENE_TARGET_SEC));
}

/** Durée d'un plan après répartition de la scène sur ses plans. */
export function planDurationSec(durationSec: number): number {
  return durationSec / computePlanCount(durationSec);
}

function buildSubtitles(text: string, durationSec: number, template: SubtitleTemplate): Subtitle[] {
  const words = text.split(' ').filter(Boolean);
  if (!words.length) return [];
  const groupSize = template === 'kinetique' ? 3 : template === 'surlignage' ? 7 : 9;
  const groups: string[] = [];
  for (let i = 0; i < words.length; i += groupSize) groups.push(words.slice(i, i + groupSize).join(' '));
  const step = (durationSec * 1000) / groups.length;
  return groups.map((chunk, index) => ({
    id: `sub_${hashString(`${template}|${text}`)}_${index}`,
    startMs: Math.round(index * step),
    endMs: Math.round((index + 1) * step),
    text: chunk,
  }));
}

export interface GeneratedScene {
  text: string;
  durationSec: number;
  prompt: string;
  subtitles: Subtitle[];
}

export interface GeneratedEpisode {
  title: string;
  scenes: GeneratedScene[];
}

export function generateScript(
  source: string,
  options: { stylePrompt: string; styleSuffix: string; subtitleTemplate: SubtitleTemplate; maxScenesPerEpisode?: number },
): GeneratedEpisode[] {
  const sentences = splitSentences(source);
  if (!sentences.length) return [];
  const seed = hashString(source);
  const maxScenes = options.maxScenesPerEpisode ?? 5;

  const chunks: string[] = [];
  let current = '';
  let currentMs = 0;
  for (const sentence of sentences) {
    const sentenceMs = estimateSpeechMs(sentence);
    if (current && currentMs + sentenceMs > SCENE_TARGET_SEC * 1000 * 1.6) {
      chunks.push(current);
      current = '';
      currentMs = 0;
    }
    current = current ? `${current} ${sentence}` : sentence;
    currentMs += sentenceMs;
  }
  if (current) chunks.push(current);

  const scenes: GeneratedScene[] = chunks.map((text, index) => {
    const durationSec = Math.max(3, Math.min(18, Math.round(estimateSpeechMs(text) / 1000)));
    const motif = text.split(' ').filter(Boolean).slice(0, 7).join(' ');
    const prompt = `${options.stylePrompt} — plan ${index + 1} : ${motif}. ${options.styleSuffix}`;
    return {
      text,
      durationSec,
      prompt,
      subtitles: buildSubtitles(text, durationSec, options.subtitleTemplate),
    };
  });

  const episodes: GeneratedEpisode[] = [];
  for (let i = 0; i < scenes.length; i += maxScenes) {
    const slice = scenes.slice(i, i + maxScenes);
    episodes.push({
      title: `Épisode ${episodes.length + 1} — ${EPISODE_TITLES[(seed + episodes.length) % EPISODE_TITLES.length]}`,
      scenes: slice,
    });
  }
  return episodes;
}

export function makeScene(text: string, order: number, durationSec: number, prompt: string, template: SubtitleTemplate): Scene {
  return {
    id: uid('scene'),
    order,
    text,
    durationSec,
    prompt,
    subtitles: buildSubtitles(text, durationSec, template),
  };
}

export function applyLexicon(text: string, entries: { from: string; to: string }[]): string {
  return entries.reduce((acc, entry) => {
    if (!entry.from) return acc;
    return acc.replace(new RegExp(entry.from.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi'), entry.to);
  }, text);
}
