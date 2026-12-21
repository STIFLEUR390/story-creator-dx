import { create } from 'zustand';
import { persist } from 'zustand/middleware';
import type {
  ImageAsset, Job, JobLog, JobType, LanguageCode, LexiconEntry, Project, ProjectStatus, Scene, ToastKind, ToastMessage, VoiceLine,
} from '../types';
import { ensureDemoData } from '../lib/seed';
import { loadSnapshot, putImage, putJob, putLexicon, putProject, putVoice, removeImage, removeJob, removeLexicon, removeProjectCascade, setSetting } from '../lib/db';
import { createJob, runJob, type JobHandle } from '../lib/jobs';
import { generateImageDataUrl } from '../lib/mock-images';
import { estimateSpeechMs } from '../lib/mock-ai';
import { createMockAudioDataUrl } from '../lib/mock-voice';
import { redact } from '../lib/redaction';
import { uid } from '../lib/utils';

type Theme = 'dark' | 'light' | 'system';

interface AppState {
  hydrated: boolean;
  projects: Project[];
  images: ImageAsset[];
  voices: VoiceLine[];
  jobs: Job[];
  lexicons: LexiconEntry[];
  settings: Record<string, unknown>;
  currentProjectId: string | null;
  currentEpisodeId: string | null;
  toasts: ToastMessage[];
  theme: Theme;
  lang: LanguageCode;
  animationsEnabled: boolean;
  notificationsEnabled: boolean;

  hydrate: () => Promise<void>;
  notify: (kind: ToastKind, message: string) => void;
  dismissToast: (id: string) => void;

  createProject: (input: Partial<Project> & { title: string }) => Project;
  updateProject: (id: string, patch: Partial<Project>) => void;
  deleteProject: (id: string) => void;
  duplicateProject: (id: string) => Project | null;
  setCurrentProject: (id: string | null) => void;
  setCurrentEpisode: (id: string | null) => void;

  addImage: (image: ImageAsset) => void;
  deleteImage: (id: string) => void;
  updateImage: (id: string, patch: Partial<ImageAsset>) => void;
  toggleFavorite: (id: string) => void;
  regenerateSceneImage: (projectId: string, sceneId: string) => void;
  generateImagesForEpisode: (projectId: string, episodeId: string) => void;
  generateVoicesForEpisode: (projectId: string, episodeId: string) => void;
  regenerateVoice: (sceneId: string) => void;

  updateScene: (projectId: string, episodeId: string, sceneId: string, patch: Partial<Scene>) => void;
  addScene: (projectId: string, episodeId: string, text?: string) => void;
  deleteScene: (projectId: string, episodeId: string, sceneId: string) => void;
  moveScene: (projectId: string, episodeId: string, sceneId: string, direction: -1 | 1) => void;
  reorderScene: (projectId: string, episodeId: string, sceneId: string, toIndex: number) => void;
  renameEpisode: (projectId: string, episodeId: string, title: string) => void;

  addJob: (job: Job) => void;
  patchJob: (id: string, patch: Partial<Job>) => void;
  appendJobLog: (id: string, log: JobLog) => void;
  startJob: (job: Job) => void;
  deleteJob: (id: string) => void;
  cancelJob: (id: string) => void;
  retryJob: (id: string) => void;
  runPipeline: (projectId: string, episodeId: string) => void;

  addLexicon: (entry: LexiconEntry) => void;
  deleteLexicon: (id: string) => void;
  importLexicon: (projectId: string, entries: LexiconEntry[]) => void;

  updateSetting: (key: string, value: unknown) => void;
}

const jobHandles = new Map<string, JobHandle>();

function defaultProject(input: Partial<Project> & { title: string }): Project {
  const now = Date.now();
  return {
    id: uid('project'),
    title: input.title,
    description: input.description ?? '',
    coverColor: input.coverColor ?? '#4b8f8c',
    platforms: input.platforms ?? ['tiktok'],
    status: input.status ?? 'draft',
    createdAt: now,
    updatedAt: now,
    bible: input.bible ?? { personnages: [], lieux: [], ton: '', epoque: '', palette: '', style: '' },
    episodes: input.episodes ?? [],
    settings: input.settings ?? {
      voice: 'Kokoro FR — Siwis', style: 'Peinture africaine cinématographique', subtitleTemplate: 'surlignage',
      animations: ['kenburns'], music: 'Nappe synthétique douce', width: 1080, height: 1920, fps: 30, voiceMode: 'local',
    },
  };
}

export const useAppStore = create<AppState>()(
  persist(
    (set, get) => ({
      hydrated: false,
      projects: [],
      images: [],
      voices: [],
      jobs: [],
      lexicons: [],
      settings: {},
      currentProjectId: null,
      currentEpisodeId: null,
      toasts: [],
      theme: 'dark',
      lang: 'fr',
      animationsEnabled: true,
      notificationsEnabled: false,

      hydrate: async () => {
        await ensureDemoData();
        const snapshot = await loadSnapshot();
        const jobs = snapshot.jobs.map((job) =>
          job.status === 'running'
            ? { ...job, status: 'canceled' as const, finishedAt: Date.now(), logs: [...job.logs, { at: Date.now(), level: 'warn' as const, message: 'Job interrompu au rechargement' }] }
            : job,
        );
        await Promise.all(jobs.map(putJob));
        set({
          hydrated: true,
          projects: snapshot.projects,
          images: snapshot.images,
          voices: snapshot.voices,
          jobs,
          lexicons: snapshot.lexicons,
          settings: snapshot.settings,
          theme: typeof snapshot.settings.theme === 'string' ? (snapshot.settings.theme as Theme) : get().theme,
          lang: snapshot.settings.lang === 'en' ? 'en' : 'fr',
          animationsEnabled: snapshot.settings.animationsEnabled !== false,
          notificationsEnabled: snapshot.settings.notificationsEnabled === true,
          currentProjectId: get().currentProjectId ?? snapshot.projects[0]?.id ?? null,
          currentEpisodeId: get().currentEpisodeId ?? snapshot.projects[0]?.episodes[0]?.id ?? null,
        });
      },

      notify: (kind, message) => {
        const toast: ToastMessage = { id: uid('toast'), kind, message: redact(message) };
        set((s) => ({ toasts: [...s.toasts, toast] }));
        window.setTimeout(() => get().dismissToast(toast.id), 4200);
      },
      dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

      createProject: (input) => {
        const project = { ...defaultProject(input), id: input.id && /^[A-Za-z0-9_-]{3,80}$/.test(input.id) ? input.id : uid('project') };
        void putProject(project);
        set((s) => ({ projects: [project, ...s.projects], currentProjectId: project.id, currentEpisodeId: project.episodes[0]?.id ?? null }));
        get().notify('success', `Projet « ${project.title} » créé`);
        return project;
      },
      updateProject: (id, patch) => {
        const current = get().projects.find((p) => p.id === id);
        if (!current) return;
        const next = { ...current, ...patch, updatedAt: Date.now() };
        void putProject(next);
        set((s) => ({ projects: s.projects.map((p) => (p.id === id ? next : p)) }));
      },
      deleteProject: (id) => {
        void removeProjectCascade(id);
        set((s) => ({
          projects: s.projects.filter((p) => p.id !== id),
          images: s.images.filter((i) => i.projectId !== id),
          voices: s.voices.filter((v) => v.projectId !== id),
          jobs: s.jobs.filter((j) => j.projectId !== id),
          lexicons: s.lexicons.filter((l) => l.projectId !== id),
          currentProjectId: s.currentProjectId === id ? null : s.currentProjectId,
        }));
        get().notify('info', 'Projet supprimé');
      },
      duplicateProject: (id) => {
        const source = get().projects.find((p) => p.id === id);
        if (!source) return null;
        const newId = uid('project');
        const copy: Project = {
          ...structuredClone(source),
          id: newId,
          title: `${source.title} (copie)`,
          createdAt: Date.now(),
          updatedAt: Date.now(),
          status: 'draft',
          episodes: source.episodes.map((ep) => ({
            ...structuredClone(ep), id: uid('ep'), projectId: newId,
            scenes: ep.scenes.map((scene) => ({ ...structuredClone(scene), id: uid('scene') })),
          })),
        };
        void putProject(copy);
        for (const image of get().images.filter((i) => i.projectId === id)) {
          void putImage({ ...image, id: uid('img'), projectId: newId });
        }
        set((s) => ({ projects: [copy, ...s.projects] }));
        get().notify('success', 'Projet dupliqué');
        return copy;
      },
      setCurrentProject: (id) => {
        const project = get().projects.find((p) => p.id === id);
        set({ currentProjectId: id, currentEpisodeId: project?.episodes[0]?.id ?? null });
      },
      setCurrentEpisode: (id) => set({ currentEpisodeId: id }),

      addImage: (image) => {
        void putImage(image);
        set((s) => ({ images: [image, ...s.images] }));
      },
      deleteImage: (id) => {
        void removeImage(id);
        set((s) => ({
          images: s.images.filter((i) => i.id !== id),
          projects: s.projects.map((p) => ({
            ...p,
            episodes: p.episodes.map((ep) => ({
              ...ep,
              scenes: ep.scenes.map((scene) => (scene.imageId === id ? { ...scene, imageId: undefined } : scene)),
            })),
          })),
        }));
      },
      updateImage: (id, patch) => {
        const image = get().images.find((i) => i.id === id);
        if (!image) return;
        const next = { ...image, ...patch };
        void putImage(next);
        set((s) => ({ images: s.images.map((i) => (i.id === id ? next : i)) }));
      },
      toggleFavorite: (id) => {
        const image = get().images.find((i) => i.id === id);
        if (!image) return;
        const next = { ...image, favorite: !image.favorite };
        void putImage(next);
        set((s) => ({ images: s.images.map((i) => (i.id === id ? next : i)) }));
      },
      regenerateSceneImage: (projectId, sceneId) => {
        const project = get().projects.find((p) => p.id === projectId);
        const scene = project?.episodes.flatMap((e) => e.scenes).find((s) => s.id === sceneId);
        if (!project || !scene) return;
        const image: ImageAsset = {
          id: uid('img'), projectId, sceneId,
          url: generateImageDataUrl(`${scene.prompt ?? scene.text} | v${Date.now()}`, scene.order, project.settings.style.includes('africaine') ? 'afrique' : 'cinema'),
          favorite: false, createdAt: Date.now(), prompt: scene.prompt,
        };
        get().addImage(image);
        get().updateScene(projectId, '', sceneId, { imageId: image.id });
      },
      generateImagesForEpisode: (projectId, episodeId) => {
        const project = get().projects.find((p) => p.id === projectId);
        const episode = project?.episodes.find((e) => e.id === episodeId);
        if (!project || !episode) return;
        for (const scene of episode.scenes) {
          if (get().images.some((i) => i.sceneId === scene.id)) continue;
          get().addImage({
            id: uid('img'), projectId, sceneId: scene.id,
            url: generateImageDataUrl(scene.prompt ?? scene.text, scene.order, project.settings.style.includes('africaine') ? 'afrique' : 'cinema'),
            favorite: false, createdAt: Date.now(), prompt: scene.prompt,
          });
          get().updateScene(projectId, episodeId, scene.id, {
            imageId: get().images.find((i) => i.sceneId === scene.id)?.id,
          });
        }
      },
      generateVoicesForEpisode: (projectId, episodeId) => {
        const project = get().projects.find((p) => p.id === projectId);
        const episode = project?.episodes.find((e) => e.id === episodeId);
        if (!project || !episode) return;
        for (const scene of episode.scenes) {
          if (get().voices.some((v) => v.sceneId === scene.id)) continue;
          const voice: VoiceLine = {
            id: uid('voice'), sceneId: scene.id, projectId, text: scene.text,
            audioBlobUrl: createMockAudioDataUrl(estimateSpeechMs(scene.text), scene.text),
            durationMs: estimateSpeechMs(scene.text), status: 'ready',
          };
          void putVoice(voice);
          set((s) => ({ voices: [...s.voices, voice] }));
        }
      },

      regenerateVoice: (sceneId) => {
        const line = get().voices.find((v) => v.sceneId === sceneId);
        if (!line) return;
        const next = { ...line, audioBlobUrl: createMockAudioDataUrl(line.durationMs, `${line.text}|${Date.now()}`), status: 'ready' as const };
        void putVoice(next);
        set((s) => ({ voices: s.voices.map((v) => (v.sceneId === sceneId ? next : v)) }));
      },
      updateScene: (projectId, episodeId, sceneId, patch) => {
        const project = get().projects.find((p) => p.id === projectId);
        if (!project) return;
        const next: Project = {
          ...project,
          updatedAt: Date.now(),
          episodes: project.episodes.map((ep) =>
            !episodeId || ep.id !== episodeId ? ep : {
              ...ep,
              scenes: ep.scenes.map((scene) => (scene.id === sceneId ? { ...scene, ...patch } : scene)),
            },
          ),
        };
        void putProject(next);
        set((s) => ({ projects: s.projects.map((p) => (p.id === projectId ? next : p)) }));
      },
      addScene: (projectId, episodeId, text = 'Nouvelle ligne de narration') => {
        const project = get().projects.find((p) => p.id === projectId);
        const episode = project?.episodes.find((e) => e.id === episodeId);
        if (!project || !episode) return;
        const scene = {
          id: uid('scene'), order: episode.scenes.length + 1, text,
          durationSec: 4, prompt: 'Plan à générer', subtitles: [],
        };
        get().updateProject(projectId, {
          episodes: project.episodes.map((ep) => (ep.id === episodeId ? { ...ep, scenes: [...ep.scenes, scene] } : ep)),
        });
      },
      deleteScene: (projectId, episodeId, sceneId) => {
        const project = get().projects.find((p) => p.id === projectId);
        if (!project) return;
        get().updateProject(projectId, {
          episodes: project.episodes.map((ep) => ep.id !== episodeId ? ep : {
            ...ep, scenes: ep.scenes.filter((s) => s.id !== sceneId).map((s, i) => ({ ...s, order: i + 1 })),
          }),
        });
      },
      moveScene: (projectId, episodeId, sceneId, direction) => {
        const project = get().projects.find((p) => p.id === projectId);
        const episode = project?.episodes.find((e) => e.id === episodeId);
        if (!project || !episode) return;
        const scenes = [...episode.scenes].sort((a, b) => a.order - b.order);
        const index = scenes.findIndex((s) => s.id === sceneId);
        const target = index + direction;
        if (index < 0 || target < 0 || target >= scenes.length) return;
        [scenes[index], scenes[target]] = [scenes[target]!, scenes[index]!];
        const reordered = scenes.map((s, i) => ({ ...s, order: i + 1 }));
        get().updateProject(projectId, {
          episodes: project.episodes.map((ep) => (ep.id === episodeId ? { ...ep, scenes: reordered } : ep)),
        });
      },
      reorderScene: (projectId, episodeId, sceneId, toIndex) => {
        const project = get().projects.find((p) => p.id === projectId);
        const episode = project?.episodes.find((e) => e.id === episodeId);
        if (!project || !episode) return;
        const scenes = [...episode.scenes].sort((a, b) => a.order - b.order);
        const from = scenes.findIndex((s) => s.id === sceneId);
        if (from < 0 || toIndex < 0 || toIndex >= scenes.length) return;
        const [moved] = scenes.splice(from, 1);
        if (!moved) return;
        scenes.splice(toIndex, 0, moved);
        const reordered = scenes.map((s, i) => ({ ...s, order: i + 1 }));
        get().updateProject(projectId, {
          episodes: project.episodes.map((ep) => (ep.id === episodeId ? { ...ep, scenes: reordered } : ep)),
        });
      },
      renameEpisode: (projectId, episodeId, title) => {
        const project = get().projects.find((p) => p.id === projectId);
        if (!project) return;
        get().updateProject(projectId, {
          episodes: project.episodes.map((ep) => (ep.id === episodeId ? { ...ep, title } : ep)),
        });
      },

      addJob: (job) => {
        void putJob(job);
        set((s) => ({ jobs: [job, ...s.jobs] }));
      },
      patchJob: (id, patch) => {
        const current = get().jobs.find((j) => j.id === id);
        if (!current) return;
        const next = { ...current, ...patch };
        if (patch.status === 'done' || patch.status === 'canceled') next.finishedAt = Date.now();
        void putJob(next);
        set((s) => ({ jobs: s.jobs.map((j) => (j.id === id ? next : j)) }));
      },
      appendJobLog: (id, log) => {
        const current = get().jobs.find((j) => j.id === id);
        if (!current) return;
        const next = { ...current, logs: [...current.logs, { ...log, message: redact(log.message) }] };
        void putJob(next);
        set((s) => ({ jobs: s.jobs.map((j) => (j.id === id ? next : j)) }));
      },
      startJob: (job) => {
        get().addJob({ ...job, status: 'running' });
        const handle = runJob(job, {
          onProgress: (progress) => get().patchJob(job.id, { progress }),
          onLog: (log) => get().appendJobLog(job.id, log),
          onFinish: (status) => {
            jobHandles.delete(job.id);
            get().patchJob(job.id, { status, progress: status === 'done' ? 100 : get().jobs.find((j) => j.id === job.id)?.progress ?? 0 });
          },
        });
        jobHandles.set(job.id, handle);
      },
      deleteJob: (id) => {
        jobHandles.get(id)?.abort();
        jobHandles.delete(id);
        void removeJob(id);
        set((s) => ({ jobs: s.jobs.filter((j) => j.id !== id) }));
      },
      cancelJob: (id) => {
        jobHandles.get(id)?.abort();
        get().patchJob(id, { status: 'canceled' });
        get().notify('info', 'Job annulé');
      },
      retryJob: (id) => {
        const job = get().jobs.find((j) => j.id === id);
        if (!job) return;
        get().startJob(createJob(job.type, job.projectId, job.label));
      },
      runPipeline: (projectId, episodeId) => {
        const steps: { type: JobType; label: string }[] = [
          { type: 'voice', label: 'Narration locale' },
          { type: 'images', label: 'Storyboard / images' },
          { type: 'sound', label: 'Bande son' },
          { type: 'render', label: 'Rendu 9:16' },
        ];
        let index = 0;
        const launch = (): void => {
          const step = steps[index];
          if (!step) {
            get().updateProject(projectId, { status: 'review' });
            get().notify('success', 'Pipeline terminé — aperçu disponible');
            return;
          }
          index += 1;
          const job = createJob(step.type, projectId, step.label);
          get().addJob({ ...job, status: 'running' });
          const handle = runJob(job, {
            onProgress: (progress) => get().patchJob(job.id, { progress }),
            onLog: (log) => get().appendJobLog(job.id, log),
            onFinish: (status) => {
              jobHandles.delete(job.id);
              get().patchJob(job.id, { status, progress: status === 'done' ? 100 : 0 });
              if (status !== 'done') {
                get().notify('error', `Pipeline interrompu : ${step.label}`);
                return;
              }
              if (step.type === 'voice') get().generateVoicesForEpisode(projectId, episodeId);
              if (step.type === 'images') get().generateImagesForEpisode(projectId, episodeId);
              window.setTimeout(launch, 180);
            },
          });
          jobHandles.set(job.id, handle);
        };
        launch();
      },

      addLexicon: (entry) => {
        void putLexicon(entry);
        set((s) => ({ lexicons: [...s.lexicons, entry] }));
      },
      deleteLexicon: (id) => {
        void removeLexicon(id);
        set((s) => ({ lexicons: s.lexicons.filter((l) => l.id !== id) }));
      },
      importLexicon: (projectId, entries) => {
        for (const entry of entries) void putLexicon({ ...entry, id: uid('lex'), projectId });
        set((s) => ({ lexicons: [...s.lexicons.filter((l) => l.projectId !== projectId), ...entries.map((e) => ({ ...e, id: uid('lex'), projectId }))] }));
      },

      updateSetting: (key, value) => {
        void setSetting(key, value);
        set((s) => ({ settings: { ...s.settings, [key]: value } }));
        if (key === 'theme' && typeof value === 'string') set({ theme: value as Theme });
        if (key === 'lang' && typeof value === 'string') set({ lang: value === 'en' ? 'en' : 'fr' });
        if (key === 'animationsEnabled' && typeof value === 'boolean') set({ animationsEnabled: value });
        if (key === 'notificationsEnabled' && typeof value === 'boolean') set({ notificationsEnabled: value });
      },
    }),
    {
      name: 'story-creator-ui',
      partialize: (state) => ({
        theme: state.theme, lang: state.lang, animationsEnabled: state.animationsEnabled,
        notificationsEnabled: state.notificationsEnabled, currentProjectId: state.currentProjectId,
      }),
    },
  ),
);

export function selectProject(state: AppState, id: string | null): Project | undefined {
  return state.projects.find((p) => p.id === id);
}

export function projectStatusLabel(status: ProjectStatus): string {
  const labels: Record<ProjectStatus, string> = {
    draft: 'Brouillon', in_progress: 'En cours', review: 'À vérifier', done: 'Terminé', archived: 'Archivé',
  };
  return labels[status];
}
