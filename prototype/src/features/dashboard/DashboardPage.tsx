import { useRef, useState, type DragEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import type { PlatformId, Project, ProjectStatus } from '../../types';
import { useProjects, projectProgress, type SortKey } from '../../hooks/useProjects';
import { useAppStore, projectStatusLabel } from '../../store/useAppStore';
import { Button } from '../../components/ui/Button';
import { Card } from '../../components/ui/Card';
import { Chip } from '../../components/ui/Chip';
import { EmptyState } from '../../components/ui/EmptyState';
import { Icon } from '../../components/ui/Icon';
import { ProgressBar } from '../../components/ui/Progress';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { downloadBlob, formatDate, readFileAsText, slugify } from '../../lib/utils';
import { validateImportedProject } from '../../lib/validation';

const statuses: (ProjectStatus | 'all')[] = ['all', 'draft', 'in_progress', 'review', 'done', 'archived'];
const platforms: (PlatformId | 'all')[] = ['all', 'tiktok', 'youtube', 'instagram', 'facebook'];
const platformNames: Record<PlatformId, string> = { tiktok: 'TikTok', youtube: 'Shorts', instagram: 'Reels', facebook: 'FB Reels' };
const statusTone: Record<ProjectStatus, 'neutral' | 'accent' | 'ok' | 'warn' | 'danger'> = {
  draft: 'neutral', in_progress: 'accent', review: 'warn', done: 'ok', archived: 'neutral',
};

export function DashboardPage() {
  const navigate = useNavigate();
  const { projects, filtered, query, setQuery, status, setStatus, platform, setPlatform, sort, setSort, updateProject, deleteProject, duplicateProject } = useProjects();
  const images = useAppStore((s) => s.images);
  const createProject = useAppStore((s) => s.createProject);
  const notify = useAppStore((s) => s.notify);
  const setCurrentProject = useAppStore((s) => s.setCurrentProject);
  const [toDelete, setToDelete] = useState<Project | null>(null);
  const [dragging, setDragging] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  const open = (project: Project): void => { setCurrentProject(project.id); navigate('/studio'); };

  const exportProject = (project: Project): void => {
    const data = JSON.stringify({ format: 'story-creator-project/v1', exportedAt: new Date().toISOString(), project }, null, 2);
    downloadBlob(new Blob([data], { type: 'application/json' }), `${slugify(project.title)}.json`);
    notify('success', 'Projet exporté (JSON)');
  };

  const importProject = async (file: File): Promise<void> => {
    try {
      const parsed = validateImportedProject(JSON.parse(await readFileAsText(file)));
      createProject({ ...parsed, id: undefined, title: parsed.title, status: 'draft' });
      notify('success', 'Projet importé');
    } catch (error) {
      notify('error', `Import impossible : ${error instanceof Error ? error.message : 'fichier invalide'}`);
    }
  };

  const handleDrop = async (event: DragEvent<HTMLDivElement>): Promise<void> => {
    event.preventDefault();
    setDragging(false);
    const file = event.dataTransfer.files[0];
    if (!file) return;
    if (/\.(txt|md)$/i.test(file.name)) navigate('/wizard', { state: { source: await readFileAsText(file) } });
    else if (/\.json$/i.test(file.name)) await importProject(file);
    else notify('error', 'Format non reconnu : utilisez .txt, .md ou .json');
  };

  return (
    <div className="mx-auto max-w-[1440px]" onDragOver={(e) => { e.preventDefault(); setDragging(true); }} onDragLeave={() => setDragging(false)} onDrop={(e) => { void handleDrop(e); }}>
      {dragging && <div className="pointer-events-none fixed inset-4 z-40 grid place-items-center rounded-xl border-2 border-dashed border-[var(--accent)] bg-[var(--bg)]/85 text-lg font-semibold text-[var(--accent)]">Déposez un .txt, .md ou .json</div>}
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1>Mes projets</h1>
          <p className="muted mt-1 text-sm">Vos récits restent sur cet appareil. Aucun compte, aucun réseau requis.</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <input ref={fileRef} type="file" accept=".json,application/json" className="hidden" onChange={(e) => { const file = e.target.files?.[0]; if (file) void importProject(file); e.target.value = ''; }} />
          <Button icon="upload" onClick={() => fileRef.current?.click()}>Importer</Button>
          <Button variant="primary" icon="plus" onClick={() => navigate('/wizard', { state: { source: '' } })}>Nouveau projet</Button>
        </div>
      </div>

      <div className="panel mb-6 flex flex-wrap items-end gap-3">
        <div className="min-w-[220px] flex-1">
          <label className="label" htmlFor="project-search">Recherche</label>
          <div className="relative">
            <span className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-[var(--muted)]"><Icon name="search" /></span>
            <input id="project-search" className="input pl-9" placeholder="Titre ou description…" value={query} onChange={(e) => setQuery(e.target.value)} />
          </div>
        </div>
        <div>
          <label className="label" htmlFor="filter-status">Statut</label>
          <select id="filter-status" className="select" value={status} onChange={(e) => setStatus(e.target.value as ProjectStatus | 'all')}>
            {statuses.map((s) => <option key={s} value={s}>{s === 'all' ? 'Tous' : projectStatusLabel(s)}</option>)}
          </select>
        </div>
        <div>
          <label className="label" htmlFor="filter-platform">Plateforme</label>
          <select id="filter-platform" className="select" value={platform} onChange={(e) => setPlatform(e.target.value as PlatformId | 'all')}>
            {platforms.map((p) => <option key={p} value={p}>{p === 'all' ? 'Toutes' : platformNames[p]}</option>)}
          </select>
        </div>
        <div>
          <label className="label" htmlFor="sort-projects">Tri</label>
          <select id="sort-projects" className="select" value={sort} onChange={(e) => setSort(e.target.value as SortKey)}>
            <option value="updated">Modifié récemment</option>
            <option value="created">Date de création</option>
            <option value="title">Titre (A→Z)</option>
          </select>
        </div>
      </div>

      {projects.length === 0 ? (
        <EmptyState
          icon="film"
          title="Aucun projet pour l'instant"
          description="Créez un projet depuis un conte collé ou un fichier texte, ou importez un projet JSON."
          action={<Button variant="primary" icon="plus" onClick={() => navigate('/wizard')}>Créer mon premier projet</Button>}
        />
      ) : filtered.length === 0 ? (
        <EmptyState icon="search" title="Aucun résultat" description="Modifiez la recherche ou les filtres pour retrouver vos projets." action={<Button onClick={() => { setQuery(''); setStatus('all'); setPlatform('all'); }}>Réinitialiser les filtres</Button>} />
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4">
          {filtered.map((project) => {
            const progress = projectProgress(project, images);
            return (
              <Card key={project.id} className="overflow-hidden">
                <button type="button" className="block w-full text-left" onClick={() => open(project)} aria-label={`Ouvrir ${project.title}`}>
                  <div className="relative aspect-[16/9] overflow-hidden" style={{ background: `linear-gradient(135deg, ${project.coverColor} 0%, #101820 70%)` }}>
                    <div className="absolute inset-0 opacity-25" style={{ backgroundImage: 'radial-gradient(circle at 70% 30%, white 1px, transparent 1px)', backgroundSize: '18px 18px' }} />
                    <span className="absolute bottom-3 left-4 right-4 line-clamp-2 text-lg font-bold text-white drop-shadow">{project.title}</span>
                    <span className="absolute right-3 top-3 rounded bg-black/40 px-2 py-0.5 text-[11px] text-white">9:16</span>
                  </div>
                </button>
                <div className="p-4">
                  <div className="flex flex-wrap items-center gap-2">
                    <Chip tone={statusTone[project.status]}>{projectStatusLabel(project.status)}</Chip>
                    {project.platforms.map((p) => <Chip key={p} title={platformNames[p]}>{platformNames[p]}</Chip>)}
                  </div>
                  <p className="muted mt-3 line-clamp-2 text-xs">{project.description || 'Aucune description'}</p>
                  <div className="mt-3 flex items-center justify-between text-xs text-[var(--muted)]">
                    <span>{project.episodes.length} épisode(s)</span>
                    <span>{formatDate(project.updatedAt)}</span>
                  </div>
                  <div className="mt-2"><ProgressBar value={progress} label={`Progression ${project.title}`} /></div>
                  <div className="mt-4 flex flex-wrap gap-1">
                    <Button small variant="primary" icon="right" onClick={() => open(project)}>Ouvrir</Button>
                    <Button small variant="ghost" icon="copy" aria-label="Dupliquer" title="Dupliquer" onClick={() => duplicateProject(project.id)} />
                    <Button small variant="ghost" icon="download" aria-label="Exporter" title="Exporter JSON" onClick={() => exportProject(project)} />
                    <Button small variant="ghost" icon="archive" aria-label="Archiver" title="Archiver" disabled={project.status === 'archived'} onClick={() => updateProject(project.id, { status: 'archived' })} />
                    <Button small variant="ghost" icon="trash" aria-label="Supprimer" title="Supprimer" onClick={() => setToDelete(project)} />
                  </div>
                </div>
              </Card>
            );
          })}
        </div>
      )}

      <ConfirmDialog
        open={Boolean(toDelete)}
        title="Supprimer ce projet ?"
        description={toDelete ? `« ${toDelete.title} », ses images, ses voix et ses jobs seront supprimés définitivement de ce navigateur.` : ''}
        confirmLabel="Supprimer"
        danger
        onCancel={() => setToDelete(null)}
        onConfirm={() => { if (toDelete) deleteProject(toDelete.id); setToDelete(null); }}
      />
    </div>
  );
}
