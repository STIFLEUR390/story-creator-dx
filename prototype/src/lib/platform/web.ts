import type { DiskSpace, FfmpegStatus, PickedFile, PickedImage, PlatformAdapter } from './types';
import { keyringGet, keyringRemove, keyringSet } from '../db';
import { downloadBlob, readFileAsDataUrl, readFileAsText } from '../utils';

function pickFile(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    input.hidden = true;
    input.addEventListener('change', () => resolve(input.files?.[0] ?? null), { once: true });
    document.body.appendChild(input);
    input.click();
    window.setTimeout(() => {
      if (!input.files?.length) {
        input.remove();
        resolve(null);
      }
    }, 60_000);
  });
}

export const webPlatform: PlatformAdapter = {
  kind: 'web',
  isDesktop: false,
  async pickTextFile(): Promise<PickedFile | null> {
    const file = await pickFile('.txt,.md,.json,text/plain,text/markdown');
    if (!file) return null;
    return { name: file.name, text: await readFileAsText(file) };
  },
  async pickImageFile(): Promise<PickedImage | null> {
    const file = await pickFile('image/*');
    if (!file) return null;
    return { name: file.name, dataUrl: await readFileAsDataUrl(file) };
  },
  async saveFile(filename: string, blob: Blob): Promise<void> {
    downloadBlob(blob, filename);
  },
  async notify(title: string, body: string): Promise<void> {
    if (!('Notification' in window)) return;
    try {
      if (Notification.permission === 'default') await Notification.requestPermission();
      if (Notification.permission === 'granted') new Notification(title, { body });
    } catch {
      /* notifications facultatives */
    }
  },
  async ffmpegStatus(): Promise<FfmpegStatus> {
    return { ffmpeg: '7.0.2 (simulé)', ffprobe: '7.0.2 (simulé)', ok: true };
  },
  async diskSpace(): Promise<DiskSpace> {
    return { freeGb: 42.6, totalGb: 256 };
  },
  keyringGet: (id) => keyringGet(id),
  keyringSet: (id, provider, label, value) => keyringSet({ id, provider, label, value, updatedAt: Date.now() }),
  keyringRemove,
};
