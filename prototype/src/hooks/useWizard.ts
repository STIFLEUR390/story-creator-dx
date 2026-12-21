import { useCallback, useState } from 'react';
import type { Episode, Project, SubtitleTemplate, WizardConfig } from '../types';
import { useAppStore } from '../store/useAppStore';
import { generateScript } from '../lib/mock-ai';
import { DEFAULT_STYLES } from '../lib/defaults';

export const DEFAULT_WIZARD_CONFIG: WizardConfig = {
  platforms: ['tiktok'],
  durationTarget: 30,
  stylePresetId: 'african-cinema',
  stylePrompt: DEFAULT_STYLES[0]!.prompt,
  animations: ['kenburns', 'xfade'],
  voiceMode: 'local',
  subtitleTemplate: 'surlignage',
  music: 'Nappe synthétique douce',
  title: '',
};

export function useWizard(initialSource = '', initialProject?: Project) {
  const createProject = useAppStore((s) => s.createProject);
  const updateProject = useAppStore((s) => s.updateProject);
  const notify = useAppStore((s) => s.notify);

  const [step, setStep] = useState(0);
  const [source, setSource] = useState(initialSource);
  const [config, setConfig] = useState<WizardConfig>(() => ({
    ...DEFAULT_WIZARD_CONFIG,
    title: initialProject?.title ?? '',
    platforms: initialProject?.platforms ?? DEFAULT_WIZARD_CONFIG.platforms,
    subtitleTemplate: initialProject?.settings.subtitleTemplate ?? 'surlignage',
    voiceMode: initialProject?.settings.voiceMode ?? 'local',
  }));
  const [episodes, setEpisodes] = useState<Episode[]>(initialProject?.episodes ?? []);
  const [projectId, setProjectId] = useState<string | null>(initialProject?.id ?? null);

  const patchConfig = useCallback((patch: Partial<WizardConfig>) => setConfig((c) => ({ ...c, ...patch })), []);

  const ensureProject = useCallback((): string => {
    if (projectId) return projectId;
    const id = `wiz_${Date.now().toString(36)}`;
    createProject({
      id,
      title: config.title.trim() || 'Nouvelle histoire',
      description: source.slice(0, 280),
      platforms: config.platforms,
      coverColor: '#4b8f8c',
      status: 'draft',
      settings: {
        voice: config.voiceMode === 'local' ? 'Kokoro FR — Siwis' : 'FR Nova (cloud)',
        style: DEFAULT_STYLES.find((s) => s.id === config.stylePresetId)?.name ?? config.stylePrompt,
        subtitleTemplate: config.subtitleTemplate,
        animations: config.animations,
        music: config.music,
        width: 1080, height: 1920, fps: 30, voiceMode: config.voiceMode,
      },
    });
    setProjectId(id);
    return id;
  }, [config, createProject, projectId, source]);

  const generate = useCallback((): number => {
    const style = DEFAULT_STYLES.find((s) => s.id === config.stylePresetId) ?? DEFAULT_STYLES[0]!;
    const generated = generateScript(source, {
      stylePrompt: config.stylePrompt || style.prompt,
      styleSuffix: style.suffix,
      subtitleTemplate: config.subtitleTemplate,
    });
    const id = ensureProject();
    const built: Episode[] = generated.map((ep, index) => ({
      id: `ep_${id}_${index}`,
      projectId: id,
      title: ep.title,
      durationTarget: config.durationTarget,
      scenes: ep.scenes.map((scene, sIndex) => ({
        id: `scene_${id}_${index}_${sIndex}`,
        order: sIndex + 1,
        text: scene.text,
        durationSec: scene.durationSec,
        prompt: scene.prompt,
        subtitles: scene.subtitles,
      })),
    }));
    setEpisodes(built);
    updateProject(id, { episodes: built, title: config.title.trim() || 'Nouvelle histoire', platforms: config.platforms });
    notify('success', `${built.length} épisode(s) généré(s)`);
    return built.length;
  }, [config, ensureProject, notify, source, updateProject]);

  const updateEpisode = useCallback((episodeId: string, patch: Partial<Episode>) => {
    setEpisodes((list) => list.map((ep) => (ep.id === episodeId ? { ...ep, ...patch } : ep)));
  }, []);

  const finish = useCallback(() => {
    if (projectId) {
      updateProject(projectId, { episodes, status: 'review' });
      notify('success', 'Projet enregistré dans l’atelier');
    }
  }, [episodes, notify, projectId, updateProject]);

  const setSubtitleTemplate = useCallback((template: SubtitleTemplate) => patchConfig({ subtitleTemplate: template }), [patchConfig]);

  return { step, setStep, source, setSource, config, patchConfig, episodes, setEpisodes, updateEpisode, projectId, ensureProject, generate, finish, setSubtitleTemplate };
}
