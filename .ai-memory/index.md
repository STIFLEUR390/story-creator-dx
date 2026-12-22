# Mémoire projet — story-creator-dx

## Résumé

Portage Dioxus 0.7.1 du projet Tauri `STIFLEUR390/story-creator` (application local-first de création d'épisodes vidéo 9:16 : IA texte/image/voix, Kokoro local, ffmpeg, exports TikTok/Shorts/Reels).

## Structure

- `packages/ui` : composants, pages et hooks Dioxus partagés (client).
- `packages/api` : server functions Dioxus + logique serveur (SQLite, jobs, ffmpeg, providers) — cible du portage.
- `packages/web` : entrée wasm + serveur Axum.
- `packages/desktop` : entrée desktop Dioxus (WebView + serveur local, intégrations natives).
- `packages/mobile` : entrée mobile réservée.
- `docs/` : documentation adaptée (`ARCHITECTURE.md`, `API.md`, `ROADMAP.md`, `TTS_FR_PRONUNCIATION_AGENT.md` pour l'agent LLM phonétique à venir, guides, licences, sécurité).
- `prototype/` : prototype React/Vite de référence (sans dépendances) servant de guide visuel/fonctionnel pour le portage Dioxus.

## Règles

- Portage du projet Tauri de référence : ne pas réintroduire Tauri/Astro/React/JS.
- Les appels front → backend passent par `packages/ui/src/api_client/` → server functions `packages/api`.
- Les APIs natives desktop restent dans `packages/desktop`, jamais dans `ui`/`api` partagés.
- Le backend est validé aux frontières (voir `docs/SECURITY_AUDIT.md`).

## État

- DX-1 backend porté dans `packages/api` : AppState, SQLite + migrations 0001→0007, stockage projets/manifeste/ZIP, JobManager, binaires ffmpeg/ffprobe, security, server functions projets/jobs/settings (31 tests).
- DX-2 porté dans `packages/api` : providers éditables + secrets keyring/env, texte genai, images/TTS cloud (cache, retries, fallback), presets styles/lieux/voix, prompts.
- DX-5 porté dans `packages/api` : presets plateformes/animations + overrides scènes, styles ASS + templates/overlays + safe zones, moteur ffmpeg (focus 9:16, Ken Burns, xfade 0,35 s, H.264/AAC faststart), QA automatique (ffprobe, 3 frames, black/freeze/silence), aperçu 360p, annulation ffmpeg (~50 ms), golden render 4 plateformes ; 86 tests backend.
- Agent LLM phonétique porté (`phonetic.rs`, `pronunciation_rewrite_text`, options `usePhoneticLlm` dans `voice_generate_episode`) : lexique prioritaire, JSON validé, repli lexique.
- DX-4 production média porté dans `packages/api` : voix off ligne par ligne (cache/signature/`lineIds`/timings), Kokoro local (`models/kokoro/`, catalogue `local_tts_*` avec reprise/annulation/SHA-256), lexique de prononciation par projet (orthographique + IPA converti en phonèmes Kokoro pour la synthèse audio seule), bibliothèque médias, images storyboard par lots de 3, bande son (nappe/musique, ducking, loudnorm -16 LUFS), revue/planche contact ; 76 tests backend, 8 smoke ignorés.
- DX-3 porté dans `packages/api` : bible projet (ton/époque/palette/style), personnages et lieux (CRUD + rafraîchissement prompts/manifeste + obsolescence images), découpage LLM JSON structuré et transactionnel, édition manuelle épisodes/scènes/lignes + réordonnancement + régénération ligne, storyboard `N=ceil(durée/3,6 s)` avec prompts/hash/focus ; 61 tests backend.
- TTS local Kokoro-82M intégré dans `packages/api/src/kokoro.rs` (kokoro-micro/ONNX Runtime, voix `ff_siwis`, modèle/voix vérifiés SHA-256 dans `models/kokoro/`, provider `local-kokoro`) ; Piper retiré ; `vendor/ort-sys` patch TLS Rustls pour build sans OpenSSL. 55 tests backend, 7 smoke ignorés.
- UI et fonctionnalités métier restantes encore dans le dépôt Tauri de référence (DX-3+).
- Documentation adaptée le 2026-12-21 ; filenames : `docs/API.md` remplace `docs/IPC.md`.

## Commandes utiles

```bash
dx serve --desktop --package desktop
dx serve --web --package web
cargo check --workspace
cargo test --workspace
```
