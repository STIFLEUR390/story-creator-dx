# TTS hors ligne : Kokoro-82M (décision)

Date : 2026-12-21. Décision mise à jour : le TTS local utilise **Kokoro-82M intégré directement dans l'application** (crate `kokoro-micro`, ONNX Runtime en processus), en remplacement de Piper.

## Décision

- **Moteur** : [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (82 M paramètres, **Apache-2.0**) via le crate Rust [`kokoro-micro`](https://crates.io/crates/kokoro-micro) 1.3.0 (Apache-2.0, inférence embarquée avec `ort` / ONNX Runtime). Aucun binaire ni sidecar TTS externe, aucune clé API.
- **Voix française** : `ff_siwis` (**CC-BY 4.0**, SIWIS, Université d'Édimbourg ; attribution obligatoire dans l'application).
- **Fichiers** (téléchargés au premier usage et vérifiés par SHA-256 dans `<app_data>/models/kokoro/`) :
  - `kokoro-v1.0.onnx` — 325 532 387 octets, SHA-256 `7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5` ;
  - `voices-v1.0.bin` — 28 214 398 octets, SHA-256 `bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d`.
  - Sources fixes : releases GitHub `thewh1teagle/kokoro-onnx` `model-files-v1.0`.
  - Surcharge de chemins (développement/test) : `STORY_CREATOR_KOKORO_MODEL_PATH` et `STORY_CREATOR_KOKORO_VOICES_PATH`.
- **Sortie** : WAV PCM 16 bits, 24 000 Hz, mono, mis en cache dans `cache/tts/` par hash (texte, modèle, voix, vitesse, format) ; durée exacte mesurée par `ffprobe`.
- **Voix par défaut** : profil seedé `voice-preset-local-kokoro` (`ff_siwis`, modèle `kokoro-82m`, provider `local-kokoro` priorité 0). Les voix cloud OpenAI-compatibles restent disponibles en secours.
- **Seed / migration** : les anciens défauts `local-piper` et les voix Piper seedées sont migrés vers `local-kokoro` / `ff_siwis` au démarrage (seed idempotent), sans toucher aux providers personnalisés.
- **G2P français** : règles intégrées à `kokoro-micro` (nasales, lettres muettes, liaison de base, nombres). Le lexique de prononciation par projet (`pronunciation.rs`, règles orthographiques appliquées avant le moteur, défauts `Makeda→Makéda`, `Arwe→Arwé`, `Axoum→Aksoum`, `teff→tèf`) est porté en DX-4 ; les règles `ipa` du lexique sont converties vers l'alphabet phonétique Kokoro (validation des symboles) et injectées via `synthesize_phonemes_with_options` dans `vendor/kokoro-micro`, sans jamais salir le texte affiché ni les sous-titres ; en cas d'IPA invalide, repli sur le texte orthographique.
- **Licences** : plus aucun sidecar GPL pour le TTS ; Kokoro-82M et `kokoro-micro` sont Apache-2.0, `ff_siwis` est CC-BY 4.0 (voir `docs/LICENSES.md`). Les binaires ffmpeg/ffprobe restent des sidecars séparés.

## Intégration

- `packages/api/src/kokoro.rs` : résolution des chemins, cache des moteurs chargés, synthèse bloquante exécutée via `spawn_blocking`, écriture WAV.
- `pronunciation.rs` / `voice.rs` : conversion IPA → phonèmes Kokoro (`kokoro_phoneme_plan`) pour la seule synthèse locale, texte original conservé pour sous-titres.
- `packages/api/src/local_tts.rs` : catalogue du bundle Kokoro FR, téléchargement reprenable/annulable (`.part` + Range + SHA-256), registre `DownloadTracker` partagé entre téléchargement explicite et téléchargement automatique (`kokoro::ensure_models`) ; progression réelle en octets exposée par `local_tts_download_status`, annulation coopérative par `local_tts_cancel_download`, suppression sûre ; server functions `local_tts_*`. L'UI Réglages → Voix interroge le statut toutes les 250 ms pendant un téléchargement et affiche octets/total, fichier courant et pourcentage.
- `packages/api/src/tts.rs` : branche `local-kokoro` prioritaire (format WAV forcé, cache `cache/tts`, `ffprobe`), puis fallback cloud par priorité.
- `packages/api/src/providers.rs` : kind `local-kokoro`, test de connexion local sans réseau, réinitialisation des défauts.
- `packages/api/src/seed.rs` : provider `local-kokoro` et profil `voice-preset-local-kokoro`.
- Diagnostics binaires : seuls `ffmpeg` et `ffprobe` sont résolus/sondés ; plus de `piper_path`.

## Tests

- `kokoro::tests::french_g2p_produces_known_kokoro_phonemes` : phonémisation française et vocabulaire Kokoro.
- `tts::tests::real_kokoro_synthesis_writes_wav_and_cache` (ignoré par défaut) : synthèse réelle avec les fichiers modèle/voix fournis par les variables `STORY_CREATOR_KOKORO_*`, vérifie WAV + cache.
- `seed::tests::migrates_removed_piper_defaults_to_kokoro` : migration des anciens défauts.
- `phonetic.rs` : réécriture LLM phonétique (`pronunciation_rewrite_text`) avec schéma JSON, garde-fous et repli lexique ; test réel FreeLLMAPI ignoré.
- `local_tts::tests::download_tracker_reports_real_progress_and_cancellation` : conflit de téléchargement, progression octets/fichier, annulation et statut terminal.
