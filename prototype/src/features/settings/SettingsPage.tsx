import { useEffect, useRef, useState } from 'react';
import type { PlatformPreset, ProviderProfile, StylePreset, VoiceProfile } from '../../types';
import { useSettings } from '../../hooks/useSettings';
import { useAppStore } from '../../store/useAppStore';
import { Button } from '../../components/ui/Button';
import { Chip } from '../../components/ui/Chip';
import { Field } from '../../components/ui/Field';
import { Icon, type IconName } from '../../components/ui/Icon';
import { Modal } from '../../components/ui/Modal';
import { ProgressBar } from '../../components/ui/Progress';
import { DEFAULT_PLATFORMS, DEFAULT_PROVIDERS, DEFAULT_STYLES, DEFAULT_VOICES } from '../../lib/defaults';
import { keyringList } from '../../lib/db';
import { platform } from '../../lib/platform';
import { generateImageDataUrl } from '../../lib/mock-images';
import { createMockAudioDataUrl } from '../../lib/mock-voice';
import { maskSecret } from '../../lib/redaction';
import { uid } from '../../lib/utils';

type SettingsTab = 'providers' | 'styles' | 'voices' | 'platforms' | 'preferences' | 'diagnostics' | 'samples' | 'notifications' | 'updates';
const tabs: { id: SettingsTab; label: string; icon: IconName }[] = [
  { id: 'providers', label: 'Fournisseurs IA', icon: 'key' },
  { id: 'styles', label: 'Styles', icon: 'sparkles' },
  { id: 'voices', label: 'Voix', icon: 'mic' },
  { id: 'platforms', label: 'Plateformes', icon: 'monitor' },
  { id: 'preferences', label: 'Préférences', icon: 'sliders' },
  { id: 'diagnostics', label: 'Diagnostics', icon: 'shield' },
  { id: 'samples', label: 'Échantillons', icon: 'eye' },
  { id: 'notifications', label: 'Notifications', icon: 'info' },
  { id: 'updates', label: 'Mises à jour', icon: 'refresh' },
];

export function SettingsPage() {
  const { settings, updateSetting, theme, lang, animationsEnabled, notificationsEnabled, styles, providers, voices, platforms } = useSettings();
  const notify = useAppStore((s) => s.notify);
  const [tab, setTab] = useState<SettingsTab>('providers');
  const [keys, setKeys] = useState<Record<string, string>>({});
  const [downloads, setDownloads] = useState<Record<string, number>>({});
  const [tested, setTested] = useState(false);
  const [sample, setSample] = useState<{ kind: string; content: string } | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const abortRef = useRef<Record<string, AbortController>>({});

  useEffect(() => {
    void keyringList().then((entries) => {
      const masked: Record<string, string> = {};
      for (const entry of entries) masked[entry.id] = maskSecret(entry.value);
      setKeys(masked);
    });
  }, []);

  const saveKey = async (profile: ProviderProfile, value: string): Promise<void> => {
    if (!value) return;
    await platform.keyringSet(profile.id, profile.name, 'Clé API', value);
    setKeys((k) => ({ ...k, [profile.id]: maskSecret(value) }));
    notify('success', `Clé enregistrée pour ${profile.name} (masquée)`);
  };

  const startDownload = (voice: VoiceProfile): void => {
    if (abortRef.current[voice.id]) return;
    const controller = new AbortController();
    abortRef.current[voice.id] = controller;
    setDownloads((d) => ({ ...d, [voice.id]: 0 }));
    const timer = window.setInterval(() => {
      if (controller.signal.aborted) {
        window.clearInterval(timer);
        delete abortRef.current[voice.id];
        return;
      }
      setDownloads((d) => {
        const next = Math.min(100, (d[voice.id] ?? 0) + 7 + (voice.sizeMb % 5));
        if (next >= 100) { window.clearInterval(timer); delete abortRef.current[voice.id]; }
        return { ...d, [voice.id]: next };
      });
    }, 220);
  };

  return (
    <div className="mx-auto max-w-[1280px]">
      <div className="mb-6"><h1>Réglages</h1><p className="muted mt-1 text-sm">Tout est stocké localement. Les clés restent dans le keyring simulé et ne quittent jamais l'appareil.</p></div>
      <div className="grid gap-4 lg:grid-cols-[240px_1fr]">
        <nav className="panel flex flex-row gap-1 overflow-x-auto scroll-thin lg:flex-col" aria-label="Catégories de réglages">
          {tabs.map((item) => <button key={item.id} type="button" className={`tab flex items-center gap-2 text-left ${tab === item.id ? 'tab-active' : ''}`} onClick={() => setTab(item.id)}><Icon name={item.icon} /> {item.label}</button>)}
        </nav>
        <div className="panel min-h-[420px] p-6">
          {tab === 'providers' && (
            <div className="animate-in">
              <h2>Fournisseurs IA</h2>
              <p className="muted mb-5 text-sm">Profils de type OpenAI-like. FreeLLMAPI est prioritaire, OpenRouter sert de secours.</p>
              <div className="flex flex-col gap-4">
                {providers.map((profile) => (
                  <div key={profile.id} className="panel-flat">
                    <div className="flex flex-wrap items-center gap-2">
                      <strong>{profile.name}</strong>
                      <Chip tone={profile.enabled ? 'ok' : 'neutral'}>{profile.enabled ? 'Actif' : 'Désactivé'}</Chip>
                    </div>
                    <div className="mt-2 grid gap-2 sm:grid-cols-3">
                      <input className="input" aria-label={`Nom ${profile.id}`} placeholder="Nom du fournisseur" value={profile.name} onChange={(e) => updateSetting('providers', providers.map((p) => p.id === profile.id ? { ...p, name: e.target.value } : p))} />
                      <input className="input" aria-label={`URL de base ${profile.id}`} placeholder="https://api.exemple/v1" value={profile.baseUrl} onChange={(e) => updateSetting('providers', providers.map((p) => p.id === profile.id ? { ...p, baseUrl: e.target.value } : p))} />
                      <input className="input" aria-label={`Modèle par défaut ${profile.id}`} placeholder="auto" value={profile.model} onChange={(e) => updateSetting('providers', providers.map((p) => p.id === profile.id ? { ...p, model: e.target.value } : p))} />
                    </div>
                    <div className="mt-3 grid gap-2 sm:grid-cols-[1fr_auto_auto]">
                      <input className="input" type="password" aria-label={`Clé API ${profile.name}`} placeholder={keys[profile.id] ?? 'Clé API (jamais affichée)' } onChange={(e) => { const el = e.currentTarget; el.dataset.value = el.value; }} />
                      <Button small onClick={(e) => {
                        const input = (e.currentTarget.previousElementSibling as HTMLInputElement | null);
                        if (input?.value) void saveKey(profile, input.value);
                      }}>Enregistrer</Button>
                      <Button small icon="plug" onClick={() => notify('success', `Connexion ${profile.name} simulée : OK`)}>Tester</Button>
                    </div>
                    {keys[profile.id] && <p className="hint">Clé enregistrée : {keys[profile.id]} — stockée dans le keyring local, exclue des exports et des logs.</p>}
                    <label className="mt-2 flex items-center gap-2 text-xs"><input type="checkbox" checked={profile.enabled} onChange={(e) => updateSetting('providers', providers.map((p) => p.id === profile.id ? { ...p, enabled: e.target.checked } : p))} /> Activer ce profil</label>
                  </div>
                ))}
                <Button icon="plus" onClick={() => updateSetting('providers', [...providers, { id: uid('provider'), name: 'Nouveau fournisseur', baseUrl: 'https://api.exemple.local/v1', model: 'modele', enabled: false }])}>Ajouter un profil</Button>
                <Button variant="ghost" icon="refresh" onClick={() => updateSetting('providers', DEFAULT_PROVIDERS)}>Réinitialiser</Button>
              </div>
            </div>
          )}

          {tab === 'styles' && (
            <div className="animate-in">
              <h2>Presets de style</h2>
              <p className="muted mb-5 text-sm">Phrase de style et suffixe anti-anachronisme utilisés dans les prompts d'images.</p>
              <div className="flex flex-col gap-3">
                {styles.map((preset) => (
                  <div key={preset.id} className="panel-flat grid gap-2 sm:grid-cols-[180px_1fr_1fr_auto]">
                    <input className="input" aria-label="Nom du style" value={preset.name} onChange={(e) => updateSetting('styles', styles.map((s: StylePreset) => s.id === preset.id ? { ...s, name: e.target.value } : s))} />
                    <input className="input" aria-label="Phrase de style" value={preset.prompt} onChange={(e) => updateSetting('styles', styles.map((s: StylePreset) => s.id === preset.id ? { ...s, prompt: e.target.value } : s))} />
                    <input className="input" aria-label="Suffixe anti-anachronisme" value={preset.suffix} onChange={(e) => updateSetting('styles', styles.map((s: StylePreset) => s.id === preset.id ? { ...s, suffix: e.target.value } : s))} />
                    <Button variant="ghost" icon="trash" aria-label="Supprimer le style" onClick={() => updateSetting('styles', styles.filter((s: StylePreset) => s.id !== preset.id))} />
                  </div>
                ))}
                <Button icon="plus" onClick={() => updateSetting('styles', [...styles, { id: uid('style'), name: 'Nouveau style', prompt: 'Style personnalisé', suffix: 'Aucun anachronisme.' }])}>Ajouter un preset</Button>
                <Button variant="ghost" icon="refresh" onClick={() => updateSetting('styles', DEFAULT_STYLES)}>Réinitialiser</Button>
              </div>
            </div>
          )}

          {tab === 'voices' && (
            <div className="animate-in">
              <h2>Voix</h2>
              <p className="muted mb-5 text-sm">Catalogue Kokoro simulé : téléchargement, progression, annulation, reprise et hash affiché.</p>
              <div className="flex flex-col gap-3">
                {voices.map((voice) => {
                  const progress = downloads[voice.id] ?? (voice.kind === 'local' ? 100 : 0);
                  return (
                    <div key={voice.id} className="panel-flat">
                      <div className="flex flex-wrap items-center gap-2"><strong>{voice.name}</strong><Chip tone={voice.kind === 'local' ? 'accent' : 'neutral'}>{voice.kind === 'local' ? 'Locale' : 'Cloud'}</Chip><span className="muted text-xs">{voice.locale}</span><span className="muted ml-auto font-mono text-[11px]">sha256:{voice.hash}</span></div>
                      <div className="mt-2"><ProgressBar value={progress} label={`Téléchargement ${voice.name}`} /></div>
                      <div className="mt-2 flex flex-wrap gap-2">
                        <Button small icon="download" disabled={progress >= 100 || Boolean(abortRef.current[voice.id])} onClick={() => startDownload(voice)}>Télécharger</Button>
                        <Button small variant="danger" icon="stop" disabled={!abortRef.current[voice.id]} onClick={() => abortRef.current[voice.id]?.abort()}>Annuler</Button>
                        <Button small icon="refresh" disabled={progress >= 100} onClick={() => startDownload(voice)}>Reprendre</Button>
                        <span className="muted self-center text-xs">{progress}% · {voice.sizeMb} Mo</span>
                      </div>
                    </div>
                  );
                })}
                <Button variant="ghost" icon="refresh" onClick={() => updateSetting('voices', DEFAULT_VOICES)}>Réinitialiser le catalogue</Button>
              </div>
            </div>
          )}

          {tab === 'platforms' && (
            <div className="animate-in">
              <h2>Presets de plateforme</h2>
              <p className="muted mb-5 text-sm">Dimensions, cadence, bitrate, durée maximale et zone de sécurité.</p>
              <div className="overflow-x-auto">
                <table className="w-full min-w-[720px] text-sm">
                  <thead><tr className="border-b border-[var(--border)] text-left text-xs text-[var(--muted)]"><th className="p-2">Plateforme</th><th>Largeur</th><th>Hauteur</th><th>FPS</th><th>Mb/s</th><th>Durée max</th><th>Zone sûre</th></tr></thead>
                  <tbody>
                    {platforms.map((preset) => (
                      <tr key={preset.id} className="border-b border-[var(--border)]/50">
                        <td className="p-2 font-semibold">{preset.name}</td>
                        {(['width', 'height', 'fps', 'bitrateMbps', 'maxDurationSec', 'safeZonePct'] as const).map((key) => (
                          <td key={key} className="p-1"><input className="input w-20 py-1" type="number" min={1} value={preset[key]} aria-label={`${preset.name} ${key}`} onChange={(e) => updateSetting('platforms', (platforms as PlatformPreset[]).map((p) => p.id === preset.id ? { ...p, [key]: Number(e.target.value) } : p))} /></td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <Button className="mt-4" variant="ghost" icon="refresh" onClick={() => updateSetting('platforms', DEFAULT_PLATFORMS)}>Réinitialiser</Button>
            </div>
          )}

          {tab === 'preferences' && (
            <div className="animate-in">
              <h2>Préférences</h2>
              <div className="mt-5 grid max-w-xl gap-4">
                <Field label="Langue de l'interface" htmlFor="pref-lang"><select id="pref-lang" className="select" value={lang} onChange={(e) => updateSetting('lang', e.target.value)}><option value="fr">Français</option><option value="en">English</option></select></Field>
                <Field label="Thème" htmlFor="pref-theme"><select id="pref-theme" className="select" value={theme} onChange={(e) => updateSetting('theme', e.target.value)}><option value="dark">Sombre</option><option value="light">Clair</option><option value="system">Système</option></select></Field>
                <label className="flex items-center gap-3 rounded-lg bg-[var(--surface-2)] p-3"><input type="checkbox" checked={animationsEnabled} onChange={(e) => updateSetting('animationsEnabled', e.target.checked)} /> Animations discrètes</label>
                <p className="hint">L'interface respecte également « prefers-reduced-motion ».</p>
              </div>
            </div>
          )}

          {tab === 'diagnostics' && (
            <div className="animate-in">
              <h2>Diagnostics</h2>
              <p className="muted mb-5 text-sm">État simulé des outils locaux, de l'espace disque et des permissions.</p>
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="panel-flat"><span className="section-title">ffmpeg / ffprobe</span><p className="text-sm">{tested ? 'OK · ffmpeg 7.0.2 · ffprobe 7.0.2' : 'Non testé'}</p><Button className="mt-2" small icon="play" onClick={() => { void platform.ffmpegStatus(); setTested(true); notify('success', 'Diagnostic simulé : tous les checks passent'); }}>Tester</Button></div>
                <div className="panel-flat"><span className="section-title">Espace disque</span><p className="text-sm">42,6 Go libres sur 256 Go</p><Chip className="mt-2" tone="ok">Suffisant</Chip></div>
                <div className="panel-flat"><span className="section-title">Permissions</span><p className="text-sm">Stockage local : accordé · Notifications : {notificationsEnabled ? 'activées' : 'désactivées'}</p></div>
                <div className="panel-flat"><span className="section-title">Mode d'exécution</span><p className="text-sm">{platform.isDesktop ? 'Desktop (Tauri 2)' : 'Navigateur (fallback web)'}</p></div>
              </div>
            </div>
          )}

          {tab === 'samples' && (
            <div className="animate-in">
              <h2>Échantillons</h2>
              <p className="muted mb-5 text-sm">Aperçus inline des mocks texte, image et voix.</p>
              <div className="flex flex-wrap gap-2">
                <Button icon="news" onClick={() => setSample({ kind: 'chat', content: 'Génération déterministe : 3 phrases, 12 scenes, ton soutenu.' })}>Échantillon chat</Button>
                <Button icon="image" onClick={() => setSample({ kind: 'image', content: generateImageDataUrl('exemple de plan deterministe', 1) })}>Échantillon image</Button>
                <Button icon="mic" onClick={() => setSample({ kind: 'tts', content: createMockAudioDataUrl(1500, 'bonjour') })}>Échantillon TTS</Button>
              </div>
              {sample && <div className="panel-flat mt-4">{sample.kind === 'image' ? <img src={sample.content} alt="Échantillon d'image générée" className="mx-auto aspect-[9/16] w-48 rounded object-cover" /> : sample.kind === 'tts' ? <audio controls src={sample.content} className="w-full" /> : <p className="text-sm">{sample.content}</p>}</div>}
            </div>
          )}

          {tab === 'notifications' && (
            <div className="animate-in">
              <h2>Notifications</h2>
              <label className="mt-5 flex items-center gap-3 rounded-lg bg-[var(--surface-2)] p-4"><input type="checkbox" checked={notificationsEnabled} onChange={(e) => updateSetting('notificationsEnabled', e.target.checked)} /> Activer les notifications système (simulées)</label>
              <Button className="mt-4" icon="info" onClick={() => void platform.notify('Story Creator', 'Notification de test simulée')}>Envoyer une notification de test</Button>
            </div>
          )}

          {tab === 'updates' && (
            <div className="animate-in">
              <h2>Mises à jour</h2>
              <p className="muted mb-4 text-sm">Vérification simulée, aucun appel réseau.</p>
              <div className="flex flex-wrap items-center gap-3"><Button icon="refresh" onClick={() => notify('success', 'Vous êtes à jour (v0.1.0)')}>Vérifier les mises à jour</Button><Chip tone="ok">À jour · v0.1.0</Chip></div>
              <hr />
              <Button icon="info" onClick={() => setAboutOpen(true)}>À propos et licences</Button>
            </div>
          )}
        </div>
      </div>

      <Modal open={aboutOpen} onClose={() => setAboutOpen(false)} title="À propos">
        <p className="text-sm">Story Creator — prototype local-first de création d'épisodes vidéo verticaux. React, Vite, TypeScript, Tailwind, Zustand, IndexedDB.</p>
        <p className="muted mt-3 text-xs">Toutes les générations sont simulées localement. Aucune donnée n'est transmise. Licences des dépendances : voir les fichiers LICENSE des paquets installés.</p>
      </Modal>
    </div>
  );
}
