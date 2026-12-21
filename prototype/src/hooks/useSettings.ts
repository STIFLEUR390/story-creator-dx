import type { PlatformPreset, ProviderProfile, StylePreset, VoiceProfile } from '../types';
import { useAppStore } from '../store/useAppStore';
import { DEFAULT_PLATFORMS, DEFAULT_PROVIDERS, DEFAULT_STYLES, DEFAULT_VOICES } from '../lib/defaults';

export function useSettings() {
  const settings = useAppStore((s) => s.settings);
  const updateSetting = useAppStore((s) => s.updateSetting);
  const theme = useAppStore((s) => s.theme);
  const lang = useAppStore((s) => s.lang);
  const animationsEnabled = useAppStore((s) => s.animationsEnabled);
  const notificationsEnabled = useAppStore((s) => s.notificationsEnabled);

  const styles = (settings.styles as StylePreset[] | undefined) ?? DEFAULT_STYLES;
  const providers = (settings.providers as ProviderProfile[] | undefined) ?? DEFAULT_PROVIDERS;
  const voices = (settings.voices as VoiceProfile[] | undefined) ?? DEFAULT_VOICES;
  const platforms = (settings.platforms as PlatformPreset[] | undefined) ?? DEFAULT_PLATFORMS;

  return { settings, updateSetting, theme, lang, animationsEnabled, notificationsEnabled, styles, providers, voices, platforms };
}
