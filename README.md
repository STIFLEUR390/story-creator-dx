# Story Creator DX

Application **local-first** pour transformer un conte ou un récit en épisodes vidéo courts au format vertical **9:16**, prêts pour TikTok, YouTube Shorts, Instagram Reels et Facebook Reels.

**Stack cible** : Dioxus 0.7.10 (fullstack Rust) · workspace desktop + web + mobile · SQLite · ffmpeg/ffprobe · Kokoro-82M (TTS local hors ligne intégré).

> **État du portage** : ce dépôt est le portage Dioxus du projet Tauri [`STIFLEUR390/story-creator`](https://github.com/STIFLEUR390/story-creator) (Tauri 2 + Astro/React). Le backend (`packages/api`, DX-1→DX-5), l'UI Dioxus partagée (`packages/ui`, DX-6 : `/`, `/wizard`, `/studio`, `/settings`, composants, `api_client`, DebugPanel dev) et le desktop natif (`packages/desktop`, DX-7 : fenêtre, dialogues `rfd`, instance unique, notifications, mises à jour signées, sidecars ffmpeg/ffprobe) et la cible web (`packages/web`, DX-8 : serveur Axum durci, transferts navigateur, conteneur Docker, déploiement Dokploy) sont portés. La CI/release/docs (DX-9) est en place. Restent à porter : la validation E2E (DX-10), l'authentification par défaut (DX-11), les défauts éditables (DX-12), le découpage multi-parties fiable (DX-13), les métadonnées de publication manuelle (DX-14) et la publication automatique (DX-15).

Les projets, médias et réglages restent sur la machine (SQLite + fichiers dans le dossier de données applicatif). Aucune installation système de ffmpeg n’est nécessaire pour produire une vidéo dès que les sidecars sont embarqués.

## Fonctionnalités cibles (parité avec story-creator)

- **Gestion multi-projets** (`/`) : jaquette, plateformes, statut d’avancement, recherche, archivage, duplication, suppression, import de texte (collé ou fichier `.txt`/`.md`), import/export ZIP.
- **Assistant de création** (`/wizard`) : cadrage (plateforme, format/durée, style, animations, voix locale hors ligne par défaut ou cloud en secours, sous-titres, musique, estimations de coût/temps — 0 € pour le TTS local) → scénario → storyboard → génération voix/images/bande son → rendu, avec confirmation obligatoire avant chaque génération lourde.
- **Moteur narratif** : bible projet (personnages, lieux, ton, époque, palette, style), découpage LLM en **plusieurs parties/épisodes** (règle : durée totale > 90 s ⇒ au moins 2 vidéos ; « Le Corbeau et le Renard » = 2 parties), scènes/lignes, édition manuelle, storyboard `ceil(durée / 3,6 s)` avec mapping scène → image → durée, prompts cohérents et regénération ciblée.
- **Production média** : voix off ligne par ligne avec cache/reprise/timings — **TTS local Kokoro hors ligne** (Kokoro-82M + voix `ff_siwis`, téléchargés à la demande dans `models/kokoro/`, vérifiés SHA-256, sans clé API) et fournisseurs cloud en secours —, **lexique de prononciation par projet** (réécritures orthographiques / IPA appliquées au moteur seul, aperçu par ligne, import/export JSON, regénération ciblée), génération d’images par lots de 3 avec cache et retries, bibliothèque locale (favoris, aperçu, remplacement, suppression sûre), bande son (nappe synthétique ou musique importée, ducking, loudnorm -16 LUFS), planches contact et revue visuelle.
- **Sous-titres ASS** : style par projet (police, taille, contour, couleurs, marges), safe zones par plateforme, découpage automatique, templates base / surlignage / kinétique, overlays titre/CTA.
- **Studio & rendu** (`/studio`, écran unique de production) : bible, médias, scénario, édition visuelle des plans avec vignettes, narration/sous-titres par plan, aperçu audio par ligne, aperçu vidéo ffmpeg, regénération/remplacement d’images, transitions/animations, bande son, file de jobs avec progression, logs, annulation effective (arrêt du process ffmpeg et suppression du fichier partiel) et reprise.
- **Exports plateformes** : TikTok, YouTube Shorts, Instagram Reels et Facebook Reels en 1080×1920, 30 fps, H.264/AAC 48 kHz, ~8 Mb/s, `faststart`, 30–90 s ; variantes multiples par épisode et par partie.
- **Métadonnées & publication** : titre, description/caption, tags/hashtags et mention IA proposés par épisode/plateforme, éditables et copiables pour publication manuelle (export JSON), et **publication automatique en un clic** via des APIs sociales configurables dans Réglages (treg MCP, Postiz ou APIs TikTok/YouTube/Instagram/Facebook directes ; URL, comptes et clés/OAuth modifiables, secrets dans le keyring).
- **QA automatique** : ffprobe (dimensions, fps, codecs, bitrate, faststart, durée), 3 frames clés, détection de plans noirs, images figées et silences, safe zones, durées de plans, marqueurs de revue ; erreurs bloquantes et avertissements dans l’UI.
- **Réglages complets** (`/settings`) : fournisseurs IA et clés masquées, styles, voix locale Kokoro (`ff_siwis`, téléchargement avec progression réelle en octets/annulation/statut) et profils cloud, plateformes/animations, langue et thème, diagnostics ffmpeg/ffprobe + espace disque/permissions, échantillons chat/image/TTS avec aperçu, notifications système (test), mises à jour manuelles, page À propos/Licences.
- **Multi-plateformes** : le même code UI Rust (`packages/ui`) et la même API de server functions (`packages/api`) alimentent le desktop (`packages/desktop`) et le web (`packages/web`, Axum côté serveur) ; `packages/mobile` est réservé pour plus tard.
- **Desktop** : instance unique, dialogues natifs (texte, média, musique, ZIP, binaires), notifications système, mises à jour signées **manuelles uniquement**, encodage H.264 matériel sondé avec repli logiciel.

## Architecture du workspace Dioxus

```
story-creator-dx/
├─ Cargo.toml                 # workspace Dioxus 0.7.10
├─ packages/
│  ├─ ui/                     # composants, routes et hooks partagés (client)
│  ├─ api/                    # server functions Dioxus + logique serveur (SQLite, jobs, ffmpeg, IA)
│  ├─ web/                    # point d'entrée web (wasm + serveur Axum)
│  ├─ desktop/                # point d'entrée desktop (WebView locale + serveur embarqué)
│  └─ mobile/                 # point d'entrée mobile (réserve, non prioritaire)
└─ docs/                      # documentation fonctionnelle et technique adaptée
```

- Les appels front → backend passent par des **server functions Dioxus** (`#[post("/api/...")]` / `#[get]`, `#[server]`), pas par des commandes Tauri ni `invoke`.
- Le backend (`packages/api`, feature `server`) tourne côté serveur web et est compilé dans le client desktop (`api/server`) pour s'exécuter en processus ; il accède à SQLite, aux fichiers, aux processus ffmpeg/ffprobe et au moteur Kokoro embarqué (ONNX Runtime).
- Le desktop embarque la même UI que le web ; le web permet un futur déploiement serveur (auto-hébergé) sans réécrire le métier.
- Les implémentations natives desktop (dialogues `rfd`, notifications, single-instance, mises à jour) vivent dans `packages/desktop` ; les server functions correspondantes (`packages/api/src/api/desktop.rs`) valident les entrées et délèguent au bridge `DesktopOps`, sans dépendance native dans `ui`.

## Prérequis

- Rust stable (édition 2024 recommandée, édition 2021 acceptée par le workspace).
- [Dioxus CLI `dx`](https://dioxuslabs.com/learn/0.7/) ≥ 0.7 (`cargo binstall dioxus-cli` ou `cargo install dioxus-cli`) — le projet cible `dioxus = "0.7.10"`.
- Cible wasm pour le web : `rustup target add wasm32-unknown-unknown`.
- Dépendances système pour le desktop Linux (WebKitGTK) :

  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev \
    libayatana-appindicator3-dev librsvg2-dev patchelf
  ```

- `ffmpeg`/`ffprobe` : sidecars attendus à côté de l'exécutable ou configurés dans Réglages → Diagnostic / `PATH` ; `node scripts/fetch-ffmpeg.mjs` les télécharge dans `packages/desktop/binaries/` (déclaré en `external_bin` dans `Dioxus.toml`). Kokoro n'a pas de binaire externe : le modèle et les voix sont téléchargés à la demande dans `models/kokoro/` avec progression réelle/annulation dans Réglages → Voix.

## Installation et lancement

```bash
# Desktop (WebView native + serveur local)
dx serve --desktop --package desktop

# Web (wasm + serveur Axum)
dx serve --web --package web

# Vérifications workspace
cargo check --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

Build de distribution (desktop) : `dx bundle --desktop --package desktop --package-types deb --package-types rpm` (desktop, web et mobile partagent les mêmes crates `ui`/`api`).

### Déploiement web (Docker / Dokploy)

Le build web (wasm + serveur Axum) est empaqueté dans un conteneur multi-stage :

```bash
docker compose up --build          # http://localhost:8080
# ou
docker build -t story-creator-web .
docker run -p 8080:8080 -v story-creator-data:/data story-creator-web
```

- Variables : `IP` (défaut `0.0.0.0` dans l'image), `PORT` (8080), `STORY_CREATOR_DATA_DIR` (`/data`), et les clés API en variables d'environnement quand aucun keyring n'est disponible dans le conteneur (`STORY_CREATOR_API_KEY_*`).
- Volume persistant `/data` : SQLite, projets, médias, modèles Kokoro et cache. Sauvegardez-le.
- `ffmpeg`/`ffprobe` sont installés dans l'image ; Kokoro est embarqué dans le binaire.
- Sécurité : CSP stricte, en-têtes `nosniff`/`DENY`/`Referrer-Policy`/HSTS/Permissions-Policy, rejet des POST d'origine croisée et plafond de corps de requête. L'authentification web et les sessions arrivent avec DX-11 : n'exposez pas l'instance publiquement sans protection supplémentaire (basic auth du reverse proxy, réseau privé).
- Dokploy : créer une application (Dockerfile à la racine, contexte `.`), un domaine HTTPS, monter un volume sur `/data`, puis déployer. Instance de référence : **https://story-creator.applix.fr** (application `story-creator-dx`, volume `story-creator-data`).
- ⚠️ L'authentification web n'est pas encore en place (DX-11) : ne pas exposer publiquement sans protection au niveau du reverse proxy.

### Release desktop

Incrémenter la version dans `packages/desktop/Cargo.toml` (lue par l'updater), puis pousser un tag `vX.Y.Z` :

- `.github/workflows/release-desktop.yml` construit `deb` + `rpm` avec les sidecars ffmpeg/ffprobe, signe le binaire de mise à jour et génère `latest.json` (si le secret `MINISIGN_SECRET_KEY` est configuré, avec `MINISIGN_PUBLIC_KEY` optionnelle pour la vérification), puis publie la release GitHub.
- La clé de signature se génère hors dépôt : `minisign -G -W -p minisign.pub -s minisign.key` (clé sans mot de passe pour la CI, à stocker uniquement dans les secrets GitHub). La clé privée ne doit **jamais** être commitée ; l'application embarquée reçoit la clé publique via `STORY_CREATOR_UPDATE_PUBLIC_KEY`.
- L'auto-mise à jour s'applique aux installations portables/AppImage (`$APPIMAGE`) ; pour `.deb`/`.rpm`, préférer la mise à jour par le gestionnaire de paquets.

## Découpage en parties multiples

Un récit ne doit jamais être tronqué dans une seule vidéo quand il dépasse la durée d’un épisode. Le moteur de découpage estime la durée totale (~100 mots/min) et découpe en **plusieurs parties/épisodes** de 55–90 s : par exemple « Le Corbeau et le Renard » doit produire **2 parties (2 vidéos)**, chacune avec son storyboard, ses images, sa voix et son rendu. L’assistant permet aussi de fixer manuellement le nombre de parties ; le nombre d’épisodes générés et la couverture complète du texte source sont vérifiés par validation/tests.

Base de données retenue : **SQLite** (`rusqlite`) pour le local-first desktop + web mono-utilisateur (pas de Postgres/pgrust nécessaire).

## Publication sur les réseaux sociaux

- **Manuelle** : chaque épisode/plateforme génère un titre, une description/caption, des tags/hashtags et une mention « contenu généré par IA », éditables dans Studio et copiables en un clic (ou export JSON `metadata.json`).
- **Automatique (un clic)** : depuis Studio, publier un épisode rendu sur TikTok, YouTube Shorts, Instagram Reels et/ou Facebook Reels via un connecteur configuré dans **Réglages → Publication**. Options :
  - **treg MCP** (catalogue d’APIs) : `tiktok.tiktok.video.publish.init`, `youtube.youtube.video.upload`, `instagram.instagram.media.container.create` + `instagram.instagram.post.publish`, `facebook.facebook.page.video.create`, ou passerelle multi-réseaux `postiz.postiz.media.upload` + `postiz.postiz.post.create` (`now`/`schedule`/`draft`) ;
  - **Postiz** ou **APIs officielles directes** (TikTok Content Posting, YouTube Data API, Meta Graph/Instagram) avec URL/endpoints, IDs de comptes/pages et clés/OAuth **configurables dans Réglages** (issues du keyring, jamais dans les projets/exports/logs).
  - La publication passe par la file de jobs (progression, statut, retry, journal) ; les métadonnées et résultats (URL de publication) sont conservés avec l’épisode.

## Connexion par défaut (desktop et web)

L’application est protégée par un **login et un mot de passe par défaut** (seedés au premier lancement) :

- **Identifiant** : `admin`
- **Mot de passe** : `story-creator`

Ces identifiants sont requis pour accéder à l’interface desktop et à la version web. Ils sont stockés **hachés** (Argon2id) et peuvent être modifiés à tout moment dans **Réglages → Compte** (identifiant + mot de passe ; saisie du mot de passe actuel requise). Les valeurs par défaut ne sont pas figées dans le code : elles sont seedées en base et remplaçables par configuration/réglages. En production web, changer immédiatement le mot de passe par défaut.

## Fournisseurs IA

> **Aucune URL d’API ni aucun modèle n’est figé dans le code.** Les profils FreeLLMAPI/OpenRouter ci-dessous sont seulement des **valeurs par défaut initiales (seed)** : dans **Réglages → Fournisseurs IA**, tous les champs sont éditables — nom, URL de base, modèles texte/image/TTS, priorité, activation, clé API — avec possibilité de réinitialiser aux valeurs par défaut. On peut aussi ajouter n’importe quel endpoint compatible OpenAI et le choisir par projet.

Le projet utilise une API **compatible OpenAI** avec deux profils seedés, dans cet ordre :

### 1. Priorité — passerelle FreeLLMAPI (compatible OpenAI)

- **Base URL par défaut** : `https://ia-freellmapi.applix.fr/v1` (modifiable dans Réglages, ex. `http://localhost:3001/v1` ou toute autre passerelle compatible OpenAI).
- **Clé** : clé `freellmapi-…` saisie dans **Réglages → Fournisseurs IA** (champ masqué), stockée dans le **keyring OS** ; jamais dans les projets, exports, SQLite, logs ou DebugPanel.
- **Modèle par défaut** : `auto` (modifiable dans Réglages ; exemples : `auto:smart`, `auto:fast`, `auto:cheap`, `auto:reliable`, `auto:balanced`, `auto:<profil>`).
- **Endpoints** :
  - `POST /v1/chat/completions` — texte, JSON structuré (`genai` + `ServiceTargetResolver`), tool calling.
  - `GET /v1/models` — test de connexion et validation des modèles.
  - `POST /v1/images/generations` — images (champ `image` pour les références personnages).
  - `POST /v1/audio/speech` — synthèse vocale avec cache par hash et durée exacte ffprobe.
  - `GET /v1/docs` et `GET /v1/openapi.json` — documentation OpenAPI.

### 2. Secours — OpenRouter

- **Base URL par défaut** : `https://openrouter.ai/api/v1` (modifiable dans Réglages).
- **Chat** : `POST /chat/completions` avec `openrouter/auto` par défaut (modèle éditable ; JSON structuré supporté).
- **Images** : `POST /images` avec `google/gemini-2.5-flash-image` par défaut (modèle éditable ; `aspect_ratio`, `resolution`, `response_format`, `input_references`).
- **TTS** : `POST /audio/speech` avec `fish-audio/s3-pro:free` par défaut (modèle éditable ; mp3/pcm) ; les voix OpenAI génériques (`nova`, `alloy`, `shimmer`, etc.) sont ignorées pour OpenRouter afin de laisser le modèle utiliser sa voix par défaut ou une voix spécifique.
- **Catalogues** : `GET /models` est complété par `GET /images/models` et `GET /audio/speech/models` pour valider les modèles dédiés.
- Utilisé automatiquement si FreeLLMAPI est indisponible ou en erreur, ou choisi explicitement comme provider du projet.

### Clés API et secrets

- Stockage principal : keyring OS (`keyring` : Secret Service Linux, Keychain macOS, Credential Manager Windows), service `story-creator`, entrée par identifiant de provider.
- Fallback développement : `STORY_CREATOR_API_KEY_<ID_PROVIDER>` (caractères non alphanumériques remplacés par `_`), par exemple `STORY_CREATOR_API_KEY_FREELLMAPI` ou `STORY_CREATOR_API_KEY_OPENROUTER`.
- Aucune clé n’est stockée dans SQLite, les manifests, les exports ZIP, les logs ou les événements du DebugPanel.
- Supprimer une clé du keyring l’efface immédiatement ; une variable d’environnement définie reste prioritaire en développement.

### Styles, cohérence des prompts et voix

- Presets de styles intégrés (peinture africaine cinématographique, photoréaliste, estampe, aquarelle, animation 2D) avec phrase de style + suffixe anti-anachronisme/filigrane, éditables dans **Réglages → Styles**.
- Constructeur de prompt (`prompt_build_image`) injectant automatiquement les descriptions stables des personnages et des lieux à chaque scène.
- Profils de voix françaises seedés (`nova`/`alloy`/`shimmer`, `model: "auto"`) + catalogue de voix ; synthèse via `/audio/speech` avec cache disque et durée exacte ffprobe.
- Images retournées en JPEG/PNG converties en PNG canonique côté pipeline ; reprises et cache par hash.

## Prototype de référence

Le dossier [`prototype/`](prototype/) contient le prototype React/Vite fourni comme guide visuel et fonctionnel (sans `node_modules` ni lockfiles) : parcours, états, composants, mocks et contrat de design (`DESIGN-HANDOFF.md`, `DESIGN-MANIFEST.json`). Il ne fait pas partie du workspace Cargo.

## Documentation

- [docs/USER_GUIDE.md](docs/USER_GUIDE.md) — guide utilisateur, dépannage, presets plateformes, modèle de données.
- [docs/guide/README.md](docs/guide/README.md) — guide illustré (captures + exemple Le Corbeau et le Renard).
- [docs/PRODUCT_SPEC.md](docs/PRODUCT_SPEC.md) — cahier des charges fonctionnel et parcours UX.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — architecture Dioxus, modèle de données, stockage, jobs, rendu, sécurité.
- [docs/API.md](docs/API.md) — contrat des server functions Dioxus (erreurs, endpoints, types).
- [docs/ROADMAP.md](docs/ROADMAP.md) — phases du portage et tâches détaillées.
- [docs/LICENSES.md](docs/LICENSES.md) — licence MIT, Kokoro-82M/voix SIWIS CC-BY 4.0, sidecars ffmpeg et dépendances.
- [docs/TTS_OFFLINE.md](docs/TTS_OFFLINE.md) — choix du TTS local Kokoro-82M, licences et prononciation.
- [docs/LOGO.md](docs/LOGO.md) — pipeline du logo et des icônes.
- [docs/SECURITY_AUDIT.md](docs/SECURITY_AUDIT.md) — audit sécurité et risques résiduels (cible Dioxus).
- [docs/E2E_DESKTOP.md](docs/E2E_DESKTOP.md) — validation E2E desktop avec vraies clés.

## Architecture en bref

```
packages/ui/                  UI Dioxus partagée (rsx!, signals, router)
├── pages/                    /, /wizard, /studio, /settings
├── components/               dashboard projets, assistant, studio, réglages, job queue, aperçus
├── hooks/                    état et actions (projets, scénario, storyboard, jobs, rendu, voix…)
└── api_client/               appels typés aux server functions (jamais d'appel brut)
packages/api/                 backend Rust exécuté côté serveur/desktop
├── migrations/              0001_init … 0007_phase7 (SQLite versionné)
├── src/
│   ├── lib.rs                agrégation des server functions + état applicatif
│   ├── state.rs              AppState (SQLite, stockage, JobManager, client HTTP)
│   ├── db.rs / seed.rs       SQLite, migrations versionnées, seed providers/styles/plateformes/voix
│   ├── storage.rs            Projets, manifeste JSON, export/import ZIP, archivage, nettoyage
│   ├── security.rs           Validation IDs/chemins/SSRF/settings/archive/confidentialité
│   ├── jobs.rs               File de jobs persistante (progression, logs, annulation, retry, reprise)
│   ├── binaries.rs           Diagnostic ffmpeg/ffprobe + encodeurs H.264
│   ├── secrets.rs            Clés API via keyring OS + fallback variables d'environnement
│   ├── providers.rs          Profils OpenAI-like, catalogues, test, texte via genai, fallback
│   ├── presets.rs / prompts.rs / bible.rs / script.rs / storyboard.rs
│   ├── images.rs / tts.rs / voice.rs / local_tts.rs / pronunciation.rs
│   ├── soundtrack.rs / subtitles.rs / platform.rs / render.rs / qa.rs / review.rs
│   ├── models.rs / error.rs  Types serde + erreur API sérialisée
│   └── api/                  server functions par domaine (projects, jobs, settings, providers,
│                             media, storyboard, render, notifications, updater, etc.)
packages/desktop/             entrée desktop : fenêtre Dioxus, dialogues rfd, notifications, single-instance,
                              mise à jour manuelle, ffmpeg sidecars, Kokoro TTS intégré
packages/web/                 entrée web : wasm + serveur Axum exposant packages/api
packages/mobile/              entrée mobile (réserve)
docs/                         documentation adaptée au portage
```

- Données cible : `story-creator.db` + `projects/<id>/` (`manifest.json`, `media/img`, `media/audio`, `out`, `cache`) dans le dossier de données applicatif (desktop : `~/.local/share/story-creator/` Linux, chemins équivalents macOS/Windows ; surcharge possible par `STORY_CREATOR_DATA_DIR` ; web : dossier configurable côté serveur).
- Écrans :
  - `/` : dashboard projets.
  - `/wizard` : assistant de création.
  - `/studio` : atelier unique de production (bible, médias, scénario, voix + lexique, storyboard, animations, sous-titres, bande son, rendu/file de jobs).
  - `/settings` : fournisseurs, styles, voix, préférences, diagnostics, échantillons, notifications, mises à jour.
- Instance unique : une seconde ouverture réactive la fenêtre existante (côté desktop).
- Thème : sombre, clair ou système, **système par défaut**, appliqué avant le CSS et suivi en direct quand l'OS change ; préférence persistée dans SQLite (`ui_theme`).
- Mises à jour signées : vérification **manuelle uniquement** dans **Réglages → Mises à jour** (endpoint GitHub Releases ; signature vérifiée avant installation).
- DebugPanel (dev uniquement) : appels server functions et événements runtime, avec redaction des secrets ; absent du bundle de production.

## Tests et vérifications

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p desktop --features desktop
# builds web / desktop
dx build --web --package web
dx build --desktop --package desktop
```

État vérifié le 2026-12-22 : `cargo test --workspace` = 98 tests verts + 10 smoke tests ignorés (documentés), 2 tests desktop natifs, clippy `-D warnings` et fmt OK, builds web et desktop OK, bundle Linux `deb` + `rpm`.

- Suite Rust cible : tests par module (migrations, stockage/export/import, jobs/annulation effective, binaires, providers/fallback/genai, presets/prompts, TTS cloud et Kokoro local, lexique de prononciation, téléchargement/reprise/hash des voix, images, bible, scénario, storyboard, voix off cache/reprise, bibliothèque, lots d’images, mixage audio, revue, plateformes/animations, ASS/safe zones, golden render + 4 plateformes 1080×1920 + QA étendue + aperçu, sécurité, archivage/overview).
- Smoke tests réels optionnels (ignorés par défaut) :

  ```bash
  STORY_CREATOR_API_KEY_FREELLMAPI=... cargo test --package api real_freellmapi -- --ignored
  STORY_CREATOR_API_KEY_OPENROUTER=... cargo test --package api real_openrouter -- --ignored
  ```

- Checklist manuelle restante et validation E2E : [docs/E2E_DESKTOP.md](docs/E2E_DESKTOP.md).

## Sécurité et limites connues

- Validation centralisée des chemins/URLs/archives et protection SSRF/DNS côté serveur ; les server functions sont le seul point d'entrée public et valident toutes leurs entrées.
- Desktop : WebView locale et serveur local non exposé sur le réseau ; le login/mot de passe par défaut protège l’accès et est modifiable dans Réglages → Compte. Côté web (hébergé sur Dokploy), l’exposition réseau s’appuie sur cette authentification et doit ajouter limitation de débit et HTTPS (voir [docs/SECURITY_AUDIT.md](docs/SECURITY_AUDIT.md)).
- Pas de STT/Whisper embarqué : les timings de sous-titres viennent des lignes TTS.
- TTS hors ligne : Kokoro-82M (`kokoro-micro` + ONNX Runtime) et voix `ff_siwis` (CC-BY 4.0 SIWIS) téléchargés à la demande dans `models/kokoro/` (SHA-256 vérifié) ; aucun binaire TTS externe ni clé API. Le premier appel télécharge ~354 Mo de modèle/voix.
- L’annulation d’un job de rendu arrête le processus ffmpeg (SIGTERM puis SIGKILL) et supprime le MP4 partiel ; les autres jobs restent coopératifs.
- La détection de filigrane QA s’appuie sur les marqueurs de revue visuelle, pas sur de la vision par ordinateur.
- La résolution DNS est contrôlée avant requête mais `reqwest` résout à nouveau (risque résiduel de rebinding DNS).
