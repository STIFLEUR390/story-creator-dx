/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_PLATFORM?: 'web' | 'desktop';
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

interface TauriInternals {
  invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T>;
}

interface Window {
  __TAURI_INTERNALS__?: TauriInternals;
}
