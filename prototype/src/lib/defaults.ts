import type { PlatformPreset, ProviderProfile, StylePreset, VoiceProfile } from '../types';

export const DEFAULT_STYLES: StylePreset[] = [
  { id: 'african-cinema', name: 'Peinture africaine cinématographique', prompt: 'Peinture africaine cinématographique, touches épaisses, lumière dorée', suffix: 'Aucun objet moderne, aucun anachronisme, grain de film subtil.' },
  { id: 'photoreal', name: 'Photoréalisme', prompt: 'Photoréalisme, objectif 35 mm, lumière naturelle', suffix: 'Aucun objet moderne, cohérence vestimentaire et architecturale.' },
  { id: 'estampe', name: 'Estampe', prompt: 'Estampe en bois, aplats contrastés, papier texturé', suffix: 'Pas de perspective moderniste, palette limitée.' },
  { id: 'aquarelle', name: 'Aquarelle', prompt: 'Aquarelle douce, lavis translucides, contours lubrifiés', suffix: 'Aucun détail technologique, lumière diffuse.' },
  { id: 'animation2d', name: 'Animation 2D', prompt: 'Animation 2D, aplats nets, ombres portées simples', suffix: 'Style intemporel, aucun élément contemporain.' },
];

export const DEFAULT_PROVIDERS: ProviderProfile[] = [
  { id: 'freellmapi', name: 'FreeLLMAPI (prioritaire)', baseUrl: 'https://api.freellmapi.example/v1', model: 'llama-3.1-70b', enabled: true },
  { id: 'openrouter', name: 'OpenRouter (secours)', baseUrl: 'https://openrouter.ai/api/v1', model: 'meta-llama/llama-3.1-70b-instruct', enabled: true },
];

export const DEFAULT_VOICES: VoiceProfile[] = [
  { id: 'piper-fr-lora', name: 'Piper FR — Lora', locale: 'fr-FR', kind: 'local', hash: 'a91f4c2e', sizeMb: 63 },
  { id: 'piper-fr-siwis', name: 'Piper FR — Siwis', locale: 'fr-FR', kind: 'local', hash: 'd3b07a19', sizeMb: 61 },
  { id: 'cloud-fr-nova', name: 'FR Nova (cloud)', locale: 'fr-FR', kind: 'cloud', hash: 'cc12e907', sizeMb: 0 },
];

export const DEFAULT_PLATFORMS: PlatformPreset[] = [
  { id: 'tiktok', name: 'TikTok', width: 1080, height: 1920, fps: 30, bitrateMbps: 8, maxDurationSec: 90, safeZonePct: 12 },
  { id: 'youtube', name: 'YouTube Shorts', width: 1080, height: 1920, fps: 30, bitrateMbps: 8, maxDurationSec: 60, safeZonePct: 10 },
  { id: 'instagram', name: 'Instagram Reels', width: 1080, height: 1920, fps: 30, bitrateMbps: 8, maxDurationSec: 90, safeZonePct: 12 },
  { id: 'facebook', name: 'Facebook Reels', width: 1080, height: 1920, fps: 30, bitrateMbps: 8, maxDurationSec: 90, safeZonePct: 12 },
];

export const DEFAULT_SETTINGS: Record<string, unknown> = {
  seeded: false,
  theme: 'dark',
  lang: 'fr',
  animationsEnabled: true,
  notificationsEnabled: false,
  updateChannel: 'stable',
  duckingDb: -18,
  loudnormLufs: -16,
  providers: DEFAULT_PROVIDERS,
  styles: DEFAULT_STYLES,
  voices: DEFAULT_VOICES,
  platforms: DEFAULT_PLATFORMS,
};

export const DEMO_SOURCE = `Maître Corbeau, sur un arbre perché, tenait en son bec un fromage. Maître Renard, par l'odeur alléché, lui tint à peu près ce langage : « Et bonjour, Monsieur du Corbeau. Que vous êtes joli ! Que vous me semblez beau ! Sans mentir, si votre ramage se rapporte à votre plumage, vous êtes le Phénix des hôtes de ces bois. » À ces mots le Corbeau ne se sent pas de joie ; et, pour montrer sa belle voix, il ouvre un large bec, laisse tomber sa proie. Le Renard s'en saisit, et dit : « Mon bon Monsieur, apprenez que tout flatteur vit aux dépens de celui qui l'écoute : cette leçon vaut bien un fromage, sans doute. » Le Corbeau, honteux et confus, jura, mais un peu tard, qu'on ne le prendrait plus.`;
