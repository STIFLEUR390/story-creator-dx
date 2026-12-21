import { useMemo, useState, type DragEvent } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import type { AnimationMode, Episode, PlatformId, SubtitleTemplate } from '../../types';
import { useWizard } from '../../hooks/useWizard';
import { useAppStore } from '../../store/useAppStore';
import { Stepper } from '../../components/ui/Stepper';
import { Button } from '../../components/ui/Button';
import { Field } from '../../components/ui/Field';
import { Chip } from '../../components/ui/Chip';
import { Card } from '../../components/ui/Card';
import { ConfirmDialog } from '../../components/ConfirmDialog';
import { JobQueue } from '../../components/JobQueue';
import { VideoPreview916 } from '../../components/VideoPreview916';
import { useStudio } from '../../hooks/useStudio';
import { DEFAULT_STYLES } from '../../lib/defaults';
import { computePlanCount, estimateSpeechMs, wordCount } from '../../lib/mock-ai';
import { buildExportBundle } from '../../lib/export';
import { downloadBlob, readFileAsText } from '../../lib/utils';
import { platform } from '../../lib/platform';

const STEPS = ['Cadrage', 'Source', 'Scénario', 'Storyboard', 'Production', 'Rendu'];
const platformNames: Record<PlatformId, string> = { tiktok: 'TikTok', youtube: 'YouTube Shorts', instagram: 'Instagram Reels', facebook: 'Facebook Reels' };
const templateNames: Record<SubtitleTemplate, string> = { base: 'Base', surlignage: 'Surlignage', kinetique: 'Cinétique' };
const animationNames: Record<AnimationMode, string> = { kenburns: 'Ken Burns', xfade: 'Fondu enchaîné', cut: 'Coupe franche' };

type ConfirmKind = 'script' | 'images' | 'pipeline' | 'export' | null;

export function WizardPage() {
  const location = useLocation();
  const navigate = useNavigate();
  const initialSource = (location.state as { source?: string } | null)?.source ?? '';
  const wizard = useWizard(initialSource);
  const { step, setStep, source, setSource, config, patchConfig, episodes, updateEpisode, projectId, generate, finish } = wizard;
  const notify = useAppStore((s) => s.notify);
  const images = useAppStore((s) => s.images);
  const generateImagesForEpisode = useAppStore((s) => s.generateImagesForEpisode);
  const generateVoicesForEpisode = useAppStore((s) => s.generateVoicesForEpisode);
  const runPipeline = useAppStore((s) => s.runPipeline);
  const persistProject = useAppStore((s) => s.updateProject);
  const storedProject = useAppStore((s) => s.projects.find((p) => p.id === projectId));
  const [confirm, setConfirm] = useState<ConfirmKind>(null);
  const [selectedEpisodeIndex, setSelectedEpisodeIndex] = useState(0);
  const [error, setError] = useState('');
  const [dragging, setDragging] = useState(false);

  const displayEpisodes = step <= 2 ? episodes : (storedProject?.episodes ?? episodes);
  const activeEpisode = displayEpisodes[selectedEpisodeIndex] ?? displayEpisodes[0];
  const studio = useStudio(projectId);
  const plans = studio.plans;

  const estimates = useMemo(() => {
    const words = wordCount(source);
    const scenes = Math.max(1, Math.ceil(words / 9));
    const speech = Math.round(estimateSpeechMs(source) / 1000);
    const voiceCost = config.voiceMode === 'local' ? 0 : Math.max(0, words * 0.00002);
    return { scenes, speech, voiceCost, imageSec: scenes * 2, renderSec: scenes * 3, totalSec: speech + scenes * 5 };
  }, [config.voiceMode, source]);

  const canAdvance = [true, source.trim().length >= 20, episodes.length > 0 || displayEpisodes.length > 0, plans.length > 0, true, true][step] ?? false;

  const importText = async (file: File): Promise<void> => {
    if (!/\.(txt|md)$/i.test(file.name)) { notify('error', 'Utilisez un fichier .txt ou .md'); return; }
    setSource(await readFileAsText(file));
    notify('success', `Texte chargé depuis ${file.name}`);
  };

  const saveToStudio = (): void => {
    if (projectId) persistProject(projectId, { episodes: displayEpisodes, status: 'review', platforms: config.platforms });
  };

  const next = (): void => {
    if (!canAdvance) { setError('Complétez cette étape avant de continuer.'); return; }
    if (step === 2) saveToStudio();
    setError('');
    setStep(Math.min(STEPS.length - 1, step + 1));
  };

  const doConfirm = (): void => {
    if (confirm === 'script') {
      const count = generate();
      if (!count) notify('error', 'Ajoutez au moins 20 mots dans l’étape Source');
      else setStep(3);
    }
    if (confirm === 'images' && projectId) {
      for (const ep of displayEpisodes) generateImagesForEpisode(projectId, ep.id);
      notify('success', 'Vignettes générées');
    }
    if (confirm === 'pipeline' && projectId && activeEpisode) runPipeline(projectId, activeEpisode.id);
    if (confirm === 'export' && storedProject && activeEpisode) {
      const bundle = buildExportBundle(storedProject, activeEpisode, images);
      downloadBlob(bundle.json, `${bundle.baseName}.json`);
      downloadBlob(bundle.html, `${bundle.baseName}.html`);
      notify('success', `Export prêt : ${bundle.meta.variants.length} variante(s)`);
    }
    setConfirm(null);
  };

  const updateSceneLocal = (episodeId: string, sceneId: string, patch: Partial<Episode['scenes'][number]>): void => {
    const ep = episodes.find((e) => e.id === episodeId);
    if (ep) updateEpisode(episodeId, { scenes: ep.scenes.map((s) => (s.id === sceneId ? { ...s, ...patch } : s)) });
  };

  return (
    <div className="mx-auto max-w-[1280px]">
      <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1>Assistant de création</h1>
          <p className="muted mt-1 text-sm">Du récit à l'épisode vertical, sans quitter cet appareil.</p>
        </div>
        <div className="flex gap-2">
          <Button variant="ghost" icon="grid" onClick={() => navigate('/')}>Tableau de bord</Button>
          <Button variant="primary" icon="right" onClick={() => { saveToStudio(); navigate('/studio'); }} disabled={!projectId}>Enregistrer dans l'atelier</Button>
        </div>
      </div>

      <div className="panel mb-6"><Stepper steps={STEPS} current={step} onSelect={(i) => { if (i <= step || canAdvance) { setError(''); setStep(i); } }} /></div>

      {error && <p className="mb-4 rounded-lg border border-[var(--danger)]/40 bg-[var(--danger)]/10 p-3 text-sm text-[var(--danger)]" role="alert">{error}</p>}

      <Card className="panel min-h-[420px] p-6">
        {step === 0 && (
          <div className="animate-in">
            <h2 className="mb-1">1. Cadrage</h2>
            <p className="muted mb-6 text-sm">Définissez le format, le style et les options de production.</p>
            <div className="grid gap-6 lg:grid-cols-2">
              <div className="flex flex-col gap-5">
                <Field label="Titre du projet" htmlFor="wiz-title">
                  <input id="wiz-title" className="input" placeholder="Ex. Le Corbeau et le Renard" value={config.title} onChange={(e) => patchConfig({ title: e.target.value })} />
                </Field>
                <fieldset>
                  <legend className="label">Plateformes (plusieurs possibles)</legend>
                  <div className="flex flex-wrap gap-2">
                    {(Object.keys(platformNames) as PlatformId[]).map((id) => (
                      <label key={id} className={`flex cursor-pointer items-center gap-2 rounded-lg border px-3 py-2 text-sm ${config.platforms.includes(id) ? 'border-[var(--accent)] bg-[color-mix(in_srgb,var(--accent)_12%,transparent)]' : 'border-[var(--border)]'}`}>
                        <input type="checkbox" checked={config.platforms.includes(id)} onChange={() => patchConfig({ platforms: config.platforms.includes(id) ? config.platforms.filter((p) => p !== id) : [...config.platforms, id] })} />
                        {platformNames[id]}
                      </label>
                    ))}
                  </div>
                </fieldset>
                <Field label="Durée cible par épisode" htmlFor="wiz-duration">
                  <div className="flex flex-wrap gap-2" id="wiz-duration">
                    {[15, 30, 60, 90].map((d) => <Button key={d} small variant={config.durationTarget === d ? 'primary' : 'default'} onClick={() => patchConfig({ durationTarget: d })}>{d} s</Button>)}
                  </div>
                </Field>
                <Field label="Style visuel" htmlFor="wiz-style">
                  <select id="wiz-style" className="select" value={config.stylePresetId} onChange={(e) => patchConfig({ stylePresetId: e.target.value, stylePrompt: DEFAULT_STYLES.find((s) => s.id === e.target.value)?.prompt ?? config.stylePrompt })}>
                    {DEFAULT_STYLES.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                  </select>
                </Field>
                <Field label="Phrase de style (éditable)" htmlFor="wiz-style-prompt">
                  <input id="wiz-style-prompt" className="input" value={config.stylePrompt} onChange={(e) => patchConfig({ stylePrompt: e.target.value })} />
                </Field>
              </div>
              <div className="flex flex-col gap-5">
                <fieldset>
                  <legend className="label">Animations</legend>
                  <div className="flex flex-wrap gap-2">
                    {(Object.keys(animationNames) as AnimationMode[]).map((mode) => (
                      <label key={mode} className="flex cursor-pointer items-center gap-2 text-sm">
                        <input type="checkbox" checked={config.animations.includes(mode)} onChange={() => patchConfig({ animations: config.animations.includes(mode) ? config.animations.filter((a) => a !== mode) : [...config.animations, mode] })} />
                        {animationNames[mode]}
                      </label>
                    ))}
                  </div>
                </fieldset>
                <Field label="Voix" htmlFor="wiz-voice">
                  <select id="wiz-voice" className="select" value={config.voiceMode} onChange={(e) => patchConfig({ voiceMode: e.target.value as 'local' | 'cloud' })}>
                    <option value="local">Kokoro local (hors ligne) — 0 €</option>
                    <option value="cloud">Fournisseur cloud (secours) — ~0,02 €/1 000 mots</option>
                  </select>
                </Field>
                <Field label="Sous-titres" htmlFor="wiz-subs">
                  <select id="wiz-subs" className="select" value={config.subtitleTemplate} onChange={(e) => patchConfig({ subtitleTemplate: e.target.value as SubtitleTemplate })}>
                    {(Object.keys(templateNames) as SubtitleTemplate[]).map((t) => <option key={t} value={t}>{templateNames[t]}</option>)}
                  </select>
                </Field>
                <Field label="Musique" htmlFor="wiz-music">
                  <select id="wiz-music" className="select" value={config.music} onChange={(e) => patchConfig({ music: e.target.value })}>
                    <option>Nappe synthétique douce</option>
                    <option>Ambiance boisée</option>
                    <option>Sans musique</option>
                  </select>
                </Field>
                <div className="panel-flat">
                  <span className="section-title">Estimation</span>
                  <div className="grid grid-cols-2 gap-y-1 text-sm">
                    <span className="muted">Voix {config.voiceMode === 'local' ? 'locale' : 'cloud'}</span><span>~{estimates.speech} s · {config.voiceMode === 'local' ? '0 €' : `${estimates.voiceCost.toFixed(3)} €`}</span>
                    <span className="muted">Images</span><span>~{estimates.imageSec} s · 0 €</span>
                    <span className="muted">Rendu</span><span>~{estimates.renderSec} s · 0 €</span>
                    <span className="muted">Total</span><span className="font-semibold text-[var(--accent)]">~{estimates.totalSec} s · {config.voiceMode === 'local' ? '0 €' : `${estimates.voiceCost.toFixed(3)} €`}</span>
                  </div>
                  <p className="hint">Estimations indicatives du prototype ; aucun appel réseau ni paiement réel.</p>
                </div>
              </div>
            </div>
          </div>
        )}

        {step === 1 && (
          <div className="animate-in">
            <h2 className="mb-1">2. Source du récit</h2>
            <p className="muted mb-6 text-sm">Collez votre conte ou déposez un fichier .txt / .md.</p>
            <Field label="Texte source" htmlFor="wiz-source" hint="Minimum 20 caractères. Le découpage est déterministe : le même texte donne toujours le même scénario.">
              <textarea id="wiz-source" className="textarea min-h-[260px]" value={source} onChange={(e) => setSource(e.target.value)} placeholder="Il était une fois…" />
            </Field>
            <div className="mt-4 flex flex-wrap items-center gap-3">
              <Button icon="upload" onClick={async () => { const picked = await platform.pickTextFile(); if (picked) setSource(picked.text); }}>Importer un fichier</Button>
              <div
                className={`flex-1 rounded-lg border border-dashed px-4 py-3 text-center text-sm ${dragging ? 'border-[var(--accent)] text-[var(--accent)]' : 'border-[var(--border)] text-[var(--muted)]'}`}
                onDragOver={(e) => { e.preventDefault(); setDragging(true); }}
                onDragLeave={() => setDragging(false)}
                onDrop={(e: DragEvent<HTMLDivElement>) => { e.preventDefault(); setDragging(false); const file = e.dataTransfer.files[0]; if (file) void importText(file); }}
              >
                Glissez un fichier .txt ou .md ici
              </div>
              <div className="flex gap-4 text-sm">
                <span><strong>{source.length}</strong> <span className="muted">caractères</span></span>
                <span><strong>{wordCount(source)}</strong> <span className="muted">mots</span></span>
                <span><strong>~{Math.round(estimateSpeechMs(source) / 1000)} s</strong> <span className="muted">de lecture</span></span>
              </div>
            </div>
          </div>
        )}

        {step === 2 && (
          <div className="animate-in">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div><h2>3. Scénario généré</h2><p className="muted text-sm">Découpage simulé, entièrement éditable.</p></div>
              <Button variant="primary" icon="sparkles" onClick={() => setConfirm('script')}>{displayEpisodes.length ? 'Régénérer' : 'Générer le scénario'}</Button>
            </div>
            {displayEpisodes.length === 0 ? (
              <div className="grid min-h-[240px] place-items-center rounded-lg border border-dashed border-[var(--border)] text-center text-sm text-[var(--muted)]">Générez un scénario à partir du texte source.</div>
            ) : (
              <div className="flex flex-col gap-5">
                {displayEpisodes.map((ep, epIndex) => (
                  <section key={ep.id} className="panel-flat">
                    <div className="mb-3 flex items-center gap-2">
                      <Chip tone="accent">Épisode {epIndex + 1}</Chip>
                      <input className="input max-w-md" value={ep.title} onChange={(e) => updateEpisode(ep.id, { title: e.target.value })} aria-label="Titre de l'épisode" />
                      <span className="muted ml-auto text-xs">{ep.scenes.length} scènes · {ep.scenes.reduce((s, x) => s + x.durationSec, 0).toFixed(0)} s</span>
                    </div>
                    <ol className="flex flex-col gap-2">
                      {ep.scenes.map((scene, index) => (
                        <li key={scene.id} className="flex flex-col gap-2 rounded-lg bg-[var(--surface)] p-3 sm:flex-row sm:items-start">
                          <span className="grid h-7 w-7 shrink-0 place-items-center rounded bg-[var(--surface-3)] text-xs font-bold text-[var(--accent)]">{index + 1}</span>
                          <textarea className="textarea min-h-[56px] flex-1" value={scene.text} onChange={(e) => updateSceneLocal(ep.id, scene.id, { text: e.target.value })} aria-label={`Texte de la ligne ${index + 1}`} />
                          <input className="input w-24" type="number" min={0.5} step={0.5} value={scene.durationSec} onChange={(e) => updateSceneLocal(ep.id, scene.id, { durationSec: Number(e.target.value) })} aria-label={`Durée de la ligne ${index + 1}`} />
                          <Button variant="ghost" icon="trash" aria-label="Supprimer la ligne" onClick={() => updateEpisode(ep.id, { scenes: ep.scenes.filter((s) => s.id !== scene.id) })} />
                        </li>
                      ))}
                    </ol>
                    <Button className="mt-3" small variant="ghost" icon="plus" onClick={() => updateEpisode(ep.id, { scenes: [...ep.scenes, { id: `line_${Date.now()}`, order: ep.scenes.length + 1, text: 'Nouvelle ligne', durationSec: 4, subtitles: [] }] })}>Ajouter une ligne</Button>
                  </section>
                ))}
              </div>
            )}
          </div>
        )}

        {step === 3 && (
          <div className="animate-in">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div><h2>4. Storyboard</h2><p className="muted text-sm">Un plan toutes les 3,6 s : durée ÷ 3,6, arrondi vers le haut.</p></div>
              <Button variant="primary" icon="image" onClick={() => setConfirm('images')} disabled={!displayEpisodes.length}>Générer les vignettes</Button>
            </div>
            <div className="mb-4 flex flex-wrap gap-2">
              {displayEpisodes.map((ep, index) => <Button key={ep.id} small variant={index === selectedEpisodeIndex ? 'primary' : 'default'} onClick={() => setSelectedEpisodeIndex(index)}>{ep.title}</Button>)}
            </div>
            {displayEpisodes.length === 0 ? <p className="muted text-sm">Générez d'abord un scénario.</p> : (
              <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
                {[...(activeEpisode?.scenes ?? [])].sort((a, b) => a.order - b.order).flatMap((scene) => {
                  const asset = images.find((i) => i.sceneId === scene.id);
                  const count = computePlanCount(scene.durationSec);
                  return Array.from({ length: count }, (_, i) => (
                    <div key={`${scene.id}-${i}`} className="panel-flat">
                      {asset ? <img src={asset.url} alt={`Plan ${scene.order}.${i + 1}`} className="aspect-[9/16] w-full rounded-lg object-cover" /> : <div className="grid aspect-[9/16] place-items-center rounded-lg bg-[var(--surface-3)] text-xs text-[var(--muted)]">À générer</div>}
                      <div className="mt-2 flex justify-between text-xs"><span className="font-semibold">Plan {scene.order}.{i + 1}</span><span className="muted">{(scene.durationSec / count).toFixed(1)} s</span></div>
                      <p className="muted mt-1 line-clamp-2 text-xs">{scene.text}</p>
                    </div>
                  ));
                })}
              </div>
            )}
          </div>
        )}

        {step === 4 && (
          <div className="animate-in">
            <h2 className="mb-1">5. Production</h2>
            <p className="muted mb-5 text-sm">File simulée : voix → images → bande son → rendu. Chaque lancement demande confirmation.</p>
            <div className="mb-5 flex flex-wrap items-center gap-3">
              <Button variant="primary" icon="play" onClick={() => setConfirm('pipeline')} disabled={!projectId || !activeEpisode}>Lancer la production</Button>
              <span className="muted text-xs">Annulation effective via AbortController · reprise disponible</span>
            </div>
            <JobQueue projectId={projectId ?? undefined} />
          </div>
        )}

        {step === 5 && (
          <div className="animate-in">
            <h2 className="mb-1">6. Rendu & export</h2>
            <p className="muted mb-5 text-sm">Aperçu 9:16 séquençant les plans avec sous-titres. L'export produit un manifeste JSON et un HTML autonome.</p>
            <div className="grid gap-6 lg:grid-cols-[360px_1fr]">
              <VideoPreview916 plans={plans} template={config.subtitleTemplate} animation={config.animations[0] ?? 'kenburns'} showSafeZone />
              <div>
                <div className="panel-flat">
                  <span className="section-title">Variantes de plateforme</span>
                  <ul className="flex flex-col gap-2 text-sm">
                    {config.platforms.map((p) => <li key={p} className="flex items-center justify-between gap-2"><span>{platformNames[p]}</span><Chip tone="ok">1080×1920 · 30 fps · H.264/AAC</Chip></li>)}
                  </ul>
                </div>
                <div className="mt-4 flex flex-wrap gap-2">
                  <Button variant="primary" icon="download" onClick={() => setConfirm('export')} disabled={!storedProject || !activeEpisode}>Exporter</Button>
                  <Button icon="film" onClick={() => { saveToStudio(); navigate('/studio'); }}>Ouvrir dans l'atelier</Button>
                </div>
                {!plans.length && <p className="muted mt-4 text-sm">Aucun plan à prévisualiser. Générez les vignettes à l'étape 4.</p>}
              </div>
            </div>
          </div>
        )}
      </Card>

      <div className="mt-5 flex items-center justify-between gap-3">
        <Button icon="left" disabled={step === 0} onClick={() => setStep(step - 1)}>Précédent</Button>
        <span className="muted text-xs">Étape {step + 1} sur {STEPS.length}</span>
        <Button variant="primary" icon="right" disabled={step === STEPS.length - 1 || !canAdvance} onClick={next}>Suivant</Button>
      </div>

      <ConfirmDialog
        open={confirm !== null}
        title={confirm === 'script' ? 'Générer le scénario ?' : confirm === 'images' ? 'Générer les vignettes ?' : confirm === 'pipeline' ? 'Lancer la production ?' : 'Exporter le rendu ?'}
        description={confirm === 'script' ? 'Le découpage actuel sera remplacé par une génération déterministe à partir du texte source.' : confirm === 'images' ? 'Les vignettes manquantes seront créées en SVG déterministe et mises en cache.' : confirm === 'pipeline' ? 'Quatre jobs simulés seront lancés séquentiellement. Vous pourrez les annuler à tout moment.' : 'Deux fichiers seront téléchargés : un manifeste JSON et un aperçu HTML autonome.'}
        confirmLabel={confirm === 'script' ? 'Générer' : confirm === 'images' ? 'Générer' : confirm === 'pipeline' ? 'Lancer' : 'Exporter'}
        onCancel={() => setConfirm(null)}
        onConfirm={doConfirm}
      >
        {confirm === 'pipeline' && <p className="text-sm">Épisode : <strong>{activeEpisode?.title}</strong><br />Durée cible : {config.durationTarget} s · Voix : {config.voiceMode === 'local' ? 'locale (0 €)' : 'cloud'}</p>}
        {confirm === 'export' && <p className="text-sm">Aperçu HTML lisible hors ligne, sans dépendance réseau.</p>}
      </ConfirmDialog>
    </div>
  );
}
