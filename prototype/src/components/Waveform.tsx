import { useState } from 'react';
import type { VoiceLine } from '../types';
import { Button } from './ui/Button';
import { Icon } from './ui/Icon';
import { hashString } from '../lib/mock-ai';
import { playAudioDataUrl } from '../lib/mock-voice';

export function Waveform({ line, onRegenerate }: { line: VoiceLine; onRegenerate?: () => void }) {
  const [playing, setPlaying] = useState(false);
  const seed = hashString(line.id);
  const bars = Array.from({ length: 34 }, (_, i) => 20 + ((seed >> (i % 16)) & 15) * 5 + ((i * 7 + seed) % 18));
  return (
    <div className="panel-flat flex items-center gap-3">
      <Button small variant="ghost" icon={playing ? 'stop' : 'play'} aria-label={playing ? 'Arrêter' : 'Écouter la ligne'} onClick={() => {
        setPlaying(true);
        void playAudioDataUrl(line.audioBlobUrl).finally(() => setPlaying(false));
      }} />
      <div className="flex h-8 flex-1 items-center gap-[2px]" aria-hidden="true">
        {bars.map((height, i) => <span key={i} className={playing && i < 20 ? 'w-full rounded-sm bg-[var(--accent)]' : 'w-full rounded-sm bg-[var(--border-strong)]'} style={{ height: `${Math.min(100, height)}%` }} />)}
      </div>
      <span className="muted whitespace-nowrap text-xs">{(line.durationMs / 1000).toFixed(1)} s</span>
      {onRegenerate && <Button small variant="ghost" icon="refresh" aria-label="Régénérer la voix" onClick={onRegenerate} />}
      {!onRegenerate && <Icon name="wave" className="text-[var(--muted)]" />}
    </div>
  );
}
