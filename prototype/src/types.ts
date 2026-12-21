export type PlatformId = 'tiktok' | 'youtube' | 'instagram' | 'facebook';
export type ProjectStatus = 'draft' | 'in_progress' | 'review' | 'done' | 'archived';
export type JobType = 'script' | 'images' | 'voice' | 'sound' | 'render' | 'export';
export type JobStatus = 'queued' | 'running' | 'done' | 'failed' | 'canceled';
export type SubtitleTemplate = 'base' | 'surlignage' | 'kinetique';
export type AnimationMode = 'kenburns' | 'xfade' | 'cut';

export interface Subtitle {
  id: string;
  startMs: number;
  endMs: number;
  text: string;
}

export interface Scene {
  id: string;
  order: number;
  text: string;
  durationSec: number;
  imageId?: string;
  prompt?: string;
  subtitles: Subtitle[];
}

export interface Episode {
  id: string;
  projectId: string;
  title: string;
  durationTarget: number;
  scenes: Scene[];
}

export interface BibleEntry {
  id: string;
  name: string;
  note: string;
}

export interface Bible {
  personnages: BibleEntry[];
  lieux: BibleEntry[];
  ton: string;
  epoque: string;
  palette: string;
  style: string;
}

export interface ProjectSettings {
  voice: string;
  style: string;
  subtitleTemplate: SubtitleTemplate;
  animations: AnimationMode[];
  music: string;
  width: number;
  height: number;
  fps: number;
  voiceMode: 'local' | 'cloud';
}

export interface Project {
  id: string;
  title: string;
  description: string;
  coverColor: string;
  platforms: PlatformId[];
  status: ProjectStatus;
  createdAt: number;
  updatedAt: number;
  bible: Bible;
  episodes: Episode[];
  settings: ProjectSettings;
}

export interface ImageAsset {
  id: string;
  projectId: string;
  sceneId?: string;
  url: string;
  favorite: boolean;
  createdAt: number;
  prompt?: string;
}

export interface VoiceLine {
  id: string;
  sceneId: string;
  projectId: string;
  text: string;
  audioBlobUrl: string;
  durationMs: number;
  status: 'queued' | 'ready' | 'failed';
}

export interface JobLog {
  at: number;
  level: 'info' | 'warn' | 'error';
  message: string;
}

export interface Job {
  id: string;
  projectId?: string;
  type: JobType;
  label: string;
  status: JobStatus;
  progress: number;
  logs: JobLog[];
  startedAt: number;
  finishedAt?: number;
}

export interface Setting {
  key: string;
  value: unknown;
}

export interface KeyringEntry {
  id: string;
  provider: string;
  label: string;
  value: string;
  updatedAt: number;
}

export interface LexiconEntry {
  id: string;
  projectId: string;
  from: string;
  to: string;
  ipa: string;
}

export interface ProviderProfile {
  id: string;
  name: string;
  baseUrl: string;
  model: string;
  keyId?: string;
  enabled: boolean;
}

export interface VoiceProfile {
  id: string;
  name: string;
  locale: string;
  kind: 'local' | 'cloud';
  hash: string;
  sizeMb: number;
}

export interface StylePreset {
  id: string;
  name: string;
  prompt: string;
  suffix: string;
}

export interface PlatformPreset {
  id: PlatformId;
  name: string;
  width: number;
  height: number;
  fps: number;
  bitrateMbps: number;
  maxDurationSec: number;
  safeZonePct: number;
}

export type LanguageCode = 'fr' | 'en';

export type ToastKind = 'info' | 'success' | 'error';

export interface ToastMessage {
  id: string;
  kind: ToastKind;
  message: string;
}

export interface WizardConfig {
  platforms: PlatformId[];
  durationTarget: number;
  stylePresetId: string;
  stylePrompt: string;
  animations: AnimationMode[];
  voiceMode: 'local' | 'cloud';
  subtitleTemplate: SubtitleTemplate;
  music: string;
  title: string;
}

export interface ScenePlan {
  sceneId: string;
  sceneOrder: number;
  imageId: string;
  imageUrl: string;
  durationSec: number;
  text: string;
}

export interface QaCheck {
  id: string;
  label: string;
  status: 'ok' | 'warn' | 'error';
  detail: string;
}
