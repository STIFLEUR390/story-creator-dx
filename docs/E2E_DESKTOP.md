# Validation E2E desktop avec vraies clés (STO-34)

Objectif : exécuter un épisode complet depuis l'interface desktop (import texte → assistant → découpage → storyboard → images → voix → bande son → sous-titres → rendu → QA) avec de vraies clés fournisseur et comparer au MP4 de référence `~/Vidéos/shot-scraper/makeda/out/ep1.mp4`.

## Préparation

```bash
cargo build --workspace
# sidecars ffmpeg/ffprobe (node scripts/fetch-ffmpeg.mjs)
# Fournir les clés au fallback développement (ou les saisir dans Réglages → Fournisseurs) :
export STORY_CREATOR_API_KEY_FREELLMAPI="..."
export STORY_CREATOR_API_KEY_OPENROUTER="..."
# TTS local (optionnel) : Kokoro télécharge ses modèles dans models/kokoro/ (ou variables STORY_CREATOR_KOKORO_*)
dx serve --desktop --package desktop
```

## Parcours à valider

1. **Réglages → Voix** : télécharger `Siwis` (progression, annulation, reprise), vérifier l'attribution CC-BY ; **Réglages → Fournisseurs** : clés/keyring et test de connexion.
2. **Accueil** : importer le texte de Makeda, créer le projet.
3. **Assistant** (`/wizard`) : cadrage (voix locale ou cloud), confirmation, découpage LLM, storyboard, génération voix/images, bande son, rendu.
4. **Studio** (`/studio`) : vérifier bible, scénario, lexique de prononciation (`Makeda → Makéda` modifie l'audio sans changer le sous-titre), storyboard, sous-titres, rendu et file de jobs (annulation effective).
5. **QA** : erreurs bloquantes = 0 ; vérifier le MP4 : durée, 1080×1920, 30 fps, H.264/AAC, faststart, sous-titres lisibles, audio mixé (-16 LUFS), plans 3–5 s.
6. **Comparaison** : `ffprobe` et extraction d'images toutes les 3–5 s du MP4 de l'app vs `~/Vidéos/shot-scraper/makeda/out/ep1.mp4`.
7. **Mode avion** : avec une voix locale téléchargée, générer la voix d'un épisode sans aucune clé ni réseau ; vérifier deux épisodes successifs avec la même voix par défaut.

## Critères d'acceptation

- [ ] Un épisode complet rendu depuis l'interface desktop Dioxus, sans intervention CLI ; log/URL du MP4 attaché à la tâche Kaneo STO-34 / DX-10.
- [ ] QA de l'app : erreurs bloquantes = 0.
- [ ] Checklist E2E du dépôt Tauri (`A_FAIRE.md`) reprise et README aligné.

## Smoke tests ignorés (10)

`cargo test --workspace` laisse 10 tests `#[ignore]` qui appellent de vrais services ou modèles. Les exécuter avec `cargo test --workspace -- --ignored` (ou `cargo test -p api <nom> -- --ignored`) après avoir fourni les prérequis :

| Test | Prérequis |
| --- | --- |
| `images::tests::real_freellmapi_image_smoke_test` | `STORY_CREATOR_API_KEY_FREELLMAPI` |
| `images::tests::real_openrouter_image_smoke_test` | `STORY_CREATOR_API_KEY_OPENROUTER` |
| `phonetic::tests::real_freellmapi_rewrites_french_for_tts` | `STORY_CREATOR_API_KEY_FREELLMAPI` |
| `providers::tests::real_freellmapi_smoke_test` | `STORY_CREATOR_API_KEY_FREELLMAPI` |
| `providers::tests::real_openrouter_smoke_test` | `STORY_CREATOR_API_KEY_OPENROUTER` |
| `script::tests::real_freellmapi_script_split_smoke_test` | `STORY_CREATOR_API_KEY_FREELLMAPI` |
| `tts::tests::real_freellmapi_tts_smoke_test` | `STORY_CREATOR_API_KEY_FREELLMAPI` + `ffprobe` |
| `tts::tests::real_openrouter_tts_smoke_test` | `STORY_CREATOR_API_KEY_OPENROUTER` + `ffprobe` |
| `tts::tests::real_kokoro_phoneme_injection_uses_explicit_phonemes` | `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH` |
| `tts::tests::real_kokoro_synthesis_writes_wav_and_cache` | `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH` |

Les parcours réels correspondants sont validés en DX-10 avec de vraies clés.
