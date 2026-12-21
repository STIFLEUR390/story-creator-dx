import Dexie, { type Table } from 'dexie';
import type { ImageAsset, Job, KeyringEntry, LexiconEntry, Project, Setting, VoiceLine } from '../types';

class StoryCreatorDB extends Dexie {
  projects!: Table<Project, string>;
  images!: Table<ImageAsset, string>;
  voices!: Table<VoiceLine, string>;
  jobs!: Table<Job, string>;
  settings!: Table<Setting, string>;
  keyring!: Table<KeyringEntry, string>;
  lexicons!: Table<LexiconEntry, string>;

  constructor() {
    super('story-creator');
    this.version(1).stores({
      projects: 'id, status, updatedAt',
      images: 'id, projectId, sceneId',
      voices: 'id, projectId, sceneId',
      jobs: 'id, status, projectId',
      settings: 'key',
      keyring: 'id, provider',
      lexicons: 'id, projectId',
    });
  }
}

export const db = new StoryCreatorDB();

export interface Snapshot {
  projects: Project[];
  images: ImageAsset[];
  voices: VoiceLine[];
  jobs: Job[];
  settings: Record<string, unknown>;
  lexicons: LexiconEntry[];
}

export async function loadSnapshot(): Promise<Snapshot> {
  const [projects, images, voices, jobs, settingRows, lexicons] = await Promise.all([
    db.projects.toArray(),
    db.images.toArray(),
    db.voices.toArray(),
    db.jobs.toArray(),
    db.settings.toArray(),
    db.lexicons.toArray(),
  ]);
  const settings: Record<string, unknown> = {};
  for (const row of settingRows) settings[row.key] = row.value;
  return { projects, images, voices, jobs, settings, lexicons };
}

export const putProject = (project: Project): Promise<string> => db.projects.put(project);
export const putImage = (image: ImageAsset): Promise<string> => db.images.put(image);
export const putVoice = (voice: VoiceLine): Promise<string> => db.voices.put(voice);
export const putJob = (job: Job): Promise<string> => db.jobs.put(job);
export const putLexicon = (entry: LexiconEntry): Promise<string> => db.lexicons.put(entry);

export const removeImage = (id: string): Promise<void> => db.images.delete(id);
export const removeJob = (id: string): Promise<void> => db.jobs.delete(id);
export const removeLexicon = (id: string): Promise<void> => db.lexicons.delete(id);

export async function removeProjectCascade(id: string): Promise<void> {
  await Promise.all([
    db.projects.delete(id),
    db.images.where('projectId').equals(id).delete(),
    db.voices.where('projectId').equals(id).delete(),
    db.jobs.where('projectId').equals(id).delete(),
    db.lexicons.where('projectId').equals(id).delete(),
  ]);
}

export async function setSetting(key: string, value: unknown): Promise<void> {
  await db.settings.put({ key, value });
}

export async function keyringSet(entry: KeyringEntry): Promise<void> {
  await db.keyring.put(entry);
}

export async function keyringGet(id: string): Promise<string | null> {
  const row = await db.keyring.get(id);
  return row?.value ?? null;
}

export async function keyringRemove(id: string): Promise<void> {
  await db.keyring.delete(id);
}

export async function keyringList(): Promise<KeyringEntry[]> {
  return db.keyring.toArray();
}
