# Roadmap — Story Creator DX (portage Dioxus)

Application **multi-plateformes** Rust fullstack (Dioxus 0.7.1 : desktop + web, mobile en réserve) pour transformer un récit en épisodes vidéo courts adaptés à TikTok, YouTube Shorts, Instagram Reels et Facebook Reels. Portage du projet Tauri [`STIFLEUR390/story-creator`](https://github.com/STIFLEUR390/story-creator).

Les tâches détaillées d'origine sont dans Kaneo : projet `n7dn15nl1f9mlh18dx2auqw6` (workspace `GAiYlKA3Nr2yEh3Ea40IY0f0tvK4rjQ0`), numérotées STO-1 à STO-47. Les tâches de portage Dioxus reprennent les mêmes fonctionnalités avec le préfixe `DX-`.

## Décisions techniques de base (validées)

- **Framework** : Dioxus 0.7.1 fullstack (`dioxus = "0.7.1"`, features `fullstack`, `router`, `web`/`desktop`/`mobile` par crate). UI en `rsx!` Rust partagée dans `packages/ui` ; backend en server functions dans `packages/api` ; entrées plateformes dans `packages/{web,desktop,mobile}`.
- **Transport** : server functions Dioxus (`#[post("/api/...")]` / `#[get]` / `#[server]`) exposées sur Axum ; côté desktop, serveur local embarqué (loopback) ; côté web, même serveur Axum sert wasm + API. Suppression totale d'Astro/React/Tauri IPC.
- **IA** : `genai` pour le texte (JSON structuré, profils OpenAI-like multiples), FreeLLMAPI prioritaire et OpenRouter en secours. Images et TTS via client HTTP `reqwest` dédié (OpenRouter `/api/v1/images` + adaptateur `/images/generations`, `/api/v1/audio/speech`).
- **Voix off** : **TTS local Kokoro-82M hors ligne par défaut** (intégré via `kokoro-micro`/ONNX Runtime, voix `ff_siwis` CC-BY 4.0, modèle et voix téléchargés à la demande avec SHA-256, 0 clé API) ; TTS cloud compatible OpenAI en secours. Voir `docs/TTS_OFFLINE.md`.
- **Rendu** : ffmpeg et ffprobe embarqués en sidecars desktop (ou installés côté serveur web), détection de l'encodeur H.264 disponible (`libx264`, `libopenh264`, fallback VAAPI). 1080x1920, 30 fps, H.264 + AAC 48 kHz, faststart.
- **Stockage** : local-first, SQLite + médias sur disque dans le dossier app data (`directories`, surcharge `STORY_CREATOR_DATA_DIR`) ; projet exportable/importable en zip avec manifest JSON versionné.
- **Plateformes** : preset 9:16 1080x1920, cible 30–90 s, safe zones par plateforme, métadonnées titre/description/hashtags.
- **Clés API** : keyring OS, jamais en clair dans les projets/exports/logs.
- **Desktop natif** : `rfd` (dialogues), notifications système, instance unique, mises à jour manuelles signées. Le web n'utilise aucune API native desktop.

## Étapes du portage Dioxus

- **DX-0 — Scaffold workspace** : workspace Dioxus 0.7.1, crates `ui`/`api`/`web`/`desktop`/`mobile`, `dx serve` fonctionnel, documentation adaptée. **Terminé.**
- **DX-1 — Fondations backend** : `packages/api` (AppState, SQLite + migrations 0001→0007, stockage, file de jobs, binaires ffmpeg/ffprobe + Kokoro embarqué, security, models/error), server functions projets/jobs/settings, tests migrations/stockage/jobs/sécurité. **Porté** (31 tests backend).
- **DX-2 — Fournisseurs IA** : providers, secrets keyring, `genai`, images, TTS cloud, presets/prompts. **Porté** (CRUD providers, test connexion, fallback priorité, genai JSON structuré, secrets keyring/env, images/TTS cloud avec cache et retries, styles/lieux/voix/prompts ; 52 tests backend).
- **DX-3 — Moteur narratif** : script LLM, édition manuelle, storyboard, prompts, régénération. **Porté** (bible projet/personnages/lieux, découpage LLM JSON structuré 1 épisode/300 mots, édition manuelle + réordonnancement + régénération de ligne, storyboard N=ceil(durée/3,6 s) avec prompts/obsolescence/focus, server functions + tests).
- **DX-4 — Production média** : orchestration voix off + Kokoro local + lexique, bibliothèque, lots d'images, bande son, revue/planches contact. **Porté** (voix ligne par ligne avec cache/reprise/`lineIds`, Kokoro local + catalogue/téléchargement vérifié, lexique orthographique, bibliothèque locale, images par lots de 3, bande son loudnorm -16 LUFS, revue/planches contact, 76 tests backend).
- **DX-5 — Montage & QA** : sous-titres ASS, animations, plateformes, moteur ffmpeg, QA, annulation effective, aperçu. **Porté** (4 presets plateformes + animations/overrides scènes, styles ASS + safe zones + templates/overlays, moteur ffmpeg 1080×1920 30 fps H.264/AAC faststart, QA ffprobe/3 frames/black-detect/freeze/silence, aperçu 360p, annulation ffmpeg ~50 ms, golden render + 4 plateformes, 86 tests backend).
- **DX-6 — UI Dioxus** : `packages/ui` (pages `/`, `/wizard`, `/studio`, `/settings`, composants partagés, hooks/signaux/`use_resource`, `api_client` par domaine), DebugPanel dev, thème/préférences, accessibilité et responsive. **Porté** (tokens CSS sombre/clair/système depuis le prototype + `prefers-reduced-motion`, `AppShell` desktop/mobile, `Button/Card/Chip/Field/Modal/ConfirmDialog/Stepper/Toast/Icon/ProgressBar/EmptyState`, `JobQueue` polling, `StoryboardEditor`, `VideoPreview916`, `SubtitleOverlay`, `QaPanel`, `Waveform`, `MediaThumb`, `api_client/{projects,script,providers,styles,media,jobs,local_tts,pronunciation,render,settings}`, `DebugPanel` Ctrl+D en `debug_assertions` avec redaction `apiKey/password/secret/token/authorization`, skip-link/ARIA/focus clavier, 5 tests UI + 88 tests backend, `dx build --web` vérifié).
- **DX-7 — Desktop natif** : fenêtre Dioxus, dialogues `rfd`, instance unique, notifications, mises à jour manuelles, sidecars ffmpeg/ffprobe, icônes. **À porter.**
- **DX-8 — Web + Dokploy** : build wasm + serveur Axum, uploads/téléchargements (import/export ZIP, médias), SSE jobs/téléchargements, CSP, durcissement exposition réseau, Dockerfile/conteneur, déploiement sur Dokploy via MCP `dokploy-applix`, tests des parcours hébergés avec `agent-browser`. **À définir/porter.**
- **DX-13 — Découpage multi-parties fiable** : corriger le bug « un seul épisode » (ex. Le Corbeau et le Renard = 2 parties / 2 vidéos) ; règle durée > 90 s ⇒ ≥ 2 épisodes, couverture complète, nombre de parties manuel/auto, tests de régression. **À porter.**
- **DX-14 — Métadonnées de publication manuelle** : titre, description/caption, tags/hashtags, mention IA par épisode/plateforme, édition, copie un clic, export JSON. **À porter.**
- **DX-15 — Publication automatique réseaux sociaux** : connecteurs configurables (treg MCP/Postiz/APIs TikTok/YouTube/Instagram/Facebook), Réglages → Publication, publication un clic via job, statut/retry, tests. **À porter.**
- **DX-9 — Qualité, CI, release, docs** : tests workspace, golden render, CI GitHub Actions, workflow release desktop, doc réconciliée, audit sécurité, E2E réel. **À faire.**
- **DX-10 — Validation E2E desktop + web** avec vraies clés (voir [E2E_DESKTOP.md](E2E_DESKTOP.md)) et parcours web Dokploy via `agent-browser`. **En attente.**
- **DX-11 — Auth par défaut** : compte seedé `admin` / `story-creator` haché (Argon2id), écran de connexion desktop/web, changement identifiant/mot de passe dans Réglages → Compte, session web/CSRF, tests sécurité. **À porter.**
- **DX-12 — Défauts éditables** : aucune URL d’API ni aucun modèle figé ; profils fournisseurs (URL/modèles texte/image/TTS/priorité/activation) éditables dans Réglages → Fournisseurs IA, réinitialisation des seeds, presets styles/voix/plateformes éditables. **À porter.**

## Statut (2026-12-22)

- DX-0 scaffold Dioxus 0.7.1 : **terminé** (workspace 5 crates, `Cargo.toml`, docs adaptées).
- DX-6 UI Dioxus : **portée** dans `packages/ui` (routes `/`, `/wizard`, `/studio`, `/settings`, composants partagés, `api_client`, état réactif/signaux, thème sombre/clair/système, DebugPanel dev redacté, accessibilité/responsive/motion réduit, tests UI).
- DX-1 fondations backend : **porté** dans `packages/api` (AppState, SQLite/migrations, stockage/manifeste/ZIP, JobManager, binaires ffmpeg/ffprobe + Kokoro embarqué, security, server functions projets/jobs/settings, tests).
- Kokoro TTS local : **intégré** dans `packages/api/src/kokoro.rs` (téléchargement vérifié du modèle/voix, synthèse WAV 24 kHz en cache, provider `local-kokoro`, test de synthèse réel ignoré).
- DX-5 montage, sous-titres, animations et QA : **porté** dans `packages/api` (`platform.rs`, `subtitles.rs`, `render.rs`, `qa.rs`, server functions `platform_*`, `project_animation_*`, `subtitle_*`, `render_*`, handler job `render`, tests réels ffmpeg).
- DX-4 production média : **porté** dans `packages/api` (`voice.rs`, `local_tts.rs`, `pronunciation.rs`, `library.rs`, `production.rs`, `soundtrack.rs`, `review.rs`, server functions et tests ; Kokoro local intégré et Piper retiré).
- DX-3 moteur narratif et storyboard : **porté** dans `packages/api` (`bible.rs`, `script.rs`, `storyboard.rs`, server functions `project_bible_*`, `character_*`, `script_*`, `episode/scene/line_*`, `storyboard_*`, tests).
- DX-2 fournisseurs IA et médias cloud : **porté** dans `packages/api` (providers + clés keyring/env, texte genai JSON, images/TTS cloud avec cache, retries et fallback, presets styles/lieux/voix, prompts).
- Fonctionnalités métier restantes : desktop natif (DX-7), durcissement web/Dokploy (DX-8), CI/release (DX-9), E2E (DX-10), auth par défaut (DX-11), défauts éditables partout (DX-12), découpage multi-parties fiable (DX-13), métadonnées manuelles (DX-14), publication automatique (DX-15).
- Documentation : copiée et adaptée à Dioxus (`README.md`, `docs/ARCHITECTURE.md`, `docs/API.md`, `docs/ROADMAP.md`, guides, licences, sécurité).
- GitHub : description et topics alignés sur le portage Dioxus.

Voir les descriptions détaillées et critères d'acceptation dans Kaneo.
