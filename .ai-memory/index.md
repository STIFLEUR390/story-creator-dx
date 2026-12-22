# Mémoire projet — story-creator-dx

## Résumé

Portage Dioxus 0.7.10 du projet Tauri `STIFLEUR390/story-creator` (application local-first de création d'épisodes vidéo 9:16 : IA texte/image/voix, Kokoro local, ffmpeg, exports TikTok/Shorts/Reels).

## Structure

- `packages/ui` : UI Dioxus partagée — `app.rs` (App + Route), `api_client/*` (un module par domaine, aucun appel direct depuis les composants), `state.rs` (contexte `AppUi`, toasts, préférences persistées `ui_*`), `components/*` (AppShell, primitives, JobQueue, StoryboardEditor, VideoPreview916, QaPanel, Waveform, MediaThumb), `features/{dashboard,wizard,studio,settings}.rs`, `debug.rs` (DebugPanel dev uniquement), `assets/app.css` (tokens/composants).
- `packages/api` : server functions Dioxus + logique serveur (SQLite, jobs, ffmpeg, providers) — cible du portage.
- `packages/web` : entrée wasm + serveur Axum.
- `packages/desktop` : entrée desktop Dioxus (WebView + serveur local, intégrations natives).
- `packages/mobile` : entrée mobile réservée.
- `docs/` : documentation adaptée (`ARCHITECTURE.md`, `API.md`, `ROADMAP.md`, `TTS_FR_PRONUNCIATION_AGENT.md` (agent LLM phonétique porté dans `phonetic.rs`), guides, licences, sécurité, `E2E_DESKTOP.md`).
- `prototype/` : prototype React/Vite de référence (sans dépendances) servant de guide visuel/fonctionnel pour le portage Dioxus.

## Règles

- Portage du projet Tauri de référence : ne pas réintroduire Tauri/Astro/React/JS.
- Les appels front → backend passent par `packages/ui/src/api_client/` → server functions `packages/api`.
- Les implémentations natives desktop restent dans `packages/desktop` ; les server functions desktop validées vivent dans `packages/api/src/api/desktop.rs` et délèguent au bridge `DesktopOps`, jamais d'API native dans `ui`.
- Le backend est validé aux frontières (voir `docs/SECURITY_AUDIT.md`).
- Préférences UI via les clés `settings` `ui_theme`, `ui_animations_enabled`, `ui_notifications_enabled`, `ui_current_project_id`, `ui_current_episode_id`.
- Le DebugPanel n'existe qu'en `debug_assertions` (raccourci Ctrl/⌘+D) et redacte `apiKey/password/secret/token/authorization`. Les actions d'import/upload média/web attendent DX-8 ; les dialogues/notifications/mises à jour natifs DX-7 passent par le bridge `DesktopOps` (`api/src/desktop_bridge.rs`), enregistré par `packages/desktop` au démarrage (client desktop : backend `api/server` embarqué en processus).

## État

- DX-1 backend porté dans `packages/api` : AppState, SQLite + migrations 0001→0007, stockage projets/manifeste/ZIP, JobManager, binaires ffmpeg/ffprobe, security, server functions projets/jobs/settings (31 tests).
- DX-2 porté dans `packages/api` : providers éditables + secrets keyring/env, texte genai, images/TTS cloud (cache, retries, fallback), presets styles/lieux/voix, prompts.
- DX-5 porté dans `packages/api` : presets plateformes/animations + overrides scènes, styles ASS + templates/overlays + safe zones, moteur ffmpeg (focus 9:16, Ken Burns, xfade 0,35 s, H.264/AAC faststart), QA automatique (ffprobe, 3 frames, black/freeze/silence), aperçu 360p, annulation ffmpeg (~50 ms), golden render 4 plateformes ; 86 tests backend.
- Agent LLM phonétique porté (`phonetic.rs`, `pronunciation_rewrite_text`, options `usePhoneticLlm` dans `voice_generate_episode`) : lexique prioritaire, JSON validé, repli lexique.
- DX-4 production média porté dans `packages/api` : voix off ligne par ligne (cache/signature/`lineIds`/timings), Kokoro local (`models/kokoro/`, catalogue `local_tts_*` avec reprise/annulation/SHA-256), lexique de prononciation par projet (orthographique + IPA converti en phonèmes Kokoro pour la synthèse audio seule), bibliothèque médias, images storyboard par lots de 3, bande son (nappe/musique, ducking, loudnorm -16 LUFS), revue/planche contact ; 76 tests backend, 8 smoke ignorés.
- DX-3 porté dans `packages/api` : bible projet (ton/époque/palette/style), personnages et lieux (CRUD + rafraîchissement prompts/manifeste + obsolescence images), découpage LLM JSON structuré et transactionnel, édition manuelle épisodes/scènes/lignes + réordonnancement + régénération ligne, storyboard `N=ceil(durée/3,6 s)` avec prompts/hash/focus ; 61 tests backend.
- TTS local Kokoro-82M intégré dans `packages/api/src/kokoro.rs` (kokoro-micro/ONNX Runtime, voix `ff_siwis`, modèle/voix vérifiés SHA-256 dans `models/kokoro/`, provider `local-kokoro`) ; Piper retiré ; `vendor/ort-sys` patch TLS Rustls pour build sans OpenSSL. 55 tests backend, 7 smoke ignorés.
- DX-6 UI Dioxus portée (`packages/ui`, `App`/`Route`, pages `/`, `/wizard`, `/studio`, `/settings`, composants partagés, `api_client`, DebugPanel Ctrl+D en `debug_assertions` avec redaction, thème sombre/clair/système, responsive 360→1920, safe zones, `prefers-reduced-motion`, 5 tests UI ; `cargo test --workspace` = 96 passés + 10 smoke ignorés, + 2 tests desktop natif sous `--features desktop`). Entrées `web`, `desktop`, `mobile` lancent `ui::App`.
- DX-7 desktop natif porté (`packages/desktop/src/native.rs`, bridge `DesktopOps`, `Dioxus.toml`, `scripts/fetch-ffmpeg.mjs`, mises à jour GitHub minisign, progression Kokoro réelle via `local_tts_download_status`). Vérifié : `dx build --desktop --package desktop`, `dx build --web --package web`, bundle `.deb` avec sidecars ffmpeg/ffprobe, démarrage du client desktop sous Xvfb + instance unique, progression/annulation Kokoro réelle dans Réglages → Voix via `agent-browser`.
- Restent à porter : DX-8 web/Dokploy + uploads/téléchargements, DX-9 CI/release/docs finales, DX-10 E2E, DX-11 auth par défaut, DX-12 défauts éditables partout, DX-13 découpage multi-parties fiable, DX-14 métadonnées manuelles, DX-15 publication automatique.
- Documentation adaptée le 2026-12-21 ; filenames : `docs/API.md` remplace `docs/IPC.md`.
- DX-8 (web) : https://story-creator.applix.fr déployé sur Dokploy (projet « Story Creator », app `story-creator-dx`, domaine HTTPS Let's Encrypt, volume Docker `story-creator-data` sur `/data`) via `application-deploy`. Piège : `application-redeploy` = `rebuildApplication` réutilise le code déjà cloné ; pour prendre un nouveau commit il faut `application-deploy`. `packages/web/src/main.rs` sert l'app via Axum avec CSP/en-têtes de sécurité/limite de corps/rejet CSRF `Origin` ; imports navigateur via `upload_stage_file` + chemin temporaire (`cache/uploads/`, ≤ 64 Mo) et export ZIP via `project_export_zip_transfer`. `Dockerfile` multi-stage (`dx build --web --release`) + `docker-compose.yml` (volume `/data`, ffmpeg). Déploiement Dokploy : projet « Story Creator », app `story-creator-dx`, domaine `story-creator.applix.fr`.

## Commandes utiles

```bash
node scripts/fetch-ffmpeg.mjs
dx serve --desktop --package desktop
dx build --desktop --package desktop
dx serve --web --package web
cargo check --workspace
cargo test --workspace
cargo test -p desktop --features desktop native::server::tests
node scripts/fetch-ffmpeg.mjs
dx build --desktop --package desktop
dx bundle --desktop --package desktop --package-types deb --package-types rpm
dx build --web --package web
```

## Pièges connus

- Desktop Dioxus fullstack : la fonctionnalité `desktop` active `api/server` pour exécuter les server functions en processus (pas de serveur HTTP local). Le `with_navigation_handler` doit laisser passer `dioxus://` / `http(s)://dioxus.*` sinon la webview reste blanche ; les liens externes passent par `open::that`.
- `Dioxus.toml` (racine) porte le bundle/icônes/`external_bin` ffmpeg/ffprobe ; les sidecars sont dans `packages/desktop/binaries/` (gitignoré) et résolus en dev par `binaries.rs`. Les tailles d'icônes doivent être uniques (RPM refuse les doublons de destination).
- CSP web : `script-src` doit garder `'unsafe-inline'` (scripts d'hydratation SSR inline de Dioxus), sinon `atob(undefined)` casse l'hydratation ; `'unsafe-eval'`/`'wasm-unsafe-eval'` sont nécessaires à l'interpréteur wasm. Les icônes de la liste bundle doivent avoir des tailles uniques (le bundler RPM refuse les doublons de destination), d'où la liste volontairement dédoublonnée.
- CI/release GitHub Actions : `.github/workflows/ci.yml` (fmt, clippy -D warnings, tests workspace, `dx build --web`) et `.github/workflows/release-desktop.yml` (tag `v*` : sidecars ffmpeg puis `dx bundle` Linux `deb` + `rpm`, artefacts et release GitHub).
- `dx` 0.7.12 construit à la fois le client (`desktop`) et un serveur (`server`) pour les crates fullstack ; ne pas paralléliser les builds lourds dans ce conteneur (~2,5 Go de RAM, disque limité).
