# Architecture — Story Creator DX

Portage Dioxus 0.7.10 du projet Tauri `story-creator` : application **local-first** multi-plateformes (desktop + web, mobile en réserve), UI et backend en Rust. Base SQLite locale, médias en fichiers, aucune dépendance cloud pour fonctionner (hors appels explicites aux fournisseurs IA configurés par l'utilisateur).

> **État du portage** : le scaffold Dioxus 0.7.10 est en place (`packages/ui`, `web`, `desktop`, `mobile`, `api`). Le backend (`packages/api`, DX-1→DX-5), l'UI Dioxus (`packages/ui`, DX-6 : routes, composants, `api_client`, DebugPanel), le desktop natif (`packages/desktop`, DX-7 : backend embarqué, dialogues, notifications, instance unique, mises à jour signées, sidecars) et la cible web (`packages/web`, DX-8 : Axum durci, transferts navigateur, conteneur, déploiement Dokploy) sont portés ; voir [ROADMAP.md](ROADMAP.md).

## 1. Découpage en crates

### Workspace (`Cargo.toml`)

```toml
[workspace]
resolver = "2"
members = ["packages/ui", "packages/web", "packages/desktop", "packages/mobile", "packages/api"]

[workspace.dependencies]
dioxus = { version = "0.7.10" }
ui = { path = "packages/ui" }
api = { path = "packages/api" }
```

Chaque crate plateforme active les features Dioxus attendues par `dx` : `web = ["dioxus/web"]`, `desktop = ["dioxus/desktop"]`, `mobile = ["dioxus/mobile"]`, côté serveur `server = ["dioxus/server", "ui/server"]`. Dioxus 0.7 reconnaît le build fullstack quand la dépendance `dioxus` active `fullstack` et que la feature `server` existe.

### `packages/ui/` — UI et logique client partagées

| Chemin | Rôle |
| --- | --- |
| `src/lib.rs` | Exports des composants, pages et hooks partagés. |
| `src/pages/` | Routes Dioxus (`/`, `/wizard`, `/studio`, `/settings`) rendues via `Router`. |
| `src/components/` | Composants `rsx!`: dashboard projets, assistant, studio, réglages, file de jobs, aperçus. |
| `src/hooks/` | État réactif (`use_signal`, `use_resource`, `use_memo`, contexte) : projets, scénario, storyboard, jobs, rendu, voix, réglages. |
| `src/api_client/` | Fonctions typées par domaine qui appellent les server functions de `api`. |

Règle : aucun composant n'appelle une server function directement ; il passe par un service de `src/api_client/`. Les composants ne dépendent jamais d'APIs natives desktop/web (pas de `rfd`, `notify`, `web_sys` dans `ui`).

### `packages/api/` — backend Rust et server functions

| Module | Rôle |
| --- | --- |
| `lib.rs` | Point d'entrée du crate, réexport des server functions, montage de l'état serveur. |
| `state.rs` | `AppState` partagé : SQLite (`Arc<Mutex<Connection>>`), chemins de stockage, `JobManager`, client HTTP `reqwest`. |
| `db.rs` | Ouverture SQLite, `PRAGMA foreign_keys`, migrations versionnées (`user_version`), seed initial. |
| `seed.rs` | Seed idempotent des **valeurs par défaut** (providers FreeLLMAPI priorité 10, OpenRouter priorité 20, styles, plateformes, voix françaises) et du compte par défaut (`admin` / `story-creator`, mot de passe haché). Ces valeurs sont éditables/réinitialisables, jamais figées dans la logique. |
| `auth.rs` | Authentification desktop + web : vérification du login/mot de passe (hash Argon2id), session (cookie/token web, session locale desktop), changement d’identifiants dans Réglages → Compte. |
| `storage.rs` | Projets, arborescence projet, manifeste JSON, export/import zip, nettoyage des orphelins, settings clé/valeur, chemins de cache. |
| `jobs.rs` | File de jobs persistante, pool de workers, progression, logs, annulation, retry, reprise au démarrage. |
| `binaries.rs` | Résolution et diagnostic ffmpeg/ffprobe (versions, encodeurs H.264) et mesure de durée audio ffprobe. |
| `secrets.rs` | Clés API dans le keyring OS + fallback `STORY_CREATOR_API_KEY_<ID>` en développement, sans cache. |
| `providers.rs` | Profils OpenAI-like entièrement éditables (`base_url`, modèles texte/image/TTS, priorité, activation), test de connexion/validation des modèles, texte via `genai` + `ServiceTargetResolver`, fallback par priorité. Aucune URL/modèle en dur. |
| `presets.rs` | CRUD styles, lieux, profils de voix ; catalogue de voix TTS françaises. |
| `prompts.rs` | Constructeur de prompt d'image cohérent (style + ton/époque/palette + personnages + lieux + contraintes), hash de prompt et rafraîchissement des prompts du storyboard. |
| `bible.rs` | Bible de projet (ton, époque, palette, style), CRUD personnages ; mutations => prompts rafraîchis + manifeste synchronisé. |
| `script.rs` | Découpage LLM via `genai` (JSON schema épisodes/scènes/lignes) en **plusieurs parties** (validation durée/couverture : ex. Corbeau = 2 épisodes), et édition manuelle (CRUD, réordonnancement, regénération de ligne). |
| `storyboard.rs` | Calcul `N = ceil(durée/3,6 s)`, répartition par scène, prompts par image, édition/regénération prompt & image, focus 9:16, détection des images obsolètes. |
| `images.rs` | Génération d'images `/images` (OpenRouter) et `/images/generations` (OpenAI-compatible), cache, retries/backoff, concurrence 3. |
| `tts.rs` | Synthèse `/audio/speech`, cache `cache/tts` par hash, durée exacte ffprobe, fallback providers. |
| `voice.rs` | Orchestration voix off ligne par ligne (`<ep>-<NN>.wav`), cache/reprise par signature, timings sous-titres. |
| `library.rs` | Bibliothèque médias locale : import, favoris, aperçu, suppression sûre, remplacement d'image de plan/scène. |
| `production.rs` | Génération d'images du storyboard par lots de 3, noms canoniques `<ep>-<NN>.png`, reprise des manquantes, timeout/retries. |
| `kokoro.rs` | TTS local Kokoro-82M (`kokoro-micro` + ONNX Runtime) : modèle/voix téléchargés et vérifiés SHA-256 dans `models/kokoro/`, cache moteur, synthèse WAV 24 kHz sans clé API. |
| `pronunciation.rs` | Lexique de prononciation par projet (réécritures orthographiques ; IPA non supporté par Kokoro), détection de candidats, import/export JSON, application à la synthèse seule. La réécriture française par LLM (nombres, sigles, homographes) suivra le contrat et les garde-fous de `docs/TTS_FR_PRONUNCIATION_AGENT.md` (DX-4). |
| `soundtrack.rs` | Nappe synthétique ffmpeg (drone + bruit rose filtré), musique importée boucle/coupure, ducking, loudnorm deux passes -16 LUFS, aperçu/mix. |
| `review.rs` | Planche contact ffmpeg par épisode (grille + mapping cellules) et statuts/marqueurs de revue visuelle. |
| `platform.rs` | Presets plateformes (encodage, safe zones, métadonnées) et presets d'animation/project animation + overrides scène. |
| `publication.rs` | Génération/édition des métadonnées de publication par épisode et plateforme : titre, description/caption, tags/hashtags, mention IA, export JSON, copie manuelle. |
| `social.rs` | Publication automatique un clic : connecteurs configurables (treg/Postiz/APIs directes TikTok, YouTube, Instagram, Facebook), OAuth/keys via keyring, jobs de publication, statut/retry, stockage des références publiées. |
| `subtitles.rs` | Styles ASS projet, détection polices, découpage safe zones et génération `.ass` (overlays titre/CTA). |
| `render.rs` | Moteur ffmpeg : recadrage/focus 9:16, Ken Burns, xfade, normalisation fps/setsar, mix audio, H.264/AAC faststart, exports multi-plateformes. |
| `qa.rs` | Validation rendu : ffprobe dimensions/fps/codecs/bitrate/faststart, frames clés, checks safe zones/shot durations/revue et erreurs/avertissements. |
| `ai_http.rs` | Client HTTP partagé (timeout 180 s, retries/backoff, mapping d'erreurs 401/402/429/5xx). |
| `models.rs` | Types serde partagés (`Project`, `Job`, `ProviderConfig`, `StylePreset`, `TtsSynthesizeResult`, `PublicationMetadata`, `SocialAccount`, `PublicationJob`, etc.). |
| `error.rs` | `ApiError { code, message }` sérialisable et convertible en statut HTTP pour les server functions. |
| `api/` | Server functions Dioxus par domaine (`auth`, `projects`, `jobs`, `settings`, `providers`, `styles`, `media`, `bible`, `script`, `storyboard`, `voice`, `local_tts`, `pronunciation`, `library`, `production`, `review`, `soundtrack`, `platform`, `subtitles`, `render`, `publication`, `social`). |

Les server functions sont le seul point d'entrée du backend : elles valident les entrées à la frontière (voir `security.rs`) et délèguent aux modules métier. Côté client, elles sont appelées comme des fonctions `async` Rust ; côté serveur, Dioxus expose les endpoints HTTP correspondants (`/api/...`) sur l'application Axum.

### `packages/desktop/`, `packages/web/`, `packages/mobile/`

| Crate | Rôle |
| --- | --- |
| `desktop` | Entrée desktop : le client compile `api/server` et exécute le backend en processus (pas de serveur HTTP requis), configuration de fenêtre/icône (`Dioxus.toml`), dialogues natifs (`rfd`), notifications système (`notify-rust`), instance unique + focus, liens externes (`open`), mises à jour manuelles signées (`minisign-verify`), sidecars ffmpeg/ffprobe. |
| `web` | Entrée wasm `dioxus::launch` ; le serveur Axum (feature `server`) héberge `packages/api` et sert le front hydraté. |
| `mobile` | Entrée mobile réservée ; réutilisera `ui` + `api` sans dépendance desktop. |

Les routes (`Route` enum `Routable`) sont définies dans chaque point d'entrée plateforme et réutilisent les mêmes pages de `ui`. La logique métier ne connaît ni la plateforme ni le moyen de transport.

### Dépendances Rust principales

`dioxus` 0.7.10 (`fullstack`, `router` ; features `web`/`desktop`/`mobile` par crate), `axum` (serveur fullstack), `rusqlite` (SQLite bundlé), `serde`/`serde_json`, `zip`, `uuid`, `chrono`, `genai` (texte/JSON structuré), `keyring` (clés OS), `reqwest` (images/TTS), `sha2`/`base64`, `tokio`/`futures`, `tracing`/`log`, `directories` (dossier de données), `rfd` et `notify-rust` (desktop uniquement).

## 1 bis. Correspondance Tauri → Dioxus

| Tauri (`story-creator`) | Dioxus (`story-creator-dx`) |
| --- | --- |
| Front Astro/React/TypeScript (`src/`) | Composants Rust `rsx!` dans `packages/ui` |
| Commandes `#[tauri::command]` + `invoke` | Server functions `#[post("/api/...")]` / `#[get]` dans `packages/api` |
| Événements `job://updated`, `job://log`, `local-tts://download` | État réactif Dioxus rafraîchi par polling `use_resource` (ou endpoint SSE Axum pour les flux longs) |
| `tauri-plugin-dialog` | `rfd` dans `packages/desktop` |
| `tauri-plugin-single-instance` | Crate `single-instance` (ou fenêtre existante focalisée) dans `packages/desktop` |
| `tauri-plugin-notification` | `notify-rust` / API notifications desktop dans `packages/desktop` |
| `tauri-plugin-updater` | Vérification manuelle GitHub Releases + vérification de signature dans `packages/desktop` |
| `tauri.conf.json` (CSP, capabilities, sidecars) | Configuration Dioxus desktop + couche Axum/CORS/CSP côté serveur web |
| `app.path().app_data_dir()` | Dossier `directories` (`story-creator`) + surcharge `STORY_CREATOR_DATA_DIR` |
| `trackedInvoke` + DebugPanel TS | Wrapper Rust `api_client` + DebugPanel Dioxus (dev uniquement) |

## 2. Stockage local-first

### Emplacements

Côté desktop, tout est sous le dossier app data de l'utilisateur (crate `directories`, identifiant `story-creator` ; surcharge par `STORY_CREATOR_DATA_DIR`) :

```
/app_data_dir/
├── story-creator.db            # catalogue SQLite (métadonnées, jobs, settings)
├── projects/
│   └── <project-id>/
│       ├── manifest.json       # manifeste versionné du projet
│       ├── media/
│       │   ├── img/            # images générées/importées (PNG, JPG…)
│       │   └── audio/          # voix off, musique (WAV, MP3…)
│       ├── out/                # vidéos rendues et sous-titres
│       └── cache/              # fichiers temporaires régénérables
└── models/kokoro/             # modèle Kokoro-82M et voix ff_siwis téléchargés
```

Exemples : Linux `~/.local/share/story-creator/`, macOS `~/Library/Application Support/story-creator/`, Windows `%APPDATA%\story-creator\`. En version web, le dossier de données est configuré côté serveur (même schéma).

### Séparation métadonnées / médias

- **SQLite** : toutes les métadonnées relationnelles et l'état applicatif (projets, épisodes, scènes, lignes, personnages, presets, assets, profils de voix, profils fournisseurs, jobs, logs, settings). Aucun blob binaire dans la base.
- **Fichiers** : les médias sont référencés dans `assets.relative_path` par un chemin **relatif au dossier projet** (séparateur `/`), jamais par un chemin absolu.
- Les assets peuvent être supprimés/recréés sans casser la base ; le nettoyage des orphelins supprime les dossiers projet inconnus et les fichiers de `media/` non référencés dans `assets`.

### Migrations

- Migrations SQL embarquées dans `packages/api/migrations/` (`0001_init.sql` Phase 0/1 (dont table `accounts` pour le compte par défaut), `0002_phase2.sql` : `projects.provider_id`, priorité/activation des providers, table `locations` ; `0003_phase3.sql` : `projects.tone/era/palette`, table `storyboard_shots` ; `0004_phase4.sql` : `assets.is_favorite`, `storyboard_shots.review_status/review_flags_json`, table `soundtracks` ; `0005_phase5.sql` : colonnes d'encodage des presets plateformes, `subtitle_styles`, `animation_presets`, `projects.animation_preset_id`, overrides `scenes.motion_style/transition_style` ; `0006_phase6.sql` : `projects.is_archived` ; `0007_phase7.sql` : table `pronunciation_rules` + catalogue TTS local seedé).
- Tableau `MIGRATIONS` dans `db.rs` ; application dans une transaction par version et `PRAGMA user_version`.
- Une base plus récente que l'application est refusée avec une erreur explicite.
- Migrations idempotentes (relancer ne réapplique pas une version déjà appliquée).

### Manifeste JSON versionné

`projects/<id>/manifest.json` est écrit de façon atomique (fichier temporaire + renommage) à chaque création/mise à jour/duplication/import :

```json
{
  "format": "story-creator-project",
  "formatVersion": 1,
  "project": {
    "id": "uuid",
    "name": "Nom du projet",
    "description": null,
    "language": "fr",
    "sourceText": null,
    "stylePresetId": null,
    "platformPresetId": null,
    "voiceProfileId": null,
    "createdAt": "…",
    "updatedAt": "…"
  },
  "data": {
    "voiceProfiles": [],
    "episodes": [],
    "locations": [],
    "characters": [],
    "assets": [],
    "scenes": [],
    "lines": [],
    "shots": [],
    "soundtracks": []
  }
}
```

`data` embarque les lignes projet-scoped (voix, épisodes, personnages, assets, scènes, lignes) avec leurs identifiants ; à l'import et à la duplication, tous les identifiants sont régénérés et les références croisées (épisode, scène, personnage, asset, profil de voix) sont remappées.

### Export / import zip

- **Export** (`project_export_zip`) : archive contenant `manifest.json` et le dossier `media/` (les dossiers `cache/` et `out/` sont exclus car régénérables/volumineux). Les chemins restent relatifs.
- **Import** (`project_import_zip`) : validation du format et de la version du manifeste, rejet des chemins dangereux (`..`, absolus), extraction dans un nouveau dossier avec un nouvel identifiant de projet, insertion en base, nettoyage du dossier en cas d'échec.
- Aucune clé API n'est stockée dans les projets, le manifeste ou les archives.

## 3. Modèle de données

Schéma SQL de référence : `packages/api/migrations/0001_init.sql`. Toutes les dates sont des chaînes ISO-8601 UTC.

```
projects 1──N episodes 1──N scenes 1──N lines
   │              └──N lines          │
   │                                   └── speaker_character_id → characters
   ├──N characters ── voice_profile_id → voice_profiles
   ├──N assets
   ├──N voice_profiles ── provider_id → provider_configs
   ├── style_preset_id → style_presets
   ├── platform_preset_id → platform_presets
   └──N jobs 1──N job_logs

settings (clé/valeur globale)
```

| Entité | Rôle | Points clés |
| --- | --- | --- |
| `projects` | Projet narratif | `language` (défaut `fr`), `source_text`, références style/plateforme/voix. |
| `episodes` | Épisodes d'un projet | numéro unique par projet, titre, résumé, durée estimée. |
| `scenes` | Scènes d'un épisode | position, description, `image_prompt`. |
| `lines` | Lignes de narration | texte, position, scène, personnage, asset audio, durée exacte. |
| `characters` | Personnages / bible projet | description et marqueurs visuels réutilisés dans les prompts. |
| `style_presets` | Presets narratifs/visuels | `prompt_prefix`, `prompt_suffix`, builtin. |
| `platform_presets` | Presets plateformes | format, fps, durées min/max, safe zones et métadonnées JSON. |
| `publication_metadata` | Métadonnées de publication | par épisode/plateforme : titre, description/caption, tags/hashtags, mention IA, éditables. |
| `social_accounts` / `publications` | Comptes et historique de publication | provider (treg/Postiz/API directe), URLs/IDs configurables, référence de clé keyring, job lié, statut, URL publiée, erreur. **Aucun secret en base.** |
| `assets` | Médias du projet | type, chemin relatif, mime, taille, durée, dimensions, hash, métadonnées. |
| `voice_profiles` | Profils de voix off | fournisseur, modèle, voix, langue, instructions, paramètres JSON. |
| `provider_configs` | Fournisseurs OpenAI-like | nom, `base_url`, modèles/capacités JSON, défaut. **Jamais de clé API.** |
| `jobs` / `job_logs` | File de tâches longues | type, état, progression, payload/résultat JSON, erreur, logs horodatés. |
| `settings` | Réglages globaux clé/valeur | ex. `ffmpeg_path`, `ffprobe_path`. |

## 4. Flux applicatif : projet → scénario → voix/images → montage → rendu

1. **Projet** : l'utilisateur crée un projet (ou importe une archive). SQLite stocke les métadonnées, le dossier projet et `manifest.json` sont créés.
2. **Scénario** : via `genai`, le texte source est découpé en épisodes, scènes et lignes ; les lignes et prompts sont persistés dans SQLite. La bible projet (personnages, lieux, style) enrichit les prompts.
3. **Voix off** : pour chaque ligne, appel TTS (Kokoro local ou cloud compatible OpenAI), fichier audio écrit dans `media/audio/`, asset créé, durée exacte mesurée par ffprobe, cache par hash pour ne regénérer que le modifié.
4. **Images** : le storyboard calcule les images par durée audio, génère les prompts (style + description + contraintes) et appelle l'API d'images ; fichiers dans `media/img/`, assets créés.
5. **Montage** : génération des sous-titres ASS, concaténation/animations ffmpeg avec la voix et la musique, sortie dans `out/` (1080×1920, H.264 + AAC, faststart).
6. **Rendu & export** : chaque rendu est un job persistant (`queued` → `running` → `done`/`error`/`cancelled`) avec progression/logs exposés à l'UI ; le résultat pointe vers le fichier de sortie. Export zip du projet disponible pour sauvegarde/portabilité.

Tous les travaux longs passent par `JobManager` : l'UI n'attend jamais un traitement lourd sur le thread principal et peut annuler/réessayer.

## 5. Jobs longs et réactivité UI

- `JobStatus` : `queued`, `running`, `done`, `error`, `cancelled`.
- `JobManager` : registre de handlers par type de job (`register_handler`), sémaphore de concurrence (4 par défaut), threads OS dédiés, `JobContext` fournissant `progress()`, `log()`, `cancelled()` / `check_cancelled()`.
- Persistance dans `jobs` / `job_logs`.
- **Notification UI (Dioxus)** : les jobs sont des ressources serveur ; l'UI lit l'état via `jobs_list` / `job_get` / `job_logs` dans un `use_resource` rafraîchi par intervalle (1 s pendant qu'un job actif existe) ou par un endpoint SSE Axum (`/api/jobs/events`) qui pousse `job://updated` et `job://log` équivalents. Aucun événement natif Tauri n'est utilisé. Les jobs couvrent aussi la publication sociale (`publish`).
- `cancel` est coopératif : le handler vérifie `check_cancelled()` ; un job encore en attente passe immédiatement à `cancelled`. Pour le rendu, le process ffmpeg est arrêté (SIGTERM/SIGKILL) et le fichier partiel supprimé.
- `retry` remet en file un job `error` ou `cancelled` en conservant type et payload.
- Au démarrage, `JobManager::recover()` remet les jobs `running` en `queued` et relance tous les jobs en attente.

## 6. Binaires ffmpeg / ffprobe

Les binaires sont téléchargés pour le triple courant par `node scripts/fetch-ffmpeg.mjs [--force] [--target=<triple>]` dans `packages/desktop/binaries/<outil>-<target>` (gitignoré) : builds GPL FFmpeg-Builds (ex-BtbN) 9.1 pour Linux/Windows et builds statiques GPL `eugeneware/ffmpeg-static` b6.1.1 pour macOS arm64/x64 (voir [LICENSES.md](LICENSES.md)). `Dioxus.toml` déclare ces sidecars en `external_bin` pour le bundle ; en développement, `binaries.rs` les résout aussi dans `packages/desktop/binaries/`.

- **Desktop** : binaires empaquetés à côté de l'exécutable (bundles Dioxus desktop) + fallback de développement configurable.
- **Web** : ffmpeg/ffprobe installés côté serveur (même résolution par réglage/variables/PATH).
- Ordre de résolution (`binaries.rs`) :
  1. réglage `ffmpeg_path` / `ffprobe_path` (écran Réglages) ;
  2. variable d'environnement `STORY_CREATOR_FFMPEG_PATH` / `FFMPEG_PATH` (idem ffprobe) ;
  3. binaire à côté de l'exécutable (sidecar empaqueté) ;
  4. dossier `packages/desktop/binaries/<outil>-<target-triple>` en développement ;
  5. `PATH` système (fallback).
- Un chemin configuré mais introuvable produit une erreur explicite (pas de fallback silencieux).
- Diagnostic (`settings_binaries_diagnostic`) : présence, chemin, source, version de chaque binaire, encodeurs H.264 disponibles (`libx264`, `libopenh264`, `h264_videotoolbox`, `h264_nvenc`, `h264_qsv`, `h264_amf`, `h264_vaapi`), champ `ready` et liste d'erreurs. Exposé dans `/settings`. Au rendu/aperçu, les encodeurs matériels sont sondés une fois par process (petit encodage 64×64), utilisés en priorité s'ils fonctionnent, avec repli automatique sur `libx264`/`libopenh264`.

## 6 bis. Authentification desktop et web

- **Compte par défaut** seedé au premier lancement : identifiant `admin`, mot de passe `story-creator`. Le mot de passe est stocké **haché** (Argon2id + sel), jamais en clair dans SQLite/les logs. Ces valeurs sont dans le seed de configuration et modifiables.
- **Écran de connexion** identique desktop et web avant l’accès aux routes `/`, `/wizard`, `/studio`, `/settings`. Le desktop utilise le même stockage SQLite local ; le web utilise une session (cookie HttpOnly/SameSite + jeton CSRF).
- **Modification dans Réglages → Compte** : l’utilisateur change son identifiant et/ou son mot de passe (mot de passe actuel requis, mot de passe ≥ 8 caractères). Server functions : `auth_status`, `auth_login`, `auth_logout`, `auth_change_credentials`.
- **Défauts non figés** : les identifiants par défaut ne sont pas codés en dur dans la logique de contrôle d’accès ; ils sont initialisés en base au premier démarrage ou surchargés par réglage/configuration (`STORY_CREATOR_AUTH_USER`, `STORY_CREATOR_AUTH_PASSWORD` en option de déploiement). En production web, changer immédiatement le mot de passe par défaut.
- **Sécurité** : limitation des tentatives de connexion, comparaison à temps constant, invalidation de session à la modification du mot de passe ; voir [SECURITY_AUDIT.md](SECURITY_AUDIT.md).

## 7. Fournisseurs IA, clés et médias

- **Profils fournisseurs** : `provider_configs` stocke `id`, `name`, `base_url`, `kind` (`openai-compatible` ou `openrouter`), `models_json` (listes `text`/`image`/`tts`), `capabilities_json`, `priority`, `enabled`, `is_default`. **Aucune URL d’API ni aucun modèle n’est figé** : les valeurs seedées (`freellmapi` : `https://ia-freellmapi.applix.fr/v1`, modèle `auto`, priorité 10 ; `openrouter` : `https://openrouter.ai/api/v1`, `openrouter/auto`, priorité 20 ; provider local `local-kokoro` prioritaire pour le TTS) sont les défauts initiaux, et tous les champs sont modifiables dans Réglages → Fournisseurs IA (`provider_update`) : URL de base, modèles texte/image/TTS, priorité, activation, clé. Un bouton Réinitialiser restaure les défauts ; on peut créer/supprimer des profils OpenAI-compatibles. Un projet peut fixer son provider via `projects.provider_id` ; l'ordre effectif est : provider préféré (requête/projet) puis providers activés par priorité croissante.
- **Texte** : crate `genai` avec `ServiceTargetResolver` qui redirige chaque appel vers l'endpoint OpenAI-compatible du profil (adaptateur `OpenAI`), avec clé lue au moment de l'appel. Support des sorties structurées JSON via `JsonSchemaSpec` et fallback automatique sur le provider suivant en cas d'échec.
- **Clés API** : `secrets.rs` utilise le keyring OS (service `story-creator`, entrée = id provider). Fallback dev : `STORY_CREATOR_API_KEY_<ID_PROVIDER>` (non alphanumériques → `_`). Aucun cache ; suppression keyring effective immédiatement. Les réponses API n'exposent que `hasApiKey`/`apiKeySource` ; le front masque les champs sensibles dans le DebugPanel.
- **Images** : adaptateur OpenRouter `POST /images` (`aspect_ratio`, `resolution`, `response_format`, `input_references`) et adaptateur standard `POST /images/generations` (`size`, `response_format`, champ `image` pour les références). Lot jusqu'à 50 prompts, concurrence 3, retries/backoff sur 408/425/429/5xx et erreurs réseau, pas de retry sur 402, timeout 180 s, sauvegarde immédiate dans `cache/img` (projet ou app data), réutilisation du cache par hash (reprise des échecs).
- **Voix off** : profils `voice_profiles` seedés en français pour FreeLLMAPI (`model: "auto"`, voix OpenAI `nova`/`alloy`/`shimmer` traduites par le routeur) + catalogue `tts_list_voices`. `POST /audio/speech` avec `model`, `input`, `voice`, `response_format` (`mp3`/`wav`/`pcm`/`opus`/`aac`/`flac`), `instructions`, `speed` ; cache `cache/tts` par hash texte+modèle+voix+paramètres ; durée exacte via ffprobe (traitement `s16le` pour `pcm`).
- **Styles et cohérence** : 5 presets de styles intégrés (préfixe de style + suffixe anti-anachronisme/filigrane), CRUD styles/lieux, constructeur de prompt qui concatène de façon déterministe style + scène + fiches personnages + lieu + contraintes verticales 9:16 + suffixe.

## 7bis. Bible, scénario et storyboard

- **Bible** : `projects.tone/era/palette/style_preset_id` + `characters` (nom, description, marqueurs visuels/tenue, voix) + `locations` (nom, description, marqueurs). Toute modification d'une fiche, d'un lieu, du style ou des champs de bible rafraîchit les prompts des scènes et plans du projet ; les images déjà générées deviennent obsolètes (`needs_regeneration` vrai quand `image_generated_prompt_hash != prompt_hash`).
- **Découpage LLM multi-parties** (`script_split_text`) : `genai` avec schéma JSON strict ; cible d'épisodes `max(round(mots_source / 300), ceil(duree_estimee / duree_cible))` (1800 mots => 6 épisodes), et **au moins 2 parties dès que la durée totale estimée dépasse la durée maximale plateforme (par défaut 90 s)** — ex. « Le Corbeau et le Renard » (~160 mots ≈ 96 s) doit produire **2 épisodes/parties** ; chaque épisode 55–90 s, 15–21 lignes courtes, présent oral, bible injectée dans le prompt système. Le nombre de parties peut être imposé par l'utilisateur dans l'assistant (auto ou manuel). Remplace les épisodes du projet en transaction, estime la durée d'une ligne à ~100 mots/min (`mots × 600 ms`), associe les locuteurs aux personnages de la bible, synchronise le manifeste. **Validation post-génération** : chaque partie non vide, couverture complète du texte source sans troncature, ordre narratif continu ; en cas d'échec du schéma/durée, retry LLM puis découpage déterministe de secours.
- **Édition manuelle** : CRUD épisodes/scènes/lignes, réordonnancement validé (listes exactes), regénération LLM d'une ligne avec contexte (ligne précédente/suivante + bible). Toute mutation met à jour les durées d'épisode, recalcule les descriptions/prompts des plans de la scène concernée et réécrit `manifest.json`.
- **Storyboard** : `N = ceil(durée_audio_épisode / 3600 ms)` images, répartition par scène proportionnelle aux durées (au moins 1 si possible), fenêtres temporelles contiguës `start_ms/end_ms/duration_ms`, description concrète par plan (description de scène + extrait de narration), prompt = style + bible + description + composition verticale centrée + suffixe anti-texte/filigrane/anachronisme. Table `storyboard_shots` : `prompt`, `prompt_hash`, `image_asset_id`, `image_generated_prompt_hash`, `crop_focus_x/y` (0..1), `needs_regeneration` calculé.
- **Regénération image** : utilise le même pipeline que la génération d'images (fallback providers, cache), copie le résultat dans `projects/<id>/media/img/storyboard/<shot>-<hash>.<ext>`, crée un asset image et met à jour le plan ; l'ancien asset/fichier est remplacé.
- **UI `/studio`** : éditeur bible, scénario et storyboard avec sauvegarde automatique (onBlur / actions immédiates), aperçu du mapping scène → image → durée, édition des prompts, focus de recadrage et badges « image à regénérer ».

## 7ter. Production média

- **Voix off** (`voice_generate_episode`) : parcourt les lignes ordonnées, utilise le profil de voix du projet (ou le premier preset français à défaut), appelle `tts::synthesize_speech` en WAV, copie immédiatement dans `projects/<id>/media/audio/<ep>-<NN>.wav` (ex. `01-03.wav`), met à jour l'asset audio et `lines.duration_ms` (durée exacte ffprobe). Signature stockée dans `assets.metadata_json` (`lineHash` voix+paramètres+texte) : les lignes inchangées sont ignorées, les lignes modifiées ou manquantes seules sont regénérées ; le cache TTS par hash permet la reprise après crash sans nouvel appel. `voice_get_timings` calcule les timings sous-titres cumulés (`start_ms/end_ms/duration_ms`).
- **Bibliothèque** (`media_*`) : import local par chemin fichier (image PNG/JPEG/WebP/GIF ou audio WAV/MP3/OGG/FLAC/M4A) copié dans `media/img/library` ou `media/audio/library`, détection MIME par contenu, métadonnées ffprobe best effort, favoris (`assets.is_favorite`), aperçu data URL, suppression refusée si l'asset est référencé par une ligne/plan/bande son, remplacement de l'image d'un plan ou de la scène. Aucun appel IA.
- **Images par lots** (`storyboard_generate_episode_images`) : sélectionne les plans sans image, obsolètes ou au fichier manquant (ou `shotIds`/`force`), traite par lots de 3 maximum via le pipeline images (cache/retries/fallback), copie immédiatement en PNG canonique `media/img/<ep>-<NN>.png` (ex. `01-05.png`), met à jour asset + `image_generated_prompt_hash` + revue remise à `pending`, renvoie un résumé compact chemins/erreurs. Reprise : seules les images manquantes/obsolètes sont retraitées ; les timeouts réseau sont retentés avec backoff.
- **Bande son** (`soundtrack_*`) : configuration par épisode (`soundtracks`, incluse au manifeste) : mode `none|synth|music`, asset musique, boucle, ducking, volumes voix/musique en dB, fades, fréquence/bruit de la nappe, cible -16 LUFS. Nappe générée en cache par ffmpeg (`sine` + `anoisesrc color=pink` filtré + fades). Mixage : concaténation des WAV de lignes, fond bouclé/coupé à la durée voix avec fades, `sidechaincompress` voix→musique, volumes, loudnorm deux passes (`I=-16:TP=-1.5:LRA=11` mesuré puis linéaire) vers `out/<ep>-mix.wav`. Aperçu MP3 15 s max en data URL pour lecture UI.
- **Revue visuelle** (`review_*`) : `storyboard_shots.review_status` (`pending|approved|rejected`) et `review_flags_json` (`off_topic`, `duplicate`, `watermark`, `low_quality`), remis à `pending` quand l'image/prompt change. Planche contact ffmpeg (`out/<ep>-contact-sheet.png`) : grille 4 colonnes max, cellules 216×384, mapping `shotId → ligne/colonne/x/y`, positions manquantes signalées, image renvoyée en data URL pour affichage dans `/studio`.

## 7ter bis. Publication manuelle et automatique

- **Métadonnées de publication** (`publication_*`) : pour chaque épisode et chaque plateforme (TikTok, YouTube Shorts, Instagram Reels, Facebook Reels), génération via LLM (ou heuristique de secours) d'un titre, d'une description/caption, de tags/hashtags, d'une mention « contenu généré par IA » et des réglages de visibilité par défaut. Tout est éditable dans Studio → Publication, copiable en un clic et exporté dans `out/<ep>-<slug>.metadata.json`. Les métadonnées sont incluses dans le manifeste/export ZIP (sans secrets).
- **Comptes sociaux configurables** (`social_accounts_*`) : dans **Réglages → Publication**, l'utilisateur choisit le provider et configure ses endpoints/URLs, IDs de comptes/pages/chaînes, visibilité par défaut et credentials OAuth/API (stockés dans le keyring OS, jamais en base). Providers supportés : **treg MCP** (APIs cataloguées `tiktok.tiktok.video.publish.init`, `youtube.youtube.video.upload`, `instagram.instagram.media.container.create`+`instagram.instagram.post.publish`, `facebook.facebook.page.video.create`, ou passerelle multi-réseaux `postiz.postiz.media.upload`+`postiz.postiz.post.create`), **Postiz** et **APIs officielles directes**. Aucune URL/endpoint n'est figé.
- **Publication un clic** (`publication_publish`) : depuis Studio, sélection des plateformes puis clic **Publier** ; un job `publish` est créé (file de jobs : progression, logs, annulation/retry). Le job lit les métadonnées éditées, le MP4 rendu (`out/<ep>-<slug>.mp4`), l'asset/l'URL publique nécessaire (upload/média si l'API l'exige) et appelle le provider configuré ; le statut et l'URL publiée sont enregistrés dans `publications`. En cas d'erreur (OAuth expiré, quota, vidéo en transcodage), message clair + retry. La publication manuelle reste toujours possible sans compte connecté (copier/coller des métadonnées + fichier MP4).

## 7quater. Montage, sous-titres, animations et QA

- **Presets plateformes** : TikTok, YouTube Shorts, Instagram Reels, Facebook Reels seedés en 9:16 1080×1920, 30 fps, H.264 + AAC 48 kHz, 8000 kb/s, faststart, durées 30–90 s, safe zones UI/sous-titres/CTA et métadonnées (titre, description, hashtags). Un même épisode peut être rendu en une ou plusieurs variantes (`render_start` avec `platformPresetIds`).
- **OpenRouter** : `GET /models` est complété par `GET /images/models` et `GET /audio/speech/models` pour valider les modèles image/TTS dédiés ; le preset TTS de secours est `fish-audio/s3-pro:free` (mp3/pcm, sans voix obligatoire), et les voix OpenAI génériques (`nova`, `alloy`, `shimmer`, etc.) sont ignorées pour les modèles OpenRouter afin de ne pas polluer les voix spécifiques.
- **Sous-titres ASS** (`subtitles_generate`) : style par projet (`subtitle_styles` : police, taille, contour, MarginV, couleur, gras, alignment, max chars/lignes), découpage aux virgules/espaces, pages de 2 lignes par défaut, `PlayResX/Y` réels, marge effective = max(style, safe zone plateforme). Templates base/surlignage/kinétique selon le preset d'animation ; overlays titre/CTA optionnels. Fichier `out/<ep>-<slug>.ass`.
- **Animations** : 4 presets seedés (`anim-cinematic`, `anim-documentary`, `anim-dynamic`, `anim-kinetic`) avec mouvement (zoom/pan/parallaxe/statique), transition (`fade`, `slide`, `dissolve`, `circleopen`, etc.), template de sous-titres et overlay. Overrides par scène (`scenes.motion_style/transition_style`) ; UI de prévisualisation CSS + sélection.
- **Moteur de rendu** (`render_episode`) : mix audio (`out/<ep>-mix.wav`), images du storyboard recadrées selon focus 9:16, Ken Burns, transitions `xfade` 0,35 s avec offsets calculés pour conserver la durée audio, normalisation fps/format/setsar, sous-titres ASS brûlés, encodage H.264 sélectionné via diagnostic (`libx264`/`libopenh264`), AAC 48 kHz, bitrate plateforme, `+faststart`. Sortie `out/<ep>-<slug>.mp4` + sidecar metadata JSON. Exécuté via la file de jobs (`render` handler, progression/logs, annulation effective : polling 50 ms, SIGTERM/SIGKILL, suppression du fichier partiel, statut `cancelled`, réessai).
- **QA** (`render_qa` / incluse dans le rendu) : ffprobe (durée, dimensions, fps, codecs, bitrate, faststart), extraction de 3 frames clés dans `out/qa/`, analyse ffmpeg `blackdetect`/`freezedetect`/`silencedetect` (plans noirs, images figées, silences > 2 s), vérification des dimensions/fps/codecs, durée cible, bitrate, faststart, safe zones sous-titres, durées de plans 2,5–6 s, marqueurs de revue (filigrane/hors-sujet/doublon). Les erreurs bloquent le rapport (`qa.ok=false`), les avertissements (y compris anomalies black/freeze/silence) sont visibles dans l'UI avant validation finale.

## 7quinquies. UI de production

- **Accueil `/` (`ProjectDashboard`)** : liste multi-projets avec jaquette (première image du storyboard/asset), plateformes, statut calculé (`Brouillon`, `À découper`, `Storyboard à générer`, `Images manquantes`, `Prêt à rendre`, `Rendu disponible`), compteurs, recherche texte, filtre actifs/archivés/tous, création par texte/collé ou fichier `.txt`/`.md`, import zip, duplication, suppression, archivage (`projects.is_archived`). La server function `projects_overview` agrège les compteurs et la `coverAssetId` sans requêtes N+1 côté client.
- **Assistant `/wizard` (`CreationWizard`)** : cadrage (nom, texte/import fichier, plateforme/format/durée, style, animation, voix, sous-titres, musique none/synth/music + chemin, estimations mots/épisodes/durée/images et coût indicatif) puis épisode de bout en bout : découpage LLM, storyboard, génération voix/images/bande son, rendu multi-plateformes avec QA et aperçu vidéo. Chaque génération lourde (LLM, voix, images, rendu) exige une case de confirmation et affiche temps/coût estimés. Le cadrage met à jour `style_preset_id`, `platform_preset_id`, `voice_profile_id` et `animation_preset_id`.
- **Studio unique `/studio` (`StoryStudio`)** : sélection projet/épisode, texte source, bible, médias, scénario, voix off + lexique de prononciation, storyboard, animations, sous-titres ASS, bande son, rendu et file de jobs. `StudioVoice` lit les WAV par ligne et porte le `PronunciationLexicon` (aperçu, prononcer, regénérer la ligne) ; `StudioRender` lit l'aperçu vidéo via `render_preview` (transcodage ffmpeg 360p/15 s en cache) ; `JobQueue` partagé affiche progression, logs, annulation et reprise.
- **Réglages `/settings`** : fournisseurs/styles/voix/notifications/mises à jour, préférences langue/thème (persistées dans `settings`, appliquées au démarrage), presets plateformes/animations, diagnostic système (`fs2` : espace disque, permissions données/cache/temp), tests d'échantillons chat/image/TTS avec aperçu depuis le cache applicatif (`settings_preview_cache_file`, limité au dossier `cache/` par canonicalisation).

## 7sexies. Intégrations natives desktop (crate `desktop`)

- **Dialogues natifs** (`rfd`, desktop uniquement) : `dialog_pick_file` (text/image/audio/media/archive/executable), `dialog_pick_text_file` (lecture UTF-8 bornée à 1,5 Mo), `dialog_pick_lexicon_file` (JSON borné à 500 Ko) et `dialog_save_file` (export zip avec nom assaini). Branchés sur l'import texte/zip/média/musique, l'export de projet et le choix des binaires ffmpeg/ffprobe. En web, l'import texte/lexique passe par un `<input type="file">`, l'export par téléchargement JSON et les liens externes par `window.open`. Les server functions natives vivent dans `packages/api/src/api/desktop.rs` et délèguent au bridge `DesktopOps` (`desktop_bridge.rs`), enregistré au démarrage par `packages/desktop/src/native.rs` ; sans bridge (serveur web), elles renvoient `DESKTOP_ONLY`.
- **Instance unique** : côté desktop, crate `single-instance` (`fr.applix.story-creator-dx`) ; une seconde ouverture signale la fenêtre existante via un socket Unix (`$XDG_RUNTIME_DIR/story-creator-dx-show.sock`), qui appelle `set_minimized(false)` / `set_visible(true)` / `set_focus()`. La fenêtre est 1400×918 (min 960×640), titre « Story Creator », icône embarquée ; dossier WebView sous `<app_data>/webview`. Sans effet côté web.
- **Notifications** : côté desktop via `notify-rust`/notification système derrière des server functions locales validées (`notification_permission`, `notification_request_permission`, `notification_send`). L'UI Réglages permet d'activer/désactiver et tester ; les fins de rendu réussies/échouées sont notifiées quand la fenêtre est en arrière-plan. Le web utilise l'API Notification du navigateur si autorisée.
- **Mises à jour manuelles** : aucune vérification ni installation au démarrage. Les server functions `update_check` et `update_install` sont appelées uniquement depuis **Réglages → Mises à jour** (timeout 30 s, téléchargement ≤ 300 Mo, redémarrage après installation). Endpoint `latest.json` par défaut `https://github.com/STIFLEUR390/story-creator-dx/releases/latest/download/latest.json` (surcharge `STORY_CREATOR_UPDATE_ENDPOINT`), clé publique minisign `STORY_CREATOR_UPDATE_PUBLIC_KEY` requise pour installer ; la signature de l'artefact de la plateforme est vérifiée avant remplacement de l'exécutable. La clé privée ne doit jamais être commitée. En web, ces actions renvoient un message explicite (desktop uniquement).
- **DebugPanel (dev uniquement)** : wrapper `api_client` journalisant les appels et événements runtime, avec redaction des champs sensibles ; compilé uniquement en debug.
- **Sidecars ffmpeg/ffprobe et bundle** : `node scripts/fetch-ffmpeg.mjs` alimente `packages/desktop/binaries/` ; `Dioxus.toml` (`name = "Story Creator"`, `identifier = "com.opencode.story-creator"`, icônes `packages/desktop/assets/icons/*`, `external_bin` ffmpeg/ffprobe) configure le bundle. Résolution : réglage, env, à côté de l'exécutable (`ffmpeg` ou `ffmpeg-<target>`), `packages/desktop/binaries`, puis `PATH`.
- **Progression Kokoro** : `local_tts.rs` tient un registre global `DownloadTracker` (octets téléchargés/écrits réellement, fichier courant, total, annulation atomique) mis à jour par `download_file` ; `local_tts_download_status(voiceId)` expose l'état courant (`downloading`/`done`/`error`/`cancelled`) et l'UI Réglages → Voix l'interroge toutes les 300 ms pendant le téléchargement. `ensure_models` (téléchargement automatique lors d'une synthèse) partage le même registre ; `local_tts_cancel_download` positionne le drapeau d'annulation coopérative (fichier `.part` conservé pour reprise).

## 7sexies. Base de données

**SQLite** (`rusqlite`, fichier `story-creator.db`, migrations versionnées) reste la base unique pour le desktop et la version web auto-hébergée mono-utilisateur. Context7 n'expose pas de bibliothèque `pgrust` ; aucune migration vers PostgreSQL n'est prévue — un passage ultérieur à PostgreSQL/pgrust ne se justifierait que pour un vrai multi-utilisateur/multi-tenant (à documenter avant tout changement).

## 8. Sécurité et robustesse

Bonnes pratiques appliquées : validation aux frontières (server functions), anti-SSRF, anti-path-traversal, anti-zip-bomb, moindre privilège.

- **Surface d'entrée** : toutes les server functions valident leurs arguments ; côté web, l'application Axum définit une CSP stricte (`default-src 'self'`, `connect-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`) et ne sert que l'origine de l'application. Le desktop n'expose pas le serveur local sur le réseau (loopback uniquement). Une exposition web publique devra ajouter authentification, HTTPS et limitation de débit (voir [SECURITY_AUDIT.md](SECURITY_AUDIT.md)).
- **Validation Rust centrale (`security.rs`)** : identifiants `[A-Za-z0-9_-]` bornés, chemins relatifs sans `..`/absolu/backslash limités aux racines `media`/`out` avec vérification de containment canonique (anti-symlink), lecture de fichiers plafonnée, clés/valeurs de réglages validées (secrets refusés en clair, binaires exécutables uniquement), polices et couleurs ASS assainies contre l'injection de lignes de style.
- **Réseau / SSRF** : URLs providers et téléchargements d'images validées (http(s) uniquement, pas d'identifiants, blocage loopback/privé/link-local/métadonnées/CGNAT/IPv6 ULA, hôtes `.local`/`.internal`), résolution DNS contrôlée avant requête, redirections limitées à la même origine (sauf URLs GitHub fixes vérifiées SHA-256 du modèle Kokoro), téléchargement d'images distant en HTTPS uniquement, data URI limitées aux images et à 8 Mo.
- **Import de projets** : archive bornée (10 000 entrées, 5 Mo de manifeste, 200 Mo/fichier, 500 Mo décompressés), liens symboliques refusés, seules les entrées `media/` sont extraites, chemins d'assets du manifeste revalidés, styles d'animation filtrés sur listes blanches avant ffmpeg, rollback/suppression du dossier en cas d'échec.
- **Médias et processus** : lecture limitée et containment vérifié pour aperçu/suppression ; chemins binaires ffmpeg/ffprobe validés comme fichiers exécutables ; `Command::new` toujours appelé avec arguments séparés (aucun shell).
- **Secrets** : aucune clé API ni jeton OAuth social dans SQLite, les manifests ou les exports ; clés et tokens dans le keyring OS, fallback env documenté, redaction des arguments sensibles dans `api_client`/DebugPanel, aucune télémétrie réseau hors providers/APIs configurés. Les URLs de publication et endpoints sont validés comme les URLs providers (SSRF) et configurables dans Réglages.
- **Robustesse** : erreurs sérialisées `{ code, message }` (custom error implémentant `Serialize + Deserialize + AsStatusCode` pour Dioxus fullstack), écriture atomique des manifests et fichiers cache, transactions pour les migrations SQL.

## 8 bis. Hébergement web (Dokploy) et tests navigateur

- La cible **web** (`packages/web`, feature `server`) est destinée à être déployée sur **Dokploy** (via le MCP `dokploy-applix`) : `Dockerfile` Rust multi-stage construisant le front wasm + serveur Axum (`dx build --web --package web --release`), `docker-compose.yml`, volume persistant `/data` pour SQLite/médias/modèles, variables `STORY_CREATOR_DATA_DIR`, `IP`, `PORT`, clés API par environnement, ffmpeg/ffprobe installés dans l'image, Kokoro embarqué dans le binaire, domaine HTTPS généré/validé via Dokploy.
- Le serveur web est une application Axum explicite (`packages/web/src/main.rs`, feature `server`) : `serve_dioxus_application` + couche d'en-têtes de sécurité (CSP stricte, `X-Content-Type-Options`, `X-Frame-Options: DENY`, `Referrer-Policy`, HSTS, `Permissions-Policy`, COOP/CORP), plafond de corps de requête (96 Mo) et rejet des POST dont l'`Origin` ne correspond pas au `Host` (protection CSRF de base ; sessions/authentification en DX-11). Aucune couche CORS n'est ajoutée : seules les requêtes same-origin sont permises par le navigateur.
- Transferts web : quand un dialogue natif est indisponible, l'UI lit le fichier dans le navigateur (base64), l'envoie à `upload_stage_file` (stocké dans `cache/uploads/`, ≤ 64 Mo), réutilise le chemin avec les imports existants puis le supprime. L'export ZIP web passe par `project_export_zip_transfer` et un téléchargement Blob ; les exports plus gros restent au desktop.
- Les parcours de test de l’app hébergée sont exécutés avec **`agent-browser`** : connexion avec les identifiants par défaut (ou modifiés), navigation `/`, `/wizard`, `/studio`, `/settings`, vérifications d’erreurs console/réseau et captures. En local, même approche sur `http://127.0.0.1:8123`.
- Le détail de l’application Dokploy (id/environnement/URL) est à compléter dans `AGENTS.md` une fois créée (tâche DX-8).

## 9. Développement et vérification

- Prérequis : Rust stable, Dioxus CLI `dx` ≥ 0.7, cible `wasm32-unknown-unknown`, dépendances système WebKitGTK pour le desktop Linux (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`).
- Commandes : `dx serve --desktop --package desktop`, `dx serve --web --package web`, `dx check --web --package web`, `dx bundle --desktop --package desktop`.
- Vérifications : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`, `cargo test --workspace --locked` (tests par module listés dans [ROADMAP.md](ROADMAP.md)), `dx check` web/desktop. Ces étapes seront exécutées par la CI GitHub Actions du dépôt.
- Smoke tests réseau réels optionnels `real_freellmapi_*` avec `STORY_CREATOR_API_KEY_FREELLMAPI`, `real_openrouter_*` avec `STORY_CREATOR_API_KEY_OPENROUTER` et `--ignored`.
