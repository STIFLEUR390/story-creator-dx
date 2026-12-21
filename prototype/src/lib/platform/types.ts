export interface PickedFile {
  name: string;
  text: string;
}

export interface PickedImage {
  name: string;
  dataUrl: string;
}

export interface FfmpegStatus {
  ffmpeg: string;
  ffprobe: string;
  ok: boolean;
}

export interface DiskSpace {
  freeGb: number;
  totalGb: number;
}

/** Toutes les opérations "système" passent par cette interface. */
export interface PlatformAdapter {
  readonly kind: 'web' | 'desktop';
  readonly isDesktop: boolean;
  pickTextFile(): Promise<PickedFile | null>;
  pickImageFile(): Promise<PickedImage | null>;
  saveFile(filename: string, blob: Blob): Promise<void>;
  notify(title: string, body: string): Promise<void>;
  ffmpegStatus(): Promise<FfmpegStatus>;
  diskSpace(): Promise<DiskSpace>;
  keyringGet(id: string): Promise<string | null>;
  keyringSet(id: string, provider: string, label: string, value: string): Promise<void>;
  keyringRemove(id: string): Promise<void>;
}
