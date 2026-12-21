import { describe, expect, it } from 'vitest';
import { estimateSpeechMs, generateScript, hashString, splitSentences, wordCount } from '../lib/mock-ai';
import { DEMO_SOURCE } from '../lib/defaults';

describe('générateur déterministe', () => {
  it('produit le même hash pour le même texte', () => {
    expect(hashString('corbeau')).toBe(hashString('corbeau'));
    expect(hashString('corbeau')).not.toBe(hashString('renard'));
  });

  it('découpe les phrases sans en perdre', () => {
    const sentences = splitSentences('Un. Deux ! Trois ?');
    expect(sentences).toHaveLength(3);
    expect(sentences.join(' ')).toContain('Deux');
  });

  it('génère un scénario stable et editables', () => {
    const options = {
      stylePrompt: 'peinture africaine', styleSuffix: 'sans anachronisme', subtitleTemplate: 'surlignage' as const,
    };
    const a = generateScript(DEMO_SOURCE, options);
    const b = generateScript(DEMO_SOURCE, options);
    expect(a.length).toBeGreaterThanOrEqual(1);
    expect(a).toEqual(b);
    expect(a[0]?.scenes.length).toBeGreaterThan(0);
    expect(a[0]?.scenes[0]?.prompt).toContain('peinture africaine');
    expect(a[0]?.scenes[0]?.subtitles.length).toBeGreaterThan(0);
  });

  it('estime la durée de lecture à 2,5 mots/seconde', () => {
    expect(wordCount('un deux trois quatre cinq')).toBe(5);
    expect(estimateSpeechMs('un deux trois quatre cinq')).toBe(2000);
  });
});
