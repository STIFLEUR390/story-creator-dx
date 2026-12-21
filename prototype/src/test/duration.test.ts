import { describe, expect, it } from 'vitest';
import { computePlanCount, planDurationSec } from '../lib/mock-ai';
import { collectPlans } from '../lib/export';
import type { Episode, Project } from '../types';

describe('durée des plans', () => {
  it('utilise ceil(durée / 3.6)', () => {
    expect(computePlanCount(3.6)).toBe(1);
    expect(computePlanCount(3.7)).toBe(2);
    expect(computePlanCount(7.2)).toBe(2);
    expect(computePlanCount(7.3)).toBe(3);
    expect(computePlanCount(0)).toBe(1);
  });

  it('répartit la durée sur les plans', () => {
    expect(planDurationSec(7.2)).toBeCloseTo(3.6, 5);
    expect(planDurationSec(5.4) * computePlanCount(5.4)).toBeCloseTo(5.4, 5);
  });

  it('génère autant de plans que prévu dans le storyboard', () => {
    const project = { id: 'p', settings: { width: 1080, height: 1920, fps: 30 } } as Project;
    const episode: Episode = {
      id: 'e',
      projectId: 'p',
      title: 'Épisode test',
      durationTarget: 30,
      scenes: [{ id: 's', order: 1, text: 'test', durationSec: 7.2, subtitles: [] }],
    };
    expect(collectPlans(project, episode, [])).toHaveLength(2);
  });
});
