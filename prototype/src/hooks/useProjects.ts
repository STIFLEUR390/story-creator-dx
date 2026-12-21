import { useMemo, useState } from 'react';
import type { PlatformId, Project, ProjectStatus } from '../types';
import { useAppStore } from '../store/useAppStore';

export type SortKey = 'updated' | 'title' | 'created';

export function useProjects() {
  const projects = useAppStore((s) => s.projects);
  const createProject = useAppStore((s) => s.createProject);
  const updateProject = useAppStore((s) => s.updateProject);
  const deleteProject = useAppStore((s) => s.deleteProject);
  const duplicateProject = useAppStore((s) => s.duplicateProject);
  const [query, setQuery] = useState('');
  const [status, setStatus] = useState<ProjectStatus | 'all'>('all');
  const [platform, setPlatform] = useState<PlatformId | 'all'>('all');
  const [sort, setSort] = useState<SortKey>('updated');

  const filtered = useMemo(() => {
    const q = query.trim().toLocaleLowerCase();
    const list = projects.filter((p) => {
      if (status !== 'all' && p.status !== status) return false;
      if (platform !== 'all' && !p.platforms.includes(platform)) return false;
      if (q && !`${p.title} ${p.description}`.toLocaleLowerCase().includes(q)) return false;
      return true;
    });
    return list.sort((a, b) => {
      if (sort === 'title') return a.title.localeCompare(b.title, 'fr');
      if (sort === 'created') return b.createdAt - a.createdAt;
      return b.updatedAt - a.updatedAt;
    });
  }, [projects, query, status, platform, sort]);

  return {
    projects, filtered, query, setQuery, status, setStatus, platform, setPlatform, sort, setSort,
    createProject, updateProject, deleteProject, duplicateProject,
  };
}

export function projectProgress(project: Project, images: { id: string; projectId: string; sceneId?: string }[]): number {
  const scenes = project.episodes.flatMap((e) => e.scenes);
  if (!scenes.length) return 0;
  const withImage = scenes.filter((s) => s.imageId && images.some((i) => i.id === s.imageId)).length;
  return Math.round((withImage / scenes.length) * 100);
}
