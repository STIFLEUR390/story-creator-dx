import { useRef, useState, type DragEvent } from 'react';
import { useNavigate } from 'react-router-dom';
import type { Bible, ImageAsset, ProjectStatus } from '../../types';
import { useAppStore, projectStatusLabel } from '../../store/useAppStore';
import { useStudio } from '../../hooks/useStudio';
import { Button } from '../../components/ui/Button';
import { Chip } from '../../components/ui/Chip';
import { EmptyState } from '../../components/ui/EmptyState';
import { Field } from '../../components/ui/Field';
import { Icon } from '../../components/ui/Icon';
import { Modal } from '../../components/ui/Modal';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { JobQueue } from '../../components/JobQueue';
import { StoryboardEditor } from '../../components/StoryboardEditor';
import { VideoPreview916 } from '../../components/VideoPreview916';
import { Waveform } from '../../components/Waveform';
import { QaPanel } from '../../components/QaPanel';
import { buildExportBundle } from '../../lib/export';
import { applyLexicon } from '../../lib/mock-ai';
import { platform } from '../../lib/platform';
import { downloadBlob, readFileAsText, uid } from '../../lib/utils';

type StudioTab = 'jobs' | 'narration' | 'lexique' | 'audio' | 'qa';
const tabs: { id: StudioTab; label: string; icon: Parameters<typeof Icon>[0]['name'] }[] = [
  { id: 'jobs', label: 'Jobs', icon: 'clock' },
  { id: 'narration', label: 'Narration', icon: 'mic' },
  { id: 'lexique', label: 'Lexique', icon: 'file' },
  { id: 'audio', label: 'Audio', icon: 'music' },
  { id: 'qa', label: 'QA', icon: 'shield' },
];
const statusTone: Record<ProjectStatus, 'neutral' | 'accent' | 'ok' | 'warn' | 'danger'> = { draft: 'neutral', in_progress: 'accent', review: 'warn', done: 'ok', archived: 'neutral' };

export function StudioPage() {
  const navigate = useNavigate();
  const currentProjectId = useAppStore((s) => s.currentProjectId);
  const { project, episode, plans, projectImages, projectVoices, projectLexicon, setCurrentEpisode, updateProject } = useStudio(currentProjectId);
  const runPipeline = useAppStore((s) => s.runPipeline);
  const notify = useAppStore((s) => s.notify);
  const regenerateSceneImage = useAppStore((s) => s.regenerateSceneImage);
  const regenerateVoice = useAppStore((s) => s.regenerateVoice);
  const addImage = useAppStore((s) => s.addImage);
  const updateImage = useAppStore((s) => s.updateImage);
  const toggleFavorite = useAppStore((s) => s.toggleFavorite);
  const deleteImage = useAppStore((s) => s.deleteImage);
  const addLexicon = useAppStore((s) => s.addLexicon);
  const deleteLexicon = useAppStore((s) => s.deleteLexicon);
  const importLexicon = useAppStore((s) => s.importLexicon);
  const settings = useAppStore((s) => s.settings);
  const updateSetting = useAppStore((s) => s.updateSetting);

  const [tab, setTab] = useState<StudioTab>('jobs');
  const [renderOpen, setRenderOpen] = useState(false);
  const [confirm, setConfirm] = useState<{ kind: 'image' | 'voice' | 'deleteImage' | 'pipeline'; id?: string } | null>(null);
  const [newLex, setNewLex] = useState({ from: '', to: '', ipa: '' });
  const lexFileRef = useRef<HTMLInputElement>(null);

  if (!project) {
    return <div className="mx-auto max-w-3xl"><EmptyState icon="film" title="Aucun projet ouvert" description="Créez un projet avec l'assistant ou ouvrez-en un depuis le tableau de bord." action={<div className="flex gap-2"><Button variant="primary" onClick={() => navigate('/wizard')}>Nouveau projet</Button><Button onClick={() => navigate('/')}>Voir les projets</Button></div>} /></div>;
  }

  const bible = project.bible;
  const patchBible = (patch: Partial<Bible>): void => updateProject(project.id, { bible: { ...bible, ...patch } });
  const patchEntry = (key: 'personnages' | 'lieux', id: string, field: 'name' | 'note', value: string): void =>
    patchBible({ [key]: bible[key].map((entry) => (entry.id === id ? { ...entry, [field]: value } : entry)) });

  const doConfirm = (): void => {
    if (!confirm) return;
    if (confirm.kind === 'image' && confirm.id) regenerateSceneImage(project.id, confirm.id);
    if (confirm.kind === 'voice' && confirm.id) regenerateVoice(confirm.id);
    if (confirm.kind === 'deleteImage' && confirm.id) deleteImage(confirm.id);
    if (confirm.kind === 'pipeline' && episode) runPipeline(project.id, episode.id);
    setConfirm(null);
  };

  const exportRender = (): void => {
    if (!episode) return;
    const bundle = buildExportBundle(project, episode, projectImages);
    downloadBlob(bundle.json, `${bundle.baseName}.json`);
    downloadBlob(bundle.html, `${bundle.baseName}.html`);
    notify('success', 'Export JSON + HTML généré');
  };

  return (
    <div className="mx-auto max-w-[1600px]">
      <div className="panel mb-4 flex flex-wrap items-center gap-3">
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-xl">{project.title}</h1>
          <p className="muted truncate text-xs">{project.description}</p>
        </div>
        <label className="flex items-center gap-2 text-xs text-[var(--muted)]" htmlFor="studio-episode">Épisode
          <select id="studio-episode" className="select w-auto py-1" value={episode?.id ?? ''} onChange={(e) => setCurrentEpisode(e.target.value)}>
            {project.episodes.map((ep, i) => <option key={ep.id} value={ep.id}>{i + 1}. {ep.title}</option>)}
          </select>
        </label>
        <Chip tone={statusTone[project.status]}>{projectStatusLabel(project.status)}</Chip>
        <Button variant="primary" icon="eye" onClick={() => setRenderOpen(true)} disabled={!episode}>Rendu</Button>
      </div>

      <div className="grid gap-4 xl:grid-cols-[300px_minmax(0,1fr)_340px]">
        <section aria-label="Bible et bibliothèque" className="flex flex-col gap-4">
          <div className="panel">
            <div className="mb-3 flex items-center gap-2"><Icon name="news" className="text-[var(--accent)]" /><h2>Bible du projet</h2></div>
            <div className="flex flex-col gap-3">
              {(['personnages', 'lieux'] as const).map((key) => (
                <fieldset key={key}>
                  <legend className="label">{key === 'personnages' ? 'Personnages' : 'Lieux'}</legend>
                  {bible[key].map((entry) => (
                    <div key={entry.id} className="mb-2 flex gap-1">
                      <input className="input" value={entry.name} aria-label={`Nom ${key}`} onChange={(e) => patchEntry(key, entry.id, 'name', e.target.value)} />
                      <input className="input" value={entry.note} aria-label={`Note ${key}`} onChange={(e) => patchEntry(key, entry.id, 'note', e.target.value)} />
                      <Button variant="ghost" small icon="x" aria-label="Retirer" onClick={() => patchBible({ [key]: bible[key].filter((x) => x.id !== entry.id) })} />
                    </div>
                  ))}
                  <Button small variant="ghost" icon="plus" onClick={() => patchBible({ [key]: [...bible[key], { id: uid('entry'), name: '', note: '' }] })}>Ajouter</Button>
                </fieldset>
              ))}
              {(['ton', 'epoque', 'palette', 'style'] as const).map((key) => (
                <Field key={key} label={{ ton: 'Ton', epoque: 'Époque', palette: 'Palette', style: 'Style' }[key]} htmlFor={`bible-${key}`}>
                  <input id={`bible-${key}`} className="input" value={bible[key]} onChange={(e) => patchBible({ [key]: e.target.value })} />
                </Field>
              ))}
            </div>
          </div>

          <div className="panel">
            <div className="mb-3 flex items-center justify-between gap-2"><h2 className="flex items-center gap-2"><Icon name="image" className="text-[var(--accent)]" /> Bibliothèque</h2><Chip>{projectImages.length} image(s)</Chip></div>
            <div className="grid grid-cols-3 gap-2">
              {projectImages.map((image) => (
                <div key={image.id} className="group relative overflow-hidden rounded-lg border border-[var(--border)]">
                  <img src={image.url} alt="Image de la bibliothèque" className="aspect-[9/16] w-full object-cover" />
                  <div className="flex justify-between bg-[var(--surface-2)] p-1">
                    <button type="button" className="btn btn-ghost btn-sm btn-icon" aria-label={image.favorite ? 'Retirer des favoris' : 'Ajouter aux favoris'} onClick={() => toggleFavorite(image.id)}><Icon name="star" className={image.favorite ? 'text-[var(--warn)]' : ''} /></button>
                    <button type="button" className="btn btn-ghost btn-sm btn-icon" aria-label="Remplacer l'image" onClick={async () => {
                      const picked = await platform.pickImageFile();
                      if (picked) updateImage(image.id, { url: picked.dataUrl });
                    }}><Icon name="refresh" /></button>
                    <button type="button" className="btn btn-ghost btn-sm btn-icon" aria-label="Supprimer l'image" onClick={() => setConfirm({ kind: 'deleteImage', id: image.id })}><Icon name="trash" /></button>
                  </div>
                </div>
              ))}
            </div>
            {!projectImages.length && <p className="muted mt-2 text-sm">Aucune image. Générez les vignettes dans l'assistant.</p>}
            <Button className="mt-3" small icon="upload" onClick={async () => {
              const picked = await platform.pickImageFile();
              if (picked) addImage({ id: uid('img'), projectId: project.id, url: picked.dataUrl, favorite: false, createdAt: Date.now() } satisfies ImageAsset);
            }}>Importer une image</Button>
          </div>
        </section>

        <section aria-label="Storyboard et aperçu" className="flex min-w-0 flex-col gap-4">
          <div className="panel">
            <div className="mb-3 flex items-center justify-between gap-2"><h2 className="flex items-center gap-2"><Icon name="grid" className="text-[var(--accent)]" /> Storyboard</h2><span className="muted text-xs">{episode?.scenes.length ?? 0} scène(s)</span></div>
            {episode ? (
              <div className="flex flex-col gap-3 lg:grid lg:grid-cols-2">
                <StoryboardEditor projectId={project.id} episode={episode} images={projectImages} onRegenerate={(sceneId) => setConfirm({ kind: 'image', id: sceneId })} />
                <div className="lg:sticky lg:top-20 lg:self-start">
                  <VideoPreview916 plans={plans} template={project.settings.subtitleTemplate} animation={project.settings.animations[0] ?? 'kenburns'} showSafeZone />
                </div>
              </div>
            ) : <p className="muted text-sm">Aucun épisode sélectionné.</p>}
          </div>
          <div className="panel">
            <h2 className="mb-3 flex items-center gap-2"><Icon name="wave" className="text-[var(--accent)]" /> Lignes audio</h2>
            <div className="flex flex-col gap-2">
              {projectVoices.map((line) => <Waveform key={line.id} line={line} onRegenerate={() => setConfirm({ kind: 'voice', id: line.sceneId })} />)}
              {!projectVoices.length && <p className="muted text-sm">Lancez la production pour générer la narration.</p>}
            </div>
          </div>
        </section>

        <section aria-label="Outils de production" className="flex flex-col gap-4">
          <div className="panel">
            <div className="mb-3 flex gap-1 overflow-x-auto scroll-thin" role="tablist" aria-label="Outils de production">
              {tabs.map((item) => <button key={item.id} role="tab" type="button" aria-selected={tab === item.id} className={`tab ${tab === item.id ? 'tab-active' : ''}`} onClick={() => setTab(item.id)}><Icon name={item.icon} /> {item.label}</button>)}
            </div>
            <div role="tabpanel">
              {tab === 'jobs' && <><Button className="mb-4" variant="primary" icon="play" onClick={() => setConfirm({ kind: 'pipeline' })} disabled={!episode}>Lancer la production</Button><JobQueue projectId={project.id} /></>}
              {tab === 'narration' && (
                <div className="flex flex-col gap-3">
                  {episode?.scenes.map((scene) => {
                    const line = projectVoices.find((v) => v.sceneId === scene.id);
                    const lex = projectLexicon.filter((e) => applyLexicon(scene.text, [e]) !== scene.text);
                    return (
                      <div key={scene.id} className="panel-flat">
                        <div className="flex items-center justify-between gap-2"><span className="text-xs font-bold">Plan {scene.order}</span><Chip tone={line?.status === 'ready' ? 'ok' : 'warn'}>{line?.status === 'ready' ? 'Prêt' : 'À générer'}</Chip></div>
                        <p className="mt-1 text-sm">{lex.length ? applyLexicon(scene.text, projectLexicon) : scene.text}</p>
                        {line && <div className="mt-2"><Waveform line={line} /></div>}
                        <Button className="mt-2" small variant="ghost" icon="refresh" onClick={() => setConfirm({ kind: 'voice', id: scene.id })}>Régénérer cette ligne</Button>
                      </div>
                    );
                  })}
                </div>
              )}
              {tab === 'lexique' && (
                <div className="flex flex-col gap-3">
                  <p className="muted text-xs">Réécriture orthographique et IPA, appliquée à l'aperçu de narration.</p>
                  <div className="grid grid-cols-[1fr_1fr_1fr_auto] gap-1">
                    <input className="input" aria-label="Texte source" placeholder="corbeau" value={newLex.from} onChange={(e) => setNewLex({ ...newLex, from: e.target.value })} />
                    <input className="input" aria-label="Récriture" placeholder="cor-beau" value={newLex.to} onChange={(e) => setNewLex({ ...newLex, to: e.target.value })} />
                    <input className="input" aria-label="IPA" placeholder="/kɔʁbo/" value={newLex.ipa} onChange={(e) => setNewLex({ ...newLex, ipa: e.target.value })} />
                    <Button small variant="primary" icon="plus" aria-label="Ajouter au lexique" disabled={!newLex.from || !newLex.to} onClick={() => { addLexicon({ id: uid('lex'), projectId: project.id, ...newLex }); setNewLex({ from: '', to: '', ipa: '' }); }} />
                  </div>
                  <ul className="flex flex-col gap-1">
                    {projectLexicon.map((entry) => <li key={entry.id} className="flex items-center gap-2 rounded bg-[var(--surface-2)] px-2 py-1.5 text-xs"><span className="flex-1">{entry.from} → {entry.to}</span><span className="muted">{entry.ipa}</span><Button small variant="ghost" icon="x" aria-label="Supprimer l'entrée" onClick={() => deleteLexicon(entry.id)} /></li>)}
                  </ul>
                  {episode?.scenes[0] && <p className="panel-flat text-xs">Aperçu : {applyLexicon(episode.scenes[0].text, projectLexicon)}</p>}
                  <input ref={lexFileRef} type="file" accept=".json" className="hidden" onChange={(e) => { const file = e.target.files?.[0]; if (file) void readFileAsText(file).then((t) => { try { importLexicon(project.id, JSON.parse(t) as typeof projectLexicon); notify('success', 'Lexique importé'); } catch { notify('error', 'JSON invalide'); } }); e.target.value = ''; }} />
                  <div className="flex gap-2">
                    <Button small icon="upload" onClick={() => lexFileRef.current?.click()}>Importer</Button>
                    <Button small icon="download" onClick={() => downloadBlob(new Blob([JSON.stringify(projectLexicon, null, 2)], { type: 'application/json' }), `${project.id}-lexique.json`)}>Exporter</Button>
                  </div>
                </div>
              )}
              {tab === 'audio' && (
                <div className="flex flex-col gap-4">
                  <div className="panel-flat"><span className="section-title">Normalisation</span><p className="text-sm">Loudnorm cible : <strong>-16 LUFS</strong> · true peak -1,5 dBTP</p></div>
                  <Field label="Ducking de la musique sous la voix" htmlFor="ducking" hint={`${settings.duckingDb ?? -18} dB pendant la narration`}>
                    <input id="ducking" type="range" min={-30} max={-6} value={Number(settings.duckingDb ?? -18)} onChange={(e) => updateSetting('duckingDb', Number(e.target.value))} className="w-full accent-[var(--accent)]" />
                  </Field>
                  <div className="panel-flat"><span className="section-title">Chaîne simulée</span><ol className="list-inside list-decimal text-xs text-[var(--text-soft)]"><li>Voix Kokoro locale</li><li>Ducking automatique</li><li>Loudnorm -16 LUFS</li><li>Mixage AAC 192 kb/s</li></ol></div>
                </div>
              )}
              {tab === 'qa' && <QaPanel project={project} episode={episode} />}
            </div>
          </div>
        </section>
      </div>

      <Modal open={renderOpen} onClose={() => setRenderOpen(false)} title="Rendu du projet" description="Aperçu 9:16 et export simulé.">
        <div className="grid gap-6 sm:grid-cols-[300px_1fr]">
          <VideoPreview916 plans={plans} template={project.settings.subtitleTemplate} showSafeZone />
          <div>
            <p className="muted text-sm">1080×1920 · 30 fps · H.264/AAC · faststart</p>
            <div className="mt-3"><QaPanel project={project} episode={episode} /></div>
            <Button className="mt-4" variant="primary" icon="download" onClick={exportRender} disabled={!episode}>Exporter JSON + HTML</Button>
          </div>
        </div>
      </Modal>

      <ConfirmDialog
        open={confirm !== null}
        title={confirm?.kind === 'image' ? 'Régénérer cette image ?' : confirm?.kind === 'voice' ? 'Régénérer cette voix ?' : confirm?.kind === 'deleteImage' ? 'Supprimer cette image ?' : 'Lancer la production ?'}
        description={confirm?.kind === 'deleteImage' ? 'L’image sera retirée de la bibliothèque et des plans qui l’utilisent.' : 'Cette génération est simulée : aucun appel réseau et aucun coût réel.'}
        confirmLabel={confirm?.kind === 'deleteImage' ? 'Supprimer' : 'Confirmer'}
        danger={confirm?.kind === 'deleteImage'}
        onCancel={() => setConfirm(null)}
        onConfirm={doConfirm}
      >
        {confirm?.kind === 'pipeline' && episode && <p className="text-sm">Épisode sélectionné : <strong>{episode.title}</strong></p>}
      </ConfirmDialog>

      <div
        className="mt-4 rounded-lg border border-dashed border-[var(--border)] p-3 text-center text-xs text-[var(--muted)]"
        onDragOver={(e: DragEvent<HTMLDivElement>) => e.preventDefault()}
        onDrop={(e: DragEvent<HTMLDivElement>) => {
          e.preventDefault();
          const file = e.dataTransfer.files[0];
          if (file?.type.startsWith('image/')) {
            const reader = new FileReader();
            reader.onload = () => addImage({ id: uid('img'), projectId: project.id, url: String(reader.result), favorite: false, createdAt: Date.now() });
            reader.readAsDataURL(file);
          }
        }}
      >
        Glissez une image ici pour l’ajouter à la bibliothèque.
      </div>
    </div>
  );
}
