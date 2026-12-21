import type { DiskSpace, FfmpegStatus, PickedFile, PickedImage, PlatformAdapter } from './types';
import { webPlatform } from './web';

async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const internals = window.__TAURI_INTERNALS__;
  if (!internals) throw new Error('Passerelle Tauri indisponible');
  return internals.invoke<T>(cmd, args);
}

async function blobToDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error('Lecture du fichier impossible'));
    reader.readAsDataURL(blob);
  });
}

/** Implémentation Tauri 2 : mêmes signatures, aucun changement dans les features. */
export const desktopPlatform: PlatformAdapter = {
  kind: 'desktop',
  isDesktop: true,
  async pickTextFile(): Promise<PickedFile | null> {
    return invoke<PickedFile | null>('pick_text_file');
  },
  async pickImageFile(): Promise<PickedImage | null> {
    return invoke<PickedImage | null>('pick_image_file');
  },
  async saveFile(filename: string, blob: Blob): Promise<void> {
    await invoke('save_file', { filename, dataUrl: await blobToDataUrl(blob) });
  },
  async notify(title: string, body: string): Promise<void> {
    await invoke('notify', { title, body });
  },
  ffmpegStatus(): Promise<FfmpegStatus> {
    return invoke<FfmpegStatus>('ffmpeg_status');
  },
  diskSpace(): Promise<DiskSpace> {
    return invoke<DiskSpace>('disk_space');
  },
  keyringGet(id: string): Promise<string | null> {
    return invoke<string | null>('keyring_get', { id });
  },
  keyringSet(id: string, provider: string, label: string, value: string): Promise<void> {
    return invoke('keyring_set', { id, provider, label, value });
  },
  keyringRemove(id: string): Promise<void> {
    return invoke('keyring_remove', { id });
  },
};

export function resolvePlatform(): PlatformAdapter {
  if (import.meta.env.VITE_PLATFORM === 'desktop' && window.__TAURI_INTERNALS__) return desktopPlatform;
  return webPlatform;
}

export const platform: PlatformAdapter = resolvePlatform();
