# Fixtures du test golden de rendu

Utilisées par `render::tests::golden_render_is_deterministic_and_complete` dans `src-tauri/src/render.rs`.

- `shot-01.png` à `shot-03.png` : 3 images 108×192 (couleurs distinctes).
- `line-01.wav` à `line-03.wav` : 3 lignes audio de 3 s (16 kHz, mono, PCM 16 bits).

Le test construit un mini-épisode déterministe (3 plans de 3000 ms, 3 lignes de 3000 ms), rend la variante TikTok 30 fps et vérifie durée (~9 s), résolution 1080×1920, codecs H.264/AAC, faststart, sous-titres `out/01-tiktok.ass`, 3 images QA extraites, durée des plans entre 3 et 5 s et loudness intégrée (-16 LUFS ± 3).

## Mise à jour volontaire de la référence

Ces fichiers sont volontairement figés : ne les régénère que si le format attendu change, et mets à jour les assertions du test dans le même commit.

```bash
mkdir -p src-tauri/tests/fixtures/golden
for i in 1 2 3; do
  color=$( [ "$i" -eq 1 ] && echo "#204060" || { [ "$i" -eq 2 ] && echo "#406020" || echo "#602040"; } )
  ffmpeg -y -loglevel error -f lavfi -i "color=c=${color}:s=108x192:d=1" -frames:v 1 "src-tauri/tests/fixtures/golden/shot-0${i}.png"
  freq=$((220 + i * 110))
  ffmpeg -y -loglevel error -f lavfi -i "sine=frequency=${freq}:duration=3:sample_rate=16000" -ac 1 -c:a pcm_s16le "src-tauri/tests/fixtures/golden/line-0${i}.wav"
done
```
