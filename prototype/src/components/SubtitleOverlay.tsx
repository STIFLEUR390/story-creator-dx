import type { SubtitleTemplate } from '../types';

export function SubtitleOverlay({ text, template = 'base' }: { text: string; template?: SubtitleTemplate }) {
  if (!text) return null;
  if (template === 'kinetique') {
    return (
      <div className="pointer-events-none absolute inset-x-[7%] bottom-[12%] flex flex-wrap justify-center gap-1 text-center">
        {text.split(' ').map((word, index) => (
          <span key={`${word}-${index}`} className="rounded bg-[var(--accent)] px-1.5 py-0.5 text-[clamp(11px,2.2vw,18px)] font-bold text-[var(--accent-ink)]" style={{ animation: index % 2 === 0 ? 'fade-in .2s ease-out both' : undefined }}>
            {word}
          </span>
        ))}
      </div>
    );
  }
  if (template === 'surlignage') {
    return (
      <div className="pointer-events-none absolute inset-x-[7%] bottom-[12%] text-center">
        <span className="rounded bg-[var(--accent)] box-decoration-clone px-2 py-1 text-[clamp(12px,2.4vw,20px)] font-bold leading-relaxed text-[var(--accent-ink)]">{text}</span>
      </div>
    );
  }
  return (
    <div className="pointer-events-none absolute inset-x-[7%] bottom-[12%] text-center text-[clamp(12px,2.4vw,20px)] font-semibold leading-snug text-white [text-shadow:0_2px_8px_#000]">
      {text}
    </div>
  );
}
