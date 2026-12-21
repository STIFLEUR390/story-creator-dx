import type { Episode, ImageAsset } from '../types';
import { useAppStore } from '../store/useAppStore';
import { Button } from './ui/Button';
import { Field } from './ui/Field';
import { Icon } from './ui/Icon';
import { computePlanCount } from '../lib/mock-ai';
import { platform } from '../lib/platform';

interface StoryboardEditorProps {
  projectId: string;
  episode: Episode;
  images: ImageAsset[];
  onRegenerate?: (sceneId: string) => void;
  compact?: boolean;
}

export function StoryboardEditor({ projectId, episode, images, onRegenerate, compact = false }: StoryboardEditorProps) {
  const updateScene = useAppStore((s) => s.updateScene);
  const deleteScene = useAppStore((s) => s.deleteScene);
  const moveScene = useAppStore((s) => s.moveScene);
  const reorderScene = useAppStore((s) => s.reorderScene);
  const addImage = useAppStore((s) => s.addImage);
  const scenes = [...episode.scenes].sort((a, b) => a.order - b.order);

  return (
    <div className="flex flex-col gap-3">
      {scenes.map((scene, index) => {
        const image = images.find((i) => i.id === scene.imageId);
        return (
          <article
            key={scene.id}
            className="panel animate-in"
            draggable
            onDragStart={(event) => event.dataTransfer.setData('text/plain', scene.id)}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault();
              const dragged = event.dataTransfer.getData('text/plain');
              if (dragged && dragged !== scene.id) reorderScene(projectId, episode.id, dragged, index);
            }}
          >
            <div className="flex flex-wrap items-center gap-2">
              <span className="grid h-7 w-7 place-items-center rounded-md bg-[var(--surface-3)] text-xs font-bold text-[var(--accent)]" title="Glisser pour réordonner">{scene.order}</span>
              <span className="muted text-xs">{computePlanCount(scene.durationSec)} plan(s) · {scene.durationSec} s</span>
              <div className="ml-auto flex items-center gap-1">
                <Button variant="ghost" small icon="up" aria-label="Monter la scène" disabled={index === 0} onClick={() => moveScene(projectId, episode.id, scene.id, -1)} />
                <Button variant="ghost" small icon="down" aria-label="Descendre la scène" disabled={index === scenes.length - 1} onClick={() => moveScene(projectId, episode.id, scene.id, 1)} />
                <Button variant="ghost" small icon="trash" aria-label="Supprimer la scène" onClick={() => deleteScene(projectId, episode.id, scene.id)} />
              </div>
            </div>
            <div className="mt-3 grid gap-3 sm:grid-cols-[110px_1fr]">
              <div>
                {image ? (
                  <img src={image.url} alt={`Vignette du plan ${scene.order}`} className="aspect-[9/16] w-full rounded-lg border border-[var(--border)] object-cover" />
                ) : (
                  <div className="grid aspect-[9/16] w-full place-items-center rounded-lg border border-dashed border-[var(--border)] text-center text-[11px] text-[var(--muted)]">Sans image</div>
                )}
                <div className="mt-2 flex gap-1">
                  <Button small variant="ghost" icon="refresh" aria-label="Régénérer l'image" onClick={() => onRegenerate ? onRegenerate(scene.id) : useAppStore.getState().regenerateSceneImage(projectId, scene.id)} />
                  <Button small variant="ghost" icon="upload" aria-label="Importer une image" onClick={async () => {
                    const picked = await platform.pickImageFile();
                    if (!picked) return;
                    const asset: ImageAsset = { id: `img_${Date.now().toString(36)}`, projectId, sceneId: scene.id, url: picked.dataUrl, favorite: false, createdAt: Date.now() };
                    addImage(asset);
                    updateScene(projectId, episode.id, scene.id, { imageId: asset.id });
                  }} />
                </div>
              </div>
              <div className="flex flex-col gap-2">
                <Field label={`Texte du plan ${scene.order}`} htmlFor={`scene-text-${scene.id}`}>
                  <textarea
                    id={`scene-text-${scene.id}`}
                    className="textarea min-h-[76px]"
                    value={scene.text}
                    onChange={(event) => updateScene(projectId, episode.id, scene.id, { text: event.target.value })}
                  />
                </Field>
                <div className="grid gap-2 sm:grid-cols-2">
                  <Field label="Durée (s)" htmlFor={`scene-duration-${scene.id}`}>
                    <input
                      id={`scene-duration-${scene.id}`}
                      className="input"
                      type="number"
                      min={0.5}
                      max={600}
                      step={0.5}
                      value={scene.durationSec}
                      onChange={(event) => {
                        const value = Number(event.target.value);
                        if (Number.isFinite(value) && value >= 0.5 && value <= 600) updateScene(projectId, episode.id, scene.id, { durationSec: value });
                      }}
                    />
                  </Field>
                  <Field label="Image du plan" htmlFor={`scene-image-${scene.id}`}>
                    <select
                      id={`scene-image-${scene.id}`}
                      className="select"
                      value={scene.imageId ?? ''}
                      onChange={(event) => updateScene(projectId, episode.id, scene.id, { imageId: event.target.value || undefined })}
                    >
                      <option value="">Aucune</option>
                      {images.map((img) => <option key={img.id} value={img.id}>{img.favorite ? '★ ' : ''}{img.sceneId ? `Plan ${img.sceneId.slice(-2)}` : 'Bibliothèque'} · {new Date(img.createdAt).toLocaleDateString('fr-FR')}</option>)}
                    </select>
                  </Field>
                </div>
                {!compact && (
                  <Field label="Prompt d'image" htmlFor={`scene-prompt-${scene.id}`}>
                    <input
                      id={`scene-prompt-${scene.id}`}
                      className="input"
                      value={scene.prompt ?? ''}
                      onChange={(event) => updateScene(projectId, episode.id, scene.id, { prompt: event.target.value })}
                    />
                  </Field>
                )}
              </div>
            </div>
          </article>
        );
      })}
      <Button variant="ghost" icon="plus" onClick={() => useAppStore.getState().addScene(projectId, episode.id)}>Ajouter une ligne</Button>
      {scenes.length === 0 && <p className="muted text-sm"><Icon name="info" /> Aucune scène. Ajoutez une ligne pour commencer le storyboard.</p>}
    </div>
  );
}
