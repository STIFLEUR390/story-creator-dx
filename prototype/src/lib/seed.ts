import type { Bible, Episode, ImageAsset, Project, VoiceLine } from '../types';
import { DEFAULT_SETTINGS, DEFAULT_STYLES, DEFAULT_VOICES, DEMO_SOURCE } from './defaults';
import { db, putImage, putProject, putVoice, setSetting } from './db';
import { generateImageDataUrl } from './mock-images';
import { estimateSpeechMs, generateScript } from './mock-ai';
import { createMockAudioDataUrl } from './mock-voice';
import { uid } from './utils';

const bible: Bible = {
  personnages: [
    { id: 'bible_corbeau', name: 'Le Corbeau', note: 'Vaniteux, perché, voix grave' },
    { id: 'bible_renard', name: 'Le Renard', note: 'Flatteur, agile, regard vif' },
  ],
  lieux: [
    { id: 'bible_arbre', name: 'Arbre ancestral', note: 'Canopée dorée, plan 9:16' },
    { id: 'bible_clairiere', name: 'Clairière', note: 'Lumière rasante, poussière en suspension' },
  ],
  ton: 'Ironie douce, morale discrète',
  epoque: 'Fable classique, cadre intemporel',
  palette: 'Or chaud, vert profond, brun terreux',
  style: 'Peinture africaine cinématographique',
};

export async function ensureDemoData(): Promise<void> {
  const already = await db.settings.get('seeded');
  if (already?.value === true) return;

  const style = DEFAULT_STYLES[0]!;
  const generated = generateScript(DEMO_SOURCE, {
    stylePrompt: style.prompt,
    styleSuffix: style.suffix,
    subtitleTemplate: 'surlignage',
    maxScenesPerEpisode: 4,
  });
  if (generated.length === 0) return;

  const projectId = 'demo_corbeau_renard';
  const now = Date.now();
  const episodes: Episode[] = generated.map((ep, epIndex) => ({
    id: `demo_ep_${epIndex + 1}`,
    projectId,
    title: ep.title,
    durationTarget: 30,
    scenes: ep.scenes.map((scene, index) => ({
      id: `demo_scene_${epIndex + 1}_${index + 1}`,
      order: index + 1,
      text: scene.text,
      durationSec: scene.durationSec,
      prompt: scene.prompt,
      subtitles: scene.subtitles,
    })),
  }));
  // Le second épisode reste volontairement en attente de production.
  episodes[1] = episodes[1]!;

  const images: ImageAsset[] = [];
  const voices: VoiceLine[] = [];
  for (const ep of episodes) {
    for (const scene of ep.scenes) {
      const imageId = `demo_img_${scene.id}`;
      images.push({
        id: imageId,
        projectId,
        sceneId: scene.id,
        url: generateImageDataUrl(scene.prompt ?? scene.text, scene.order, 'afrique'),
        favorite: false,
        createdAt: now,
        prompt: scene.prompt,
      });
      scene.imageId = imageId;
      voices.push({
        id: `demo_voice_${scene.id}`,
        sceneId: scene.id,
        projectId,
        text: scene.text,
        audioBlobUrl: createMockAudioDataUrl(estimateSpeechMs(scene.text), scene.text),
        durationMs: estimateSpeechMs(scene.text),
        status: 'ready',
      });
    }
  }

  const project: Project = {
    id: projectId,
    title: 'Le Corbeau et le Renard',
    description: 'Adaptation en épisodes verticaux de la fable de La Fontaine.',
    coverColor: '#c98a3c',
    platforms: ['tiktok', 'youtube', 'instagram'],
    status: 'in_progress',
    createdAt: now - 86_400_000,
    updatedAt: now,
    bible,
    episodes,
    settings: {
      voice: DEFAULT_VOICES[0]!.name,
      style: style.name,
      subtitleTemplate: 'surlignage',
      animations: ['kenburns', 'xfade'],
      music: 'Nappe synthétique douce',
      width: 1080,
      height: 1920,
      fps: 30,
      voiceMode: 'local',
    },
  };

  await putProject(project);
  await Promise.all(images.map(putImage));
  await Promise.all(voices.map(putVoice));
  await setSetting('seeded', true);
  for (const [key, value] of Object.entries(DEFAULT_SETTINGS)) {
    if (key !== 'seeded' && (await db.settings.get(key)) === undefined) await setSetting(key, value);
  }
}

export function newProjectId(): string {
  return uid('project');
}
