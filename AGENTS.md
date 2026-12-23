# Story Creator DX — instructions agents

Portage Dioxus du projet Tauri [`STIFLEUR390/story-creator`](https://github.com/STIFLEUR390/story-creator) (app local-first de vidéos 9:16 : IA texte/image/voix, ffmpeg). Le backend (DX-1→DX-5), l'UI Dioxus (DX-6), le desktop natif (DX-7), la cible web/Dokploy (DX-8) et la CI/release/docs (DX-9) sont portés ; DX-10→DX-15 restent à porter.

À lire en début de session : `.ai-memory/index.md`. Docs de référence : `docs/ROADMAP.md` (étapes DX-0→DX-15 et état réel), `docs/ARCHITECTURE.md` (cible), `docs/API.md` (server functions, remplace l'ancien `IPC.md`), `docs/SECURITY_AUDIT.md`, `docs/TTS_FR_PRONUNCIATION_AGENT.md` (base de connaissances de l'agent LLM de prétraitement phonétique français).

## Stack et domaine (cible)

- **UI** : Dioxus 0.7 fullstack (`dioxus = "0.7.10"`, features `router` + `fullstack`), composants `rsx!` dans `packages/ui`. Routes : `/` (projets), `/wizard` (assistant), `/studio` (atelier), `/settings` (réglages).
- **Backend** : server functions Dioxus (`#[post("/api/...")]` / `#[get]` / `#[server]`) exposées sur Axum ; SQLite (`rusqlite`, migrations 0001→0007), fichiers projets (`manifest.json`, `media/`, `out/`, `cache/`), jobs persistants, ffmpeg/ffprobe, keyring OS, `genai` (texte), `reqwest` (images/TTS).
- **IA** : profils seedés FreeLLMAPI prioritaire (`https://ia-freellmapi.applix.fr/v1`, modèle `auto`) et OpenRouter en secours (`https://openrouter.ai/api/v1`, `openrouter/auto`), mais **aucune URL d'API ni aucun modèle n'est figé** : tout est éditable dans Réglages → Fournisseurs (nom, URL, modèles texte/image/TTS, priorité, activation, clé) avec réinitialisation aux défauts et ajout d'endpoints OpenAI-compatibles. Clés API dans le keyring OS uniquement (`STORY_CREATOR_API_KEY_<ID>` en fallback dev), jamais dans SQLite/exports/logs.
- **Compte** : un compte est seedé au premier lancement (`admin` / `story-creator`, haché Argon2id, surchargeable par `STORY_CREATOR_AUTH_USER` / `STORY_CREATOR_AUTH_PASSWORD`). L'écran de connexion et la session web (DX-11) ne sont **pas** portés : aucune requête n'est authentifiée aujourd'hui, ne pas supposer le déploiement web protégé.
- **Rendu** : ffmpeg/ffprobe, 1080×1920 9:16, 30 fps, H.264/AAC 48 kHz, faststart, variantes TikTok/YouTube Shorts/Instagram Reels/Facebook Reels.
- **Découpage multi-parties** : un conte trop long pour une seule vidéo doit produire plusieurs épisodes/parties (« Le Corbeau et le Renard » = **2 parties / 2 vidéos**). Règle : durée totale estimée > 90 s (ou > seuil plateforme) ⇒ au moins 2 épisodes de 55–90 s, sans troncature ; l'utilisateur peut aussi forcer le nombre de parties. Ne jamais reproduire le bug d'un seul épisode qui coupe l'histoire.
- **Métadonnées & publication** : générer titre, description/caption, tags/hashtags, mention IA et métadonnées de publication par épisode/plateforme, **éditables et copiables** pour publication manuelle. Publication automatique **en un clic** depuis Studio via des APIs sociales configurables dans Réglages (TikTok, YouTube, Instagram, Facebook ; passerelle treg ou Postiz ou APIs directes), clés/OAuth dans le keyring, jobs de publication avec statut/retry. Voir la section treg plus bas.
- **Données** : dossier app data `story-creator` (`directories`, surcharge `STORY_CREATOR_DATA_DIR`) contenant `story-creator.db` + `projects/<id>/`. **SQLite reste la base retenue** (local-first, desktop + web auto-hébergé) ; ne changer que si un besoin multi-utilisateur documenté apparaît.
- **TTS** : **Kokoro TTS local** dans `packages/api/src/kokoro.rs` (`kokoro-micro` + Kokoro-82M `kokoro-v1.0.onnx`, voix `voices-v1.0.bin` / `ff_siwis`, Apache-2.0 + voix CC-BY 4.0 SIWIS). Modèle/voix (~354 Mo) téléchargés à la demande dans `models/kokoro/` (SHA-256 vérifié, surcharge `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH`), WAV 24 kHz en cache `cache/tts`. Piper est retiré (plus de binaire ni de sidecar). DX-4 est porté : catalogue `local_tts_*` (reprise/annulation/SHA-256), lexique `pronunciation_*` (règles orthographiques + règles `ipa` converties en phonèmes Kokoro et injectées pour l'audio seul), orchestration voix ligne par ligne (`voice_*`, timings/`lineIds`), bibliothèque médias, images par lots de 3, bande son (ducking/loudnorm -16 LUFS), revue/planche contact. Réécriture phonétique française par LLM dans `phonetic.rs` / `pronunciation_rewrite_text` (option `usePhoneticLlm` de `voice_generate_episode`) ; suivre `docs/TTS_FR_PRONUNCIATION_AGENT.md`.

## Workspace et conventions

- Workspace Cargo dans `packages/` : `ui` (composants partagés, dépend d'`api`), `api` (server functions), entrées `web`, `desktop`, `mobile` (réserve).
- Features par crate : `web = ["dioxus/web"]`, `desktop = ["dioxus/desktop", "dep:api", "api/server", ...dépendances natives rfd/notify/open/reqwest/minisign]` (le client desktop embarque le backend en processus), `mobile = ["dioxus/mobile"]`, `server = ["dioxus/server", "ui/server", "api/server"]`. Garder cette structure pour que `dx` détecte client/serveur.
- État du code : `packages/api` expose les server functions DX-1→DX-5 (projets/stockage, jobs, settings, providers, styles, médias, bible/scénario/storyboard, production voix/images/soundtrack, rendering/QA, prononciation/TTS Kokoro). `packages/ui` expose `App` + `Route` (layout `AppShell`) et les modules `api_client/*` (un module par domaine), `state` (contexte `AppUi`, toasts, préférences persistées dans `settings` sous `ui_*`), `components/*`, `features/*` (`dashboard.rs`, `wizard.rs`, `studio.rs`, `settings.rs`), `debug` (DebugPanel dev uniquement) ; `packages/{web,desktop,mobile}/src/main.rs` lancent `ui::App`. CSS : tokens et composants dans `packages/ui/assets/app.css` (thèmes `dark`/`light`/`system`, responsive 360→1920, safe zones, `prefers-reduced-motion` et `data-motion`).
- UI : jamais d'appel server function direct depuis un composant — passer par `packages/ui/src/api_client` ; préférences UI via `settings_get/set` (clés `ui_theme`, `ui_animations_enabled`, `ui_notifications_enabled`, `ui_current_project_id`, `ui_current_episode_id`) ; DebugPanel visible seulement en `debug_assertions` (Ctrl/⌘+D) avec redaction des champs sensibles ; transferts navigateur (import ZIP/média/musique, export ZIP) via `upload_stage_file` / `project_export_zip_transfer` (base64, ≤ 64 Mo).
- Portage strict : ne pas réintroduire Tauri, Astro, React ni dépendances JS dans l'application (le prototype est une référence, pas du code à copier tel quel).
- Toute logique serveur (SQLite, fichiers, ffmpeg, clés) reste dans `api` ; les APIs natives (dialogues `rfd`, notifications, updates, single-instance) dans `desktop`, exposées aux server functions par le bridge `DesktopOps` (`api/src/desktop_bridge.rs`).
- Dioxus 0.7 : pas de `cx`, `Scope`, `use_state` ; utiliser signaux/hooks/`use_server_future` (premier rendu hydration-identique). Assets via `asset!("/assets/...")` relatif au crate.
- Erreurs API : `ApiError { code, message }` (`VALIDATION_ERROR`, `NOT_FOUND`, `CONFLICT`, `INTERNAL_ERROR`) sérialisée et convertible en statut HTTP.

## Prototype de référence (`prototype/`)

Prototype React/Vite local-first copié **sans `node_modules`, lockfiles ni build** ; il ne fait pas partie du workspace Cargo et ne doit pas être importé/compilé dans l'app. Son `README.md` mentionne un scaffold `src-tauri/` absent du dossier copié.

- **Utilité** : guide visuel, fonctionnel et de contrat d'UX pour le portage Dioxus. Source des libellés, écrans, états, tokens et interactions. À lire avec `prototype/DESIGN-HANDOFF.md` (contrat visuel : tokens, responsive 360→1920, accessibilité) et `prototype/DESIGN-MANIFEST.json` (écrans/modules/tokens/interactions).
- **Design** : `prototype/src/index.css` contient les variables CSS (thèmes sombre/clair : `--bg`, `--surface`, `--border`, `--text`, `--accent` teal `#5eead4`/`#2dd4bf`, `--danger`, `--warn`, `--ok`, `--radius`, `--shadow`, police sans système). Reprendre ces tokens dans le CSS Dioxus plutôt que d'inventer une palette.
- **Écrans** : `src/features/{dashboard,wizard,studio,settings}/` → routes `/`, `/wizard`, `/studio`, `/settings` ; composants partagés `src/components/` (`AppShell`, `JobQueue`, `StoryboardEditor`, `VideoPreview916`, `SubtitleOverlay`, `QaPanel`, `Waveform`, `ConfirmDialog`, `ui/*`) ; hooks `src/hooks/` (`useProjects`, `useWizard`, `useStudio`, `useJobs`, `useSettings`) ; store `src/store/` (Zustand pour préférences UI uniquement).
- **Mocks et contrats** (`src/lib/`) : `db.ts` (Dexie/IndexedDB), `mock-ai.ts` (découpage déterministe, prompts, sous-titres), `mock-images.ts` (SVG déterministe + cache par hash), `mock-voice.ts` (WAV data URL + `durationMs`), `jobs.ts` (progression/logs/`AbortController`), `export.ts` (manifeste JSON + HTML autonome), `platform/{web,desktop}.ts` (adaptateur fichiers/notifications/keyring), `validation.ts`, `redaction.ts`. États métier simulés, démo « Le Corbeau et le Renard » chargée au démarrage.
- **Portage attendu** : `features` + `components` → `packages/ui` ; hooks/store → signaux/`use_resource` ; `lib/db.ts` → SQLite `packages/api` ; `mock-ai/images/voice` → vrais providers `packages/api` ; `jobs.ts` → `JobManager` ; `platform/*` → server functions + `packages/desktop` ; `export.ts` → rendu ffmpeg. Les tests Vitest de `prototype/src/test/` servent de cas de référence, pas de suite active.

## Commandes

```bash
# Vérifications (ordre CI)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p desktop --features desktop        # tests natifs desktop

# Web / desktop
dx build --web --package web                   # nécessite wasm32-unknown-unknown
dx serve --web --package web --port 8123
dx serve --desktop --package desktop
dx build --desktop --package desktop
node scripts/fetch-ffmpeg.mjs                   # sidecars ffmpeg/ffprobe
dx bundle --desktop --package desktop --package-types deb --package-types rpm

# Web en conteneur (Dockerfile multi-stage + stack web/Traefik)
docker compose up --build
```

- Smoke tests réels (ignorés par défaut) : `STORY_CREATOR_API_KEY_FREELLMAPI=... cargo test -p api real_freellmapi -- --ignored` (idem `real_openrouter` avec `STORY_CREATOR_API_KEY_OPENROUTER`).
- `dx` installé : 0.7.12 ; `dioxus` épinglé à 0.7.10 (dernière version publiée sur crates.io). `dx` avertit d'une incompatibilité mais le build web fonctionne — ne pas passer à `0.8.0-alpha`.
- Le port 8080 est occupé par un proxy sur cette machine : lancer le web sur `--port 8123` (ou autre) et tester avec `curl --noproxy '*'`.
- Build desktop Linux : dépendances système installées (`pkg-config`, `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libxdo-dev`) ; `dx build --desktop` construit aussi le serveur (`api/server`) dans un profil séparé.
- Sidecars : `node scripts/fetch-ffmpeg.mjs` télécharge les binaires dans `packages/desktop/binaries/` (gitignoré, suffixés par target : `ffmpeg-<target>`, résolus en dev par `binaries.rs`) ; `Dioxus.toml` les déclare en `external_bin` et le bundle les copie à côté de l'exécutable. Kokoro n'a pas de binaire externe (ONNX Runtime embarqué) : modèle/voix téléchargés au premier usage avec progression réelle en octets (`local_tts_download_status`, annulation `local_tts_cancel_download`).
- Web : `packages/web/src/main.rs` monte un Axum explicite (CSP, en-têtes de sécurité, limite de corps 96 Mo, rejet CSRF par `Origin`) ; `Dockerfile`/`docker-compose.yml` construisent l'image (ffmpeg inclus) avec volume `/data`.
- CI/release GitHub Actions : `.github/workflows/ci.yml` (fmt, clippy `-D warnings`, tests workspace, `dx build --web`), `release-desktop.yml` (tag `v*` : sidecars ffmpeg, `dx bundle` Linux `deb` + `rpm`, signature minisign + `latest.json` si `MINISIGN_SECRET_KEY`, release GitHub) et `deps.yml` (veille hebdomadaire `cargo audit`).

## Pièges connus

- Desktop fullstack : la feature `desktop` active `api/server` pour exécuter les server functions en processus (pas de serveur HTTP local). Le `with_navigation_handler` doit laisser passer `dioxus://` et `http(s)://dioxus.*`, sinon la webview reste blanche ; les liens externes passent par `open::that`.
- CSP web : garder `script-src 'unsafe-inline'` (scripts d'hydratation SSR inline de Dioxus), sinon `atob(undefined)` casse l'hydratation ; `'unsafe-eval'`/`'wasm-unsafe-eval'` sont requis par l'interpréteur wasm.
- Bundle : les tailles d'icônes de `Dioxus.toml` doivent être uniques (le bundler RPM refuse les doublons de destination).
- `[patch.crates-io]` (Cargo.toml racine) remplace `ort-sys` et `kokoro-micro` par `vendor/ort-sys` et `vendor/kokoro-micro` (patch TLS Rustls pour builder sans OpenSSL) : ce sont des crates patchées localement, pas celles de crates.io.
- `dx` construit client et serveur pour les crates fullstack ; ne pas paralléliser les builds lourds (conteneur ~2,5 Go de RAM).

## Workflow git obligatoire

- **Après chaque tâche accomplie : commit et push sur la branche principale (`main`)** (`git add … && git commit -m … && git push origin main`). Ne pas laisser une tâche terminée non poussée.
- Mettre à jour la tâche Kaneo correspondante (statut `done` via `update_task_status` avec le slug de colonne) au même moment.

## Sentry

- Intégration SDK directe : crate `sentry` (rustls) dans `packages/api` via `api::observability::init(service)`, appelée au démarrage des entrées serveur web (`packages/web`) et desktop, plus `sentry-tower` sur le routeur Axum web (capture des réponses 5xx).
- DSN uniquement par variable d'environnement : `STORY_CREATOR_SENTRY_DSN` (ou `SENTRY_DSN` standard). Jamais de DSN ni de clé dans le dépôt, SQLite, les exports ou les logs.
- Variables optionnelles : `STORY_CREATOR_ENVIRONMENT` / `SENTRY_ENVIRONMENT` (défaut `development`/`production` selon le build) ; la release est `story-creator@<version>`.
- Projet Rustrak « Story Creator DX » (id 12) : le DSN se copie depuis l'interface Rustrak et se configure dans l'environnement de déploiement.

## Kaneo (suivi projet)

- Workspace : **Aplix** — `GAiYlKA3Nr2yEh3Ea40IY0f0tvK4rjQ0`.
- Projet Dioxus : **Story Creator DX** — id `lyj9bw2vm8noqql48r12q7rs`, slug `SCDX`, icône 🎬.
- Projet Tauri d'origine (historique, ne pas y créer les tâches DX) : **Story-Creator** — id `n7dn15nl1f9mlh18dx2auqw6`, slug `STO` (tâches STO-1 à STO-47).
- Les tâches de portage reprennent le préfixe `DX-` (voir `docs/ROADMAP.md`).
- MCP Kaneo : `create_task` prend `projectId` (nouveau projet), `status` est le **slug de colonne** obtenu via `list_project_columns` (`to-do`, `in-progress`, `in-review`, `done`) ; `update_task_status` attend aussi ce slug ; les sous-tâches se créent via `create_task` puis `create_task_relation` (`relationType: "subtask"`, source = parent, target = enfant) ; `get_task` n'inclut pas les champs custom (`get_task_custom_field_values`).
- Arborescence des tâches créée dans Kaneo : DX-0 (scaffold, Done), DX-1 fondations backend, DX-2 fournisseurs IA, DX-3 moteur narratif, DX-4 production média (TTS Kokoro), DX-5 montage/rendu/QA, DX-6 UI Dioxus, DX-7 desktop natif, DX-8 web + déploiement Dokploy + tests navigateur, DX-9 qualité/CI/release/docs, DX-10 validation E2E, DX-11 auth par défaut, DX-12 défauts éditables (URLs API/modèles/presets), DX-13 découpage multi-parties, DX-14 métadonnées de publication manuelle, DX-15 publication automatique réseaux sociaux (treg/APIs configurables).

## treg MCP et publication réseaux sociaux

- **treg** (`treg` MCP, `https://treg.to/mcp/`) expose un catalogue d'APIs et de modèles ; utiliser `catalog_search` → `catalog_get` → `call` (chiffrer avant tout appel payant ; les endpoints sociaux ci-dessous sont gratuits avec compte connecté).
- Endpoints catalogués pour la publication : `tiktok.tiktok.video.publish.init` (+ `tiktok.tiktok.publish.status`), `youtube.youtube.video.upload`, `instagram.instagram.media.container.create` + `instagram.instagram.post.publish`, `facebook.facebook.page.video.create`, et la passerelle multi-réseaux `postiz.postiz.media.upload` + `postiz.postiz.post.create` (type `now`/`schedule`/`draft`). Dans l'app, l'utilisateur configure dans Réglages → Publication : provider actif (treg/Postiz/API directe), URL d'API, compte/ID de chaîne, clé/OAuth (keyring), visibilité par défaut.
- **Métadonnées manuelles** : générer titre, description/caption, tags/hashtags, mention contenu IA par épisode et par plateforme, éditables et copiables (boutons copier) + export JSON, même sans publication automatique connectée.
- **Publication en un clic** : depuis Studio, le job de publication utilise les métadonnées de l'épisode, le MP4 rendu et la config du compte ; suivi progression/erreurs/retry, aucun secret dans SQLite/exports/logs.

## Hébergement web (Dokploy) et tests navigateur

- **Déploiement** : l'app web est déployée sur **https://story-creator.applix.fr** (Dokploy, projet « Story Creator », app `story-creator-dx`, volume `story-creator-data` monté sur `/data`) via le MCP `dokploy-applix`. Piège : `application-redeploy` (`rebuildApplication`) réutilise le code déjà cloné ; pour prendre un nouveau commit, utiliser `application-deploy`.
- **Tests de l'app** : utiliser `agent-browser` sur l'URL Dokploy ou en local sur `http://127.0.0.1:8123` (pas de proxy sur localhost) ; vérifier les parcours `/`, `/wizard`, `/studio`, `/settings` et les erreurs console/réseau. Pas d'authentification web tant que DX-11 n'est pas portée : ne pas exposer l'instance publiquement sans protection au niveau du reverse proxy.
