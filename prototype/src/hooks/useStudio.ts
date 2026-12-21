import { useMemo } from 'react';
import type { ScenePlan } from '../types';
import { useAppStore } from '../store/useAppStore';
import { collectPlans } from '../lib/export';

export function useStudio(projectId: string | null) {
  const projects = useAppStore((s) => s.projects);
  const images = useAppStore((s) => s.images);
  const voices = useAppStore((s) => s.voices);
  const lexicons = useAppStore((s) => s.lexicons);
  const currentEpisodeId = useAppStore((s) => s.currentEpisodeId);
  const setCurrentEpisode = useAppStore((s) => s.setCurrentEpisode);
  const updateProject = useAppStore((s) => s.updateProject);

  const project = projects.find((p) => p.id === projectId);
  const episode = project?.episodes.find((e) => e.id === currentEpisodeId) ?? project?.episodes[0];
  const projectImages = useMemo(() => images.filter((i) => i.projectId === projectId), [images, projectId]);
  const projectVoices = useMemo(() => voices.filter((v) => v.projectId === projectId), [voices, projectId]);
  const projectLexicon = useMemo(() => lexicons.filter((l) => l.projectId === projectId), [lexicons, projectId]);
  const plans: ScenePlan[] = useMemo(
    () => (project && episode ? collectPlans(project, episode, projectImages) : []),
    [project, episode, projectImages],
  );

  return {
    project, episode, plans, projectImages, projectVoices, projectLexicon,
    setCurrentEpisode, updateProject,
  };
}
