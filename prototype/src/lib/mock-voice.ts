import { clamp } from './utils';
import { hashString } from './mock-ai';

function writeAscii(view: DataView, offset: number, value: string): void {
  for (let i = 0; i < value.length; i += 1) view.setUint8(offset + i, value.charCodeAt(i));
}

/** WAV 8 bits mono, silence + bip court : aucun appel réseau, aucun TTS réel. */
export function createMockAudioDataUrl(durationMs: number, seedText = ''): string {
  const seconds = clamp(durationMs / 1000, 0.2, 60);
  const rate = 8000;
  const samples = Math.floor(seconds * rate);
  const buffer = new ArrayBuffer(44 + samples);
  const view = new DataView(buffer);
  writeAscii(view, 0, 'RIFF');
  view.setUint32(4, 36 + samples, true);
  writeAscii(view, 8, 'WAVE');
  writeAscii(view, 12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate, true);
  view.setUint16(32, 1, true);
  view.setUint16(34, 8, true);
  writeAscii(view, 36, 'data');
  view.setUint32(40, samples, true);
  const beepLength = Math.floor(rate * 0.07);
  const seed = hashString(seedText || 'story');
  for (let i = 0; i < samples; i += 1) {
    const value = i < beepLength ? 128 + Math.round(40 * Math.sin((2 * Math.PI * (320 + (seed % 80)) * i) / rate)) : 128;
    view.setUint8(44 + i, value);
  }
  const bytes = new Uint8Array(buffer);
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) binary += String.fromCharCode(bytes[i]);
  return `data:audio/wav;base64,${btoa(binary)}`;
}

export function playAudioDataUrl(url: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const audio = new Audio(url);
    audio.onended = () => resolve();
    audio.onerror = () => reject(new Error('Lecture audio impossible'));
    void audio.play().catch(reject);
  });
}

export function playUiBeep(): void {
  try {
    const Ctx = window.AudioContext;
    if (!Ctx) return;
    const ctx = new Ctx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = 540;
    gain.gain.value = 0.03;
    osc.connect(gain).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.08);
    osc.onended = () => void ctx.close();
  } catch {
    /* audio facultatif */
  }
}
