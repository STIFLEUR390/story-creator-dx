import type { Episode, ImageAsset, Project, ScenePlan } from '../types';
import { escapeHtml, slugify } from './utils';

export interface ExportBundle {
  json: Blob;
  html: Blob;
  baseName: string;
  meta: { width: number; height: number; fps: number; codec: string; audio: string; durationSec: number; variants: string[] };
}

export function collectPlans(project: Project, episode: Episode, images: ImageAsset[]): ScenePlan[] {
  const plans: ScenePlan[] = [];
  for (const scene of [...episode.scenes].sort((a, b) => a.order - b.order)) {
    const image = images.find((i) => i.id === scene.imageId) ?? images.find((i) => i.sceneId === scene.id);
    const count = Math.max(1, Math.ceil(scene.durationSec / 3.6));
    for (let i = 0; i < count; i += 1) {
      plans.push({
        sceneId: scene.id,
        sceneOrder: scene.order,
        imageId: image?.id ?? '',
        imageUrl: image?.url ?? '',
        durationSec: scene.durationSec / count,
        text: scene.text,
      });
    }
  }
  return plans;
}

function renderHtml(project: Project, episode: Episode, plans: ScenePlan[], subtitles: { text: string }[]): string {
  const slides = plans
    .map(
      (plan, index) => `<div class="shot" data-index="${index}" style="--i:${index}">
  ${plan.imageUrl ? `<img src="${escapeHtml(plan.imageUrl)}" alt="Plan ${index + 1}">` : '<div class="missing">Image manquante</div>'}
  <div class="caption" data-caption="${index}"></div>
</div>`,
    )
    .join('\n');

  return `<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${escapeHtml(project.title)} — ${escapeHtml(episode.title)}</title>
<style>
  :root { color-scheme: dark; font-family: system-ui, sans-serif; }
  body { margin:0; background:#0b1014; color:#e7edf2; display:grid; min-height:100vh; place-items:center; padding:24px; }
  .wrap { width:min(100%,420px); }
  .head { display:flex; justify-content:space-between; align-items:baseline; margin-bottom:12px; gap:12px; }
  h1 { font-size:16px; margin:0; } .meta { font-size:12px; color:#8ca0ad; }
  .stage { position:relative; aspect-ratio:9/16; background:#05090c; overflow:hidden; border-radius:12px; border:1px solid #22303a; }
  .shot { position:absolute; inset:0; opacity:0; transition:opacity .35s ease; }
  .shot.active { opacity:1; }
  .shot img { width:100%; height:100%; object-fit:cover; display:block; }
  .missing { display:grid; place-items:center; height:100%; color:#8ca0ad; }
  .caption { position:absolute; left:8%; right:8%; bottom:12%; text-align:center; font-weight:650; font-size:18px; text-shadow:0 2px 8px #000; }
  .caption mark { background:#5eead4; color:#06110f; padding:0 4px; border-radius:3px; }
  .bar { display:flex; gap:8px; align-items:center; margin-top:12px; }
  button { background:#16232b; color:#e7edf2; border:1px solid #2a3d48; border-radius:8px; padding:8px 12px; cursor:pointer; }
  button:focus-visible { outline:2px solid #5eead4; outline-offset:2px; }
  .progress { flex:1; height:4px; background:#22303a; border-radius:99px; overflow:hidden; }
  .progress > i { display:block; height:100%; width:0; background:#5eead4; }
  @media (prefers-reduced-motion: reduce) { .shot { transition:none; } }
</style></head><body>
<div class="wrap">
  <div class="head"><h1>${escapeHtml(episode.title)}</h1><span class="meta">${plans.length} plans · 1080×1920 · 30 fps</span></div>
  <div class="stage" id="stage">${slides}</div>
  <div class="bar"><button id="toggle" type="button">▶ Lecture</button><div class="progress"><i id="bar"></i></div></div>
</div>
<script>
  const lines = ${JSON.stringify(subtitles.map((s) => s.text))};
  const template = ${JSON.stringify(project.settings.subtitleTemplate)};
  const shots = [...document.querySelectorAll('.shot')];
  let index = 0, timer = null;
  const toggle = document.getElementById('toggle');
  const bar = document.getElementById('bar');
  function captionNode(text) {
    const cap = document.createElement('div');
    if (template === 'surlignage') {
      const mark = document.createElement('mark'); mark.textContent = text; cap.append(mark);
    } else if (template === 'kinetique') {
      text.split(' ').forEach((word, k) => {
        const mark = document.createElement('mark');
        mark.textContent = word; mark.style.display = 'inline-block'; mark.style.animationDelay = (k * 120) + 'ms';
        cap.append(mark, ' ');
      });
    } else { cap.textContent = text; }
    return cap;
  }
  function show(i) {
    if (!shots.length) return;
    index = i % shots.length;
    shots.forEach((s, n) => s.classList.toggle('active', n === index));
    const cap = shots[index].querySelector('.caption');
    cap.replaceChildren();
    if (lines[index]) cap.append(captionNode(lines[index]));
    bar.style.width = ((index + 1) / shots.length * 100) + '%';
  }
  function tick() { show(index + 1); timer = setTimeout(tick, 3600); }
  toggle.addEventListener('click', () => {
    if (timer) { clearTimeout(timer); timer = null; toggle.textContent = '▶ Lecture'; }
    else { toggle.textContent = '❚❚ Pause'; tick(); }
  });
  show(0);
</script></body></html>`;
}

export function buildExportBundle(project: Project, episode: Episode, images: ImageAsset[]): ExportBundle {
  const plans = collectPlans(project, episode, images);
  const subtitles = plans.map((p) => ({ startMs: 0, endMs: 3600, text: p.text }));
  const baseName = `${slugify(project.title)}-${slugify(episode.title)}`;
  const manifest = {
    format: 'story-creator-render/v1',
    generator: 'Story Creator (simulation locale)',
    project: { id: project.id, title: project.title, platforms: project.platforms },
    episode: { id: episode.id, title: episode.title },
    video: { width: project.settings.width, height: project.settings.height, fps: project.settings.fps, codec: 'H.264', audio: 'AAC', faststart: true, bitrateMbps: 8 },
    plans,
    subtitles,
    qa: { blackFrames: 0, frozenFrames: 0, silences: 0, safeZones: true },
    disclaimer: 'Rendu simulé : aucune vidéo réelle n’a été encodée.',
  };
  return {
    json: new Blob([JSON.stringify(manifest, null, 2)], { type: 'application/json' }),
    html: new Blob([renderHtml(project, episode, plans, subtitles)], { type: 'text/html' }),
    baseName,
    meta: {
      width: project.settings.width,
      height: project.settings.height,
      fps: project.settings.fps,
      codec: 'H.264/AAC',
      audio: 'AAC',
      durationSec: Math.round(plans.reduce((sum, p) => sum + p.durationSec, 0)),
      variants: project.platforms.map((p) => `${p}:${project.settings.width}x${project.settings.height}@${project.settings.fps}`),
    },
  };
}
