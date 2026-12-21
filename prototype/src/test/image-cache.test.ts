import { beforeEach, describe, expect, it } from 'vitest';
import { clearImageCache, generateImageDataUrl, getCachedImageUrl, imageCacheSize } from '../lib/mock-images';

describe('cache d’images', () => {
  beforeEach(() => clearImageCache());

  it('met en cache par hash du prompt et numéro de plan', () => {
    const a = generateImageDataUrl('un renard rusé', 1);
    const b = generateImageDataUrl('un renard rusé', 1);
    expect(a).toBe(b);
    expect(imageCacheSize()).toBe(1);
    expect(getCachedImageUrl('un renard rusé', 1)).toBe(a);
  });

  it('distingue deux plans ou deux prompts', () => {
    const a = generateImageDataUrl('un renard rusé', 1);
    expect(generateImageDataUrl('un renard rusé', 2)).not.toBe(a);
    expect(generateImageDataUrl('un corbeau', 1)).not.toBe(a);
    expect(imageCacheSize()).toBe(3);
  });

  it('produit un SVG dataURL valide', () => {
    expect(generateImageDataUrl('plan', 1)).toMatch(/^data:image\/svg\+xml/);
  });
});
