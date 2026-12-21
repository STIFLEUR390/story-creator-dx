import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createJob, runJob, type JobHooks } from '../lib/jobs';

function createHooks(): JobHooks & { progress: number[]; finished: string[]; logs: string[] } {
  return {
    progress: [] as number[], finished: [] as string[], logs: [] as string[],
    onProgress(p: number) { this.progress.push(p); },
    onLog(l: { message: string }) { this.logs.push(l.message); },
    onFinish(s: string) { this.finished.push(s); },
  };
}

describe('file de jobs simulée', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('progresse jusqu’à 100 puis se termine', () => {
    const job = createJob('script', 'p1', 'Scénario');
    const h = createHooks();
    runJob(job, h);
    vi.advanceTimersByTime(6000);
    expect(h.progress.at(-1)).toBe(100);
    expect(h.finished).toEqual(['done']);
    expect(h.logs.length).toBeGreaterThan(0);
  });

  it('annule réellement le job via AbortController', () => {
    const job = createJob('voice', 'p1', 'Voix');
    const h = createHooks();
    const handle = runJob(job, h);
    vi.advanceTimersByTime(300);
    handle.abort();
    vi.advanceTimersByTime(6000);
    expect(h.finished).toEqual(['canceled']);
    expect(h.finished).not.toContain('done');
  });

  it('ne termine qu’une seule fois', () => {
    const job = createJob('render');
    const h = createHooks();
    const handle = runJob(job, h);
    vi.advanceTimersByTime(6000);
    handle.abort();
    expect(h.finished).toHaveLength(1);
  });
});
