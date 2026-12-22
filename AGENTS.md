# Story Creator DX — instructions agents

Portage Dioxus du projet Tauri [`STIFLEUR390/story-creator`](https://github.com/STIFLEUR390/story-creator) (app local-first de vidéos 9:16 : IA texte/image/voix, ffmpeg). Le backend (DX-1→DX-5), l'UI Dioxus (DX-6), le desktop natif (DX-7), la cible web/Dokploy (DX-8) et la CI/release/docs (DX-9) sont portés ; les fonctionnalités DX-10→DX-15 restent à porter. Docs de référence : `docs/ROADMAP.md` (étapes DX-0→DX-15 et état réel), `docs/ARCHITECTURE.md` (cible), `docs/API.md` (server functions, remplace l'ancien `IPC.md`), `docs/SECURITY_AUDIT.md`, `docs/TTS_FR_PRONUNCIATION_AGENT.md` (base de connaissances pour l'agent LLM de prétraitement phonétique français à configurer en DX-4), `.ai-memory/index.md`.

## Stack et domaine (cible)

- **UI** : Dioxus 0.7 fullstack (`dioxus = "0.7.10"`, features `router` + `fullstack`), composants `rsx!` dans `packages/ui`. Routes : `/` (projets), `/wizard` (assistant), `/studio` (atelier), `/settings` (réglages).
- **Backend** : server functions Dioxus (`#[post("/api/...")]` / `#[get]` / `#[server]`) exposées sur Axum ; SQLite (`rusqlite`, migrations 0001→0007), fichiers projets (`manifest.json`, `media/`, `out/`, `cache/`), jobs persistants, ffmpeg/ffprobe, keyring OS, `genai` (texte), `reqwest` (images/TTS).
- **IA** : profils seedés FreeLLMAPI prioritaire (`https://ia-freellmapi.applix.fr/v1`, modèle `auto`) et OpenRouter en secours (`https://openrouter.ai/api/v1`, `openrouter/auto`), mais **aucune URL d’API ni aucun modèle n’est figé** : tout est éditable dans Réglages → Fournisseurs (nom, URL, modèles texte/image/TTS, priorité, activation, clé) avec réinitialisation aux défauts et ajout d’endpoints OpenAI-compatibles. Clés API dans le keyring OS uniquement, jamais dans SQLite/exports/logs.
- **Auth (desktop + web)** : login et mot de passe par défaut seedés au premier lancement — identifiant `admin`, mot de passe `story-creator` — stockés hachés (Argon2id), modifiables dans Réglages → Compte. Les valeurs par défaut sont dans le seed, pas en dur dans la logique.
- **Rendu** : ffmpeg/ffprobe, 1080×1920 9:16, 30 fps, H.264/AAC 48 kHz, faststart, variantes TikTok/YouTube Shorts/Instagram Reels/Facebook Reels.
- **Découpage multi-parties** : un conte trop long pour une seule vidéo doit produire plusieurs épisodes/parties (ex. « Le Corbeau et le Renard » = **2 parties / 2 vidéos**). Règle : durée totale estimée > 90 s (ou > seuil plateforme) ⇒ au moins 2 épisodes, chacun 55–90 s, sans troncature ; l’utilisateur peut aussi forcer le nombre de parties dans l’assistant. Ne jamais reproduire le bug d’un seul épisode qui coupe l’histoire.
- **Métadonnées & publication** : générer pour chaque épisode/plateforme titre, description/caption, tags/hashtags, mention IA et métadonnées de publication, **éditables** et copiables pour publication manuelle. Publication automatique **en un clic** depuis Studio via les APIs réseaux sociaux configurables dans Réglages (TikTok, YouTube, Instagram, Facebook ; passerelle treg ou Postiz ou APIs directes), clés/OAuth dans le keyring, jobs de publication avec statut/retry. Voir la section treg ci-dessous.
- **Base de données** : **SQLite** (`rusqlite`) reste la base retenue (local-first, desktop + web auto-hébergé) ; pas de Postgres/pgrust nécessaire pour le mono-utilisateur. Context7 n’a pas de lib `pgrust` ; ne changer de base que si un besoin multi-utilisateur documenté apparaît.
- **Données** : dossier app data `story-creator` (`directories`, surcharge `STORY_CREATOR_DATA_DIR`), `story-creator.db` + `projects/<id>/`.
- **TTS** : **Kokoro TTS local** intégré dans `packages/api/src/kokoro.rs` (`kokoro-micro` + Kokoro-82M `kokoro-v1.0.onnx`, voix `voices-v1.0.bin` / `ff_siwis`, Apache-2.0 + voix CC-BY 4.0 SIWIS). Modèle et voix sont téléchargés à la demande dans `models/kokoro/` (SHA-256 vérifié, surcharge `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH`), synthèse WAV 24 kHz en cache `cache/tts`. Piper est retiré (plus de binaire ni de sidecar). Catalogue `local_tts_*` (reprise/annulation/SHA-256), lexique de prononciation par projet (`pronunciation_*` ; règles orthographiques + règles `ipa` converties en phonèmes Kokoro et injectées pour l'audio seul), orchestration voix ligne par ligne (`voice_*`, timings/`lineIds`), bibliothèque médias, images par lots de 3, bande son (ducking/loudnorm -16 LUFS) et revue/planche contact sont portés (DX-4). La réécriture phonétique française par LLM (nombres, sigles, homographes, liaisons, contrat JSON et garde-fous) est portée dans `phonetic.rs` / `pronunciation_rewrite_text` (options `usePhoneticLlm` dans `voice_generate_episode`) ; utiliser la base de connaissances `docs/TTS_FR_PRONUNCIATION_AGENT.md`.

## Workspace et conventions

- Workspace Cargo dans `packages/` : `ui` (composants partagés, dépend d'`api`), `api` (server functions), entrées `web`, `desktop`, `mobile` (réserve).
- Features par crate : `web = ["dioxus/web"]`, `desktop = ["dioxus/desktop", "dep:api", "api/server", ...dépendances natives rfd/notify/open/reqwest/minisign]` (le client desktop embarque le backend en processus), `mobile = ["dioxus/mobile"]`, `server = ["dioxus/server", "ui/server", "api/server"]` ; garder cette structure pour que `dx` détecte client/serveur.
- État actuel du code : `packages/api` expose les server functions DX-1→DX-5 (projets/stockage, jobs, settings, providers, styles, médias, bible/scénario/storyboard, production voix/images/soundtrack, rendering/QA, prononciation/TTS Kokoro). `packages/ui` expose `App` + `Route` (layout `AppShell`) et les modules `api_client/*` (un module par domaine, tous les appels passent par là), `state` (contexte `AppUi`, toasts, préférences persistées dans `settings` sous `ui_*`), `components/*` (primitives + composants partagés), `features/*` (dashboard `/`, wizard `/wizard`, studio `/studio`, settings `/settings`), `debug` (DebugPanel dev uniquement) ; `packages/{web,desktop,mobile}/src/main.rs` lancent `ui::App`. CSS : tokens et composants dans `packages/ui/assets/app.css` (thèmes `dark`/`light`/`system`, responsive 360→1920, safe zones, `prefers-reduced-motion` et `data-motion`).
- UI : jamais d'appel server function direct depuis un composant — passer par `packages/ui/src/api_client` ; préférences UI via `settings_get/set` (clés `ui_theme`, `ui_animations_enabled`, `ui_notifications_enabled`, `ui_current_project_id`, `ui_current_episode_id`) ; DebugPanel visible seulement en `debug_assertions` (Ctrl/⌘+D) avec redaction des champs sensibles ; pas d'import/upload web finalisé avant DX-8 (les actions natives desktop DX-7 passent par le bridge `DesktopOps`).
- Portage strict : ne pas réintroduire Tauri, Astro, React ni dépendances JS dans l'application (le prototype est une référence, pas du code à copier tel quel).
- Front → backend via server functions `packages/api` ; toute logique serveur (SQLite, fichiers, ffmpeg, clés) reste dans `api`, les APIs natives (dialogues `rfd`, notifications, updates, single-instance) dans `desktop`.
- Dioxus 0.7 : pas de `cx`, `Scope`, `use_state` ; utiliser signaux/hooks/`use_server_future` (premier rendu hydration-identique). Assets via `asset!("/assets/...")` relatif au crate.
- Erreurs API : `ApiError { code, message }` (`VALIDATION_ERROR`, `NOT_FOUND`, `CONFLICT`, `INTERNAL_ERROR`) sérialisée et convertible en statut HTTP.

## Prototype de référence (`prototype/`)

Prototype React/Vite local-first copié **sans `node_modules`, lockfiles ni build** ; il ne fait pas partie du workspace Cargo et ne doit pas être importé/compilé dans l'app. Son `README.md` mentionne un scaffold `src-tauri/` absent du dossier copié.

- **Utilité** : guide visuel, fonctionnel et de contrat d'UX pour le portage Dioxus. Source des libellés, écrans, états, tokens et interactions. À lire avec `prototype/DESIGN-HANDOFF.md` (contrat visuel : tokens, responsive 360→1920, accessibilité) et `prototype/DESIGN-MANIFEST.json` (écrans/modules/tokens/interactions).
- **Design** : `prototype/src/index.css` contient les variables CSS (thèmes sombre/clair : `--bg`, `--surface`, `--border`, `--text`, `--accent` teal `#5eead4`/`#2dd4bf`, `--danger`, `--warn`, `--ok`, `--radius`, `--shadow`, police sans système). Reprendre ces tokens dans le CSS Dioxus plutôt que d'inventer une palette.
- **Écrans** : `src/features/{dashboard,wizard,studio,settings}/` → routes `/`, `/wizard`, `/studio`, `/settings` ; composants partagés `src/components/` (`AppShell`, `JobQueue`, `StoryboardEditor`, `VideoPreview916`, `SubtitleOverlay`, `QaPanel`, `Waveform`, `ConfirmDialog`, `ui/*`) ; hooks `src/hooks/` (`useProjects`, `useWizard`, `useStudio`, `useJobs`, `useSettings`) ; store `src/store/` (Zustand pour préférences UI uniquement).
- **Mocks et contrats** (`src/lib/`) : `db.ts` (Dexie/IndexedDB), `mock-ai.ts` (découpage déterministe, prompts, sous-titres), `mock-images.ts` (SVG déterministe + cache par hash), `mock-voice.ts` (WAV data URL + `durationMs`), `jobs.ts` (progression/logs/`AbortController`), `export.ts` (manifeste JSON + HTML autonome), `platform/{web,desktop}.ts` (adaptateur fichiers/notifications/keyring), `validation.ts`, `redaction.ts`. États métier simulés, ISR/démo « Le Corbeau et le Renard » chargée au démarrage.
- **Portage attendu** : `features` + `components` → `packages/ui` ; hooks/store → signaux/`use_resource` ; `lib/db.ts` → SQLite `packages/api` ; `mock-ai/images/voice` → vrais providers `packages/api` ; `jobs.ts` → `JobManager` ; `platform/*` → server functions + `packages/desktop` ; `export.ts` → rendu ffmpeg. Les tests Vitest de `prototype/src/test/` servent de cas de référence, pas de suite active.

## Workflow git obligatoire

- **Après chaque tâche accomplie : faire un commit et un push sur la branche principale (`main`)** (`git add … && git commit -m … && git push origin main`). Ne pas laisser une tâche terminée non poussée.
- Mettre à jour la tâche Kaneo correspondante (statut `done` via `update_task_status` avec le slug de colonne) au même moment.

## Commandes utiles

```bash
cargo check --workspace
cargo test --workspace
dx build --web --package web
dx serve --web --package web --port 8123
node scripts/fetch-ffmpeg.mjs
dx build --desktop --package desktop
dx bundle --desktop --package desktop

# Web en conteneur (Dockerfile multi-stage + stack web/Traefik)
docker compose up --build
```

- Logos/icônes repris du projet Tauri : `app-icon.png` (1024), `packages/web/assets/{logo.png,favicon.png,favicon.ico}`, `packages/ui/assets/logo.png`, `packages/desktop/assets/{icon.png,icon.ico}` et `packages/desktop/assets/icons/` (PNG/ICO/ICNS, y compris variantes Windows).
- `dx` installé : 0.7.12 ; `dioxus` épinglé à 0.7.10 (dernière version publiée sur crates.io). `dx` affiche un avertissement d'incompatibilité mais le build web fonctionne — ne pas passer à `0.7.12` (inexistante sur crates.io) ni à `0.8.0-alpha`.
- `cargo check --workspace`, `cargo test --workspace` (96 passés + 10 ignorés), `cargo test -p desktop --features desktop` (2 tests natifs), `dx build --web --package web`, `dx build --desktop --package desktop` et `dx bundle --desktop --package desktop --package-types deb --package-types rpm` (sidecars inclus) vérifiés OK ; `dx serve --web --package web --port 8123` sert HTTP 200 et enregistre `POST /api/echo`.
- Le port 8080 est occupé par un proxy sur cette machine : lancer le web sur `--port 8123` (ou autre) et tester avec `curl --noproxy '*'`.
- Build desktop Linux : dépendances système installées (`pkg-config`, `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libxdo-dev`) ; `dx build --desktop --package desktop` construit aussi le serveur (`api/server`) dans un profil séparé.
- Sidecars ffmpeg/ffprobe : `node scripts/fetch-ffmpeg.mjs` télécharge les binaires dans `packages/desktop/binaries/` (gitignoré) ; `Dioxus.toml` les déclare en `external_bin` et le bundle desktop les copie à côté de l'exécutable. ffmpeg/ffprobe restent requis pour le rendu. Kokoro est embarqué dans le binaire (ONNX Runtime) : aucun binaire TTS externe ; le modèle/les voix (~354 Mo) se téléchargent au premier usage avec progression réelle en octets (`local_tts_download_status`, annulation `local_tts_cancel_download`).
- CI/release GitHub Actions : `.github/workflows/ci.yml` (fmt, clippy `-D warnings`, tests workspace, `dx build --web`), `.github/workflows/release-desktop.yml` (tag `v*` : sidecars ffmpeg, `dx bundle` Linux `deb` + `rpm`, signature minisign + `latest.json` si `MINISIGN_SECRET_KEY`, release GitHub) et `.github/workflows/deps.yml` (veille hebdomadaire `cargo audit`).
- Web déployé : https://story-creator.applix.fr (Dokploy, app `story-creator-dx`, volume `story-creator-data` monté sur `/data`).
- Web : `packages/web/src/main.rs` monte un Axum explicite (en-têtes de sécurité, limite de corps 96 Mo, rejet CSRF par `Origin`) ; `Dockerfile`/`docker-compose.yml` construisent l'image (ffmpeg inclus) avec volume `/data`. Les transferts navigateur (ZIP/média/musique, export ZIP) passent par `upload_stage_file`/`project_export_zip_transfer` (base64, ≤ 64 Mo).

## Sentry

- Intégration SDK directe : crate `sentry` (rustls) dans `packages/api` via `api::observability::init(service)`, appelée au démarrage des entrées serveur web (`packages/web`) et desktop, plus `sentry-tower` sur le routeur Axum web (capture des réponses 5xx).
- DSN uniquement par variable d'environnement : `STORY_CREATOR_SENTRY_DSN` (ou `SENTRY_DSN` standard). Jamais de DSN ni de clé dans le dépôt, SQLite, les exports ou les logs.
- Variables optionnelles : `STORY_CREATOR_ENVIRONMENT` / `SENTRY_ENVIRONMENT` (défaut `development`/`production` selon le build) ; la release est `story-creator@<version>`.
- Projet Rustrak « Story Creator DX » (id 12) : le DSN se copie depuis l'interface Rustrak et se configure dans l'environnement de déploiement.

## Kaneo (suivi projet)

- Workspace : **Aplix** — `GAiYlKA3Nr2yEh3Ea40IY0f0tvK4rjQ0`.
- Projet Dioxus : **Story Creator DX** — id `lyj9bw2vm8noqql48r12q7rs`, slug `SCDX`, icône 🎬.
- Projet Tauri d'origine (historique, ne pas y créer les tâches DX) : **Story-Creator** — id `n7dn15nl1f9mlh18dx2auqw6`, slug `STO` (tâches STO-1 à STO-47).
- Les tâches de portage reprennent le préfixe `DX-` (DX-0 scaffold terminé, DX-1→DX-10 dans `docs/ROADMAP.md`).
- MCP Kaneo : `create_task` prend `projectId` (nouveau projet), `status` est le **slug de colonne** obtenu via `list_project_columns` (`to-do`, `in-progress`, `in-review`, `done`) ; `update_task_status` attend aussi ce slug ; les sous-tâches se créent via `create_task` puis `create_task_relation` (`relationType: "subtask"`, source = parent, target = enfant) ; `get_task` n'inclut pas les champs custom (`get_task_custom_field_values`).
- Arborescence des tâches créée dans Kaneo : DX-0 (scaffold, Done), DX-1 fondations backend, DX-2 fournisseurs IA, DX-3 moteur narratif, DX-4 production média (TTS Kokoro), DX-5 montage/rendu/QA, DX-6 UI Dioxus, DX-7 desktop natif, DX-8 web + déploiement Dokploy + tests navigateur, DX-9 qualité/CI/release/docs, DX-10 validation E2E, DX-11 auth par défaut, DX-12 défauts éditables (URLs API/modèles/presets), DX-13 découpage multi-parties, DX-14 métadonnées de publication manuelle, DX-15 publication automatique réseaux sociaux (treg/APIs configurables).

## treg MCP et publication réseaux sociaux

- **treg** (`treg` MCP, `https://treg.to/mcp/`) expose un catalogue d’APIs et de modèles ; utiliser `catalog_search` → `catalog_get` → `call` (chiffrer avant tout appel payant ; les endpoints sociaux ci-dessous sont gratuits avec compte connecté).
- Endpoints catalogués pour la publication : `tiktok.tiktok.video.publish.init` (+ `tiktok.tiktok.publish.status`), `youtube.youtube.video.upload`, `instagram.instagram.media.container.create` + `instagram.instagram.post.publish`, `facebook.facebook.page.video.create`, et la passerelle multi-réseaux `postiz.postiz.media.upload` + `postiz.postiz.post.create` (type `now`/`schedule`/`draft`). Dans l’app, l’utilisateur configure dans Réglages → Publication : provider actif (treg/Postiz/API directe), URL d’API, compte/ID de chaîne, clé/OAuth (keyring), visibilité par défaut.
- **Métadonnées manuelles** : générer titre, description/caption, tags/hashtags, mention contenu IA par épisode et par plateforme, éditables et copiables (boutons copier) + export JSON, même sans publication automatique connectée.
- **Publication en un clic** : depuis Studio, le job de publication utilise les métadonnées de l’épisode, le MP4 rendu et la config du compte ; suivi progression/erreurs/retry, aucun secret dans SQLite/exports/logs.

## Hébergement web (Dokploy) et tests navigateur

- **Déploiement/test web** : la version web (wasm + serveur Axum) est destinée à être hébergée sur **Dokploy** via le MCP `dokploy-applix` (projet/environnement à créer ou réutiliser, application reliée au dépôt GitHub `STIFLEUR390/story-creator-dx`, domaine généré/validé via `domain-*`). Aucune application Story Creator n’existe encore sur Dokploy au moment de la rédaction : créer l’app dans DX-8, déployer, puis noter l’URL ici.
- **Tests de l’app hébergée** : utiliser `agent-browser` (MCP/skill navigateur) pour naviguer sur l’URL Dokploy, se connecter avec les identifiants par défaut (`admin` / `story-creator`), tester les parcours `/`, `/wizard`, `/studio`, `/settings`, vérifier le changement de mot de passe et les erreurs console/réseau. En local, `dx serve --web --package web --port 8123` + `agent-browser` sur `http://127.0.0.1:8123` (pas de proxy sur localhost).
