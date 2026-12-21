import { hashString } from './mock-ai';

const cache = new Map<string, string>();

function escapeXml(value: string): string {
  return value.replace(/[<>&"']/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;', "'": '&apos;' })[c] ?? c);
}

/** Placeholder SVG déterministe : même prompt + même numéro = même image. */
export function generateImageDataUrl(prompt: string, sceneNumber: number, palette = 'cinema'): string {
  const key = `${hashString(prompt)}:${sceneNumber}:${palette}`;
  const cached = cache.get(key);
  if (cached) return cached;

  const hash = hashString(`${prompt}|${sceneNumber}`);
  const hue = hash % 360;
  const hue2 = (hue + 45 + (hash % 40)) % 360;
  const motif = hash % 4;
  const angle = hash % 180;
  const paletteHue = palette === 'afrique' ? (hue + 120) % 360 : hue;
  const shapes = [
    `<circle cx="135" cy="200" r="96" fill="url(#g2)" opacity=".55"/><circle cx="210" cy="330" r="70" fill="none" stroke="#ffffff" stroke-opacity=".18" stroke-width="2"/>`,
    `<path d="M0 380 L135 90 L270 380 Z" fill="url(#g2)" opacity=".5"/><rect x="42" y="300" width="186" height="2" fill="#fff" opacity=".2"/>`,
    `<rect x="34" y="120" width="202" height="260" rx="8" fill="url(#g2)" opacity=".45" transform="rotate(${angle % 12} 135 250)"/><circle cx="135" cy="250" r="46" fill="#0b1014" opacity=".35"/>`,
    `<ellipse cx="135" cy="250" rx="118" ry="72" fill="url(#g2)" opacity=".5" transform="rotate(${angle % 30 - 15} 135 250)"/><path d="M18 250 H252" stroke="#fff" stroke-opacity=".2" stroke-width="2"/>`,
  ][motif] ?? '';

  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 270 480" width="270" height="480" role="img" aria-label="Vignette de plan ${sceneNumber}">
  <defs>
    <linearGradient id="g1" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="hsl(${paletteHue} 38% 16%)"/>
      <stop offset="1" stop-color="hsl(${hue2} 32% 7%)"/>
    </linearGradient>
    <linearGradient id="g2" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="hsl(${hue2} 72% 62%)"/>
      <stop offset="1" stop-color="hsl(${hue} 55% 32%)"/>
    </linearGradient>
  </defs>
  <rect width="270" height="480" fill="url(#g1)"/>
  ${shapes}
  <rect x="0" y="0" width="270" height="480" fill="none" stroke="#ffffff" stroke-opacity=".07" stroke-width="2"/>
  <g font-family="system-ui, sans-serif" fill="#ffffff">
    <text x="22" y="42" font-size="15" font-weight="700" opacity=".85">PLAN ${String(sceneNumber).padStart(2, '0')}</text>
    <text x="22" y="462" font-size="11" opacity=".5">${escapeXml(palette.toUpperCase())} · 9:16</text>
  </g>
</svg>`;
  const url = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  cache.set(key, url);
  return url;
}

export function getCachedImageUrl(prompt: string, sceneNumber: number, palette = 'cinema'): string | undefined {
  return cache.get(`${hashString(prompt)}:${sceneNumber}:${palette}`);
}

export function clearImageCache(): void {
  cache.clear();
}

export function imageCacheSize(): number {
  return cache.size;
}
