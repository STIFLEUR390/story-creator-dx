# Contrat API — Story Creator DX (server functions Dioxus)

Le front (`packages/ui`) n'appelle jamais les server functions directement : il passe par `packages/ui/src/api_client/` (un module typé par domaine : `projects`, `script`, `providers`, `styles`, `media`, `jobs`, `local_tts`, `pronunciation`, `render`, `settings`, `desktop`). Les appels sont des fonctions Rust `async` exposées par `packages/api` via `#[post("/api/...")]` / `#[get]` / `#[server]` (Dioxus 0.7 fullstack). Côté serveur web, Dioxus génère les routes HTTP Axum correspondantes et le client wasm sérialise l'appel en HTTP ; côté desktop (fonctionnalité `desktop`), `api/server` est compilé dans le binaire et les appels s'exécutent directement en processus (sans serveur HTTP local).

- Arguments et retours en `camelCase` (`serde(rename_all = "camelCase")`).
- Aucune commande Tauri (`invoke`) ni événement natif : la progression des jobs et des téléchargements est lue par polling réactif (`use_resource`) via les server functions de lecture, ou poussée par un endpoint SSE Axum optionnel (`/api/jobs/events`, `/api/local-tts/events`).

## Authentification

Toutes les routes/API exigent une session authentifiée (sauf `auth_login`/`auth_status`). Le compte par défaut est seedé : identifiant `admin`, mot de passe `story-creator` (hash Argon2id), modifiable dans **Réglages → Compte**.

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `auth_status` | — | `AuthStatus { authenticated, username? }` | État de session courant. |
| `auth_login` | `username, password` | `AuthStatus` | Vérifie le hash ; crée la session (cookie/token). |
| `auth_logout` | — | `()` | Détruit la session. |
| `auth_change_credentials` | `currentPassword, newUsername?, newPassword?` | `AuthStatus` | Mot de passe actuel requis ; invalide les autres sessions. |

## Erreurs

Les server functions retournent `Result<T, ApiError>`. `ApiError` implémente `Serialize + Deserialize + AsStatusCode` (Dioxus fullstack), ce qui permet au client de recevoir le code et le message et au serveur de renvoyer un statut HTTP cohérent :

```json
{
  "code": "VALIDATION_ERROR | NOT_FOUND | CONFLICT | INTERNAL_ERROR",
  "message": "…"
}
```

Mapping HTTP : `VALIDATION_ERROR` → 400/422, `NOT_FOUND` → 404, `CONFLICT` → 409, autre → 500. Aucun secret ne figure dans les messages.

## Domaines

| Domaine | Préfixe / module | Statut portage |
| --- | --- | --- |
| projets / stockage | `projects_*`, `project_*` | porté |
| jobs | `jobs_*`, `job_*` | porté |
| réglages / binaires / dialogues / desktop | `settings_*`, `dialog_*`, `open_external_url`, `notification_*`, `update_*` | porté (dialogues/notifications/mises à jour desktop via bridge `DesktopOps`, `DESKTOP_ONLY` en web) |
| fournisseurs | `providers_*`, `provider_*` | porté |
| styles / prompts | `style_preset_*`, `location_*`, `prompt_build_image` | porté |
| médias (images, TTS, voix) | `media_*`, `voice_profile_*`, `tts_list_voices` | porté |
| bible / scénario / storyboard | `project_bible_*`, `character_*`, `script_*`, `episode_*`, `scene_*`, `line_*`, `storyboard_*` | porté |
| production média | `voice_*`, `media_*`, `storyboard_generate_episode_images`, `soundtrack_*`, `review_*` | porté |
| sous-titres / animations / plateformes | `subtitle_*`, `subtitles_generate`, `animation_presets_list`, `platform_*`, `project_animation_*` | porté |
| rendu & QA | `render_*` | porté |
| publication manuelle | `publication_metadata_*`, `publication_metadata_generate` | à porter |
| publication automatique | `social_accounts_*`, `publication_publish`, `publications_*` | à porter |
| TTS local Kokoro / lexique | synthèse via `local-kokoro` (`media_synthesize_speech`), `local_tts_*` / `pronunciation_*` | porté |
| authentification | `auth_*` | à porter |
| système desktop | `notification_*`, `update_*` | porté (desktop natif, `DESKTOP_ONLY` en web) |

## Types principaux

```ts
type Project = {
  id: string
  name: string
  description: string | null
  language: string
  sourceText: string | null
  stylePresetId: string | null
  platformPresetId: string | null
  voiceProfileId: string | null
  createdAt: string
  updatedAt: string
  isArchived: boolean
}

type ProjectOverview = {
  project: Project
  platformNames: string[]
  status: string
  statusCode: string
  coverAssetId: string | null
  episodesCount: number
  scenesCount: number
  linesCount: number
  shotsCount: number
  imagesCount: number
}

type RenderPreview = {
  episodeId: string
  platformId: string
  mimeType: string
  dataUrl: string
  bytes: number
  durationMs: number
}

type JobStatus = "queued" | "running" | "done" | "error" | "cancelled"

type Job = {
  id: string
  projectId: string | null
  episodeId: string | null
  kind: string
  status: JobStatus
  progress: number // 0..100
  payload: unknown
  result: unknown | null
  error: string | null
  createdAt: string
  startedAt: string | null
  finishedAt: string | null
  updatedAt: string
}

type JobLog = {
  id: number
  jobId: string
  level: string
  message: string
  createdAt: string
}

type BinariesDiagnostic = {
  ffmpeg: BinaryInfo
  ffprobe: BinaryInfo
  h264Encoders: string[]
  hardwareEncoders: {
    libx264: boolean
    libopenh264: boolean
    h264_vaapi: boolean
  }
  ready: boolean
  errors: string[]
}
```

En Rust, ces types sont définis dans `packages/api/src/models.rs` et partagés avec le client (mêmes types `serde`, pas de miroir TypeScript à maintenir).

## Projets / stockage

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `projects_list` | — | `Vec<Project>` | Triés par `updatedAt` décroissant. |
| `project_get` | `id` | `Project` | `NOT_FOUND` si absent. |
| `project_create` | `input: { name, description?, language?, sourceText? }` | `Project` | `name` trim non vide ≤ 200 car., langue défaut `fr`, crée l'arborescence + `manifest.json`. |
| `project_update` | `id, input: { name?, description?, language?, sourceText?, tone?, era?, palette?, stylePresetId?, platformPresetId?, voiceProfileId? }` | `Project` | Valide nom/langue/références, réécrit le manifeste. |
| `project_delete` | `id` | `()` | Supprime la ligne (cascade) et le dossier projet. |
| `project_duplicate` | `id` | `Project` | Nouveau nom `… (copie)`, copie les fichiers et recrée le manifeste. |
| `project_export_zip` | `id, destination` (desktop) / export HTTP (web) | `String` / octets | Écrit `manifest.json` + `media/` dans le zip ; exclut `cache/` et `out/`. |
| `project_import_zip` | `zipPath` (desktop) / upload (web) | `Project` | Valide format/version du manifeste et chemins ; nouveau `id`. |
| `project_cleanup_orphans` | — | `{ removedProjectDirs, removedFiles }` | Supprime dossiers projet inconnus et médias non référencés. |
| `projects_overview` | — | `Vec<ProjectOverview>` | Jaquette, plateformes, statut et compteurs par projet. |
| `project_set_archived` | `id, archived` | `Project` | Archive ou désarchive (manifeste mis à jour). |
| `project_set_provider` | `id, providerId` | `Project` | Associe un provider au projet. |

## Jobs

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `jobs_list` | `projectId?: Option<String>` | `Vec<Job>` | Filtre optionnel, plus récents d'abord. |
| `job_get` | `id` | `Job` | `NOT_FOUND` si absent. |
| `job_logs` | `id` | `Vec<JobLog>` | Ordre chronologique. |
| `job_cancel` | `id` | `Job` | Annulation coopérative ; `CONFLICT` si terminé. |
| `job_retry` | `id` | `Job` | Seulement `error` ou `cancelled` ; `CONFLICT` sinon. |

Suivi côté UI : polling des server functions précédentes (intervalle 1 s tant qu'un job est actif) ou abonnement SSE à `/api/jobs/events` (payload `Job` pour `updated`, `JobLog` pour `log`). Les mêmes informations restent lisibles par requête, ce qui garde l'UI fonctionnelle sans SSE.

## Réglages / binaires / système

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `settings_get` | `key` | `Option<String>` | Clé 1–100 car. |
| `settings_set` | `key, value` | `()` | Valeur ≤ 4096 car. |
| `settings_delete` | `key` | `()` | — |
| `settings_binaries_diagnostic` | — | `BinariesDiagnostic` | Résout ffmpeg/ffprobe, versions, encodeurs H.264, erreurs. |
| `settings_system_diagnostic` | — | `SystemDiagnostic` | Espace disque et permissions données/cache/temp. |
| `settings_preview_cache_file` | `path` | `MediaPreview` | Aperçu image/audio limité au dossier `cache/` applicatif. |
| `settings_set_binary_path` | `tool: "ffmpeg" \| "ffprobe", path: Option<String>` | `BinariesDiagnostic` | Vide/`null` efface ; chemin exécutable validé. |
| `dialog_pick_file` | `purpose` | `Option<String>` | Desktop uniquement (`rfd`) : text/image/audio/media/archive/executable. |
| `dialog_pick_text_file` | — | `Option<TextFileSelection>` | Desktop : lecture texte UTF-8 bornée à 1,5 Mo. |
| `dialog_pick_lexicon_file` | — | `Option<TextFileSelection>` | Desktop : JSON UTF-8 borné à 500 Ko. |
| `dialog_save_file` | `purpose, defaultName?` | `Option<String>` | Desktop : dialogue d'enregistrement. |
| `open_external_url` | `url` | `()` | Liens `http(s)`/`mailto`/`tel` uniquement, identifiants refusés. |
| `notification_permission` | — | `"granted" \| "denied" \| "prompt"` | Desktop : état de permission notifications. |
| `notification_request_permission` | — | `"granted" \| "denied" \| "prompt"` | Desktop : demande l'autorisation. |
| `notification_send` | `title, body` | `()` | Desktop : notification native (titre ≤ 120, message ≤ 1000). |
| `update_check` | — | `UpdateCheckResult` | Desktop : vérification manuelle uniquement. |
| `update_install` | — | `()` | Desktop : télécharge, vérifie la signature, installe et redémarre. |

Ces server functions desktop passent par le bridge `DesktopOps` enregistré par `packages/desktop` au démarrage. Sur le serveur web simple, le bridge est vide et elles renvoient `ApiError { code: "DESKTOP_ONLY" }` ; l'UI bascule alors sur les APIs du navigateur (champ de fichier, téléchargement, `window.open`, API Notification).

## Transferts de fichiers (web)

Utilisés par le repli navigateur quand les dialogues natifs sont indisponibles. Les fichiers temporaires vivent dans `<app_data>/cache/uploads/` et sont supprimés après l'import.

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `upload_stage_file` | `fileName, dataBase64` | `StagedUpload { path, name, bytes }` | Décode un fichier navigateur (≤ 64 Mo bruts), nom assaini, renvoie le chemin serveur temporaire. |
| `upload_discard_file` | `path` | `bool` | Supprime un fichier temporaire ; tout chemin hors de `cache/uploads/` est refusé. |
| `project_export_zip_transfer` | `id` | `FileTransfer { fileName, dataBase64, bytes }` | Zippe le projet (≤ 64 Mo) pour un téléchargement navigateur. |

`project_import_zip`, `media_import_file` et `soundtrack_import_music` réutilisent le chemin temporaire. Les archives plus grosses (ou un export média complet) passent par l'application desktop : le base64 sur JSON garde tout le fichier en mémoire.

## Fournisseurs et clés API

| Server function | Arguments | Retour |
| --- | --- | --- |
| `providers_list` | — | `Vec<ProviderConfig>` (sans clé : `hasApiKey`, `apiKeySource`, `envVar`) — URL/modèles par défaut éditables |
| `provider_get` | `id` | `ProviderConfig` |
| `provider_create` | `input: { id?, name, baseUrl, models: { text?, image?, tts? }, kind?, capabilities?, priority?, enabled?, isDefault? }` | `ProviderConfig` |
| `provider_update` | `id, input: { name?, baseUrl?, models?, priority?, enabled?, kind?, … }` | `ProviderConfig` | Met à jour URL et modèles (aucun défaut figé) ; `provider_reset_defaults` restaure les seeds. |
| `provider_delete` | `id` | `()` (supprime aussi la clé keyring) |
| `provider_set_default` | `id` | `ProviderConfig` |
| `provider_set_api_key` | `providerId, apiKey` | `ProviderConfig` (clé jamais renvoyée) |
| `provider_delete_api_key` | `providerId` | `ProviderConfig` |
| `provider_test_connection` | `id` | `ProviderConnectionTest` (GET `/models`, validation des modèles) |
| `provider_list_models` | `id` | `Vec<String>` | Liste les modèles disponibles pour l’URL/la clé configurées. |
| `provider_reset_defaults` | — | `Vec<ProviderConfig>` | Réinitialise URL/modèles/priorités aux valeurs par défaut seedées. |
| `provider_generate_text` | `request: ProviderTextRequest` | `ProviderTextResponse` (texte/JSON structuré via `genai`, fallback) |

## Styles, lieux et prompts

| Server function | Arguments | Retour |
| --- | --- | --- |
| `style_presets_list` / `style_preset_get` | — / `id` | `Vec<StylePreset>` / `StylePreset` |
| `style_preset_create` / `style_preset_update` / `style_preset_delete` | `input` / `id, input` / `id` | `StylePreset` / `StylePreset` / `()` |
| `locations_list` | `projectId?` | `Vec<Location>` |
| `location_create` / `location_update` / `location_delete` | `input` / `id, input` / `id` | `Location` / `Location` / `()` |
| `prompt_build_image` | `input: { projectId, description, stylePresetId?, characterIds?, locationId?, extraInstructions? }` | `PromptBuildResult` |

Les presets intégrés peuvent être modifiés mais pas supprimés (`CONFLICT`).

## Médias (voix off et images)

| Server function | Arguments | Retour |
| --- | --- | --- |
| `voice_profiles_list` | `projectId?` | `Vec<VoiceProfile>` |
| `voice_profile_create` / `voice_profile_update` / `voice_profile_delete` | `input` / `id, input` / `id` | `VoiceProfile` / `VoiceProfile` / `()` |
| `tts_list_voices` | — | `Vec<TtsVoiceOption>` |
| `media_synthesize_speech` | `input: { projectId?, providerId?, voiceProfileId?, model?, voice?, language?, instructions?, text, responseFormat?, speed? }` | `TtsSynthesizeResult` (chemin cache, `durationMs`, `cached`, `cacheKey`) |
| `media_generate_images` | `input: { projectId?, providerId?, model?, prompts[], aspectRatio?, resolution?, responseFormat?, inputReferences?[] }` | `ImageBatchResult` (items `ok/result/error`, cache, fallback) |

Les réponses de médias ne contiennent jamais les octets bruts : uniquement chemins locaux/cache, tailles, durées et métadonnées. Les clés API ne figurent dans aucun retour, événement ou export. Les aperçus passent par des data URL bornées ou des endpoints dédiés (`/api/media/preview/{id}`).

## Bible, scénario et storyboard

| Server function | Arguments | Retour |
| --- | --- | --- |
| `project_bible_get` | `projectId` | `ProjectBible` (projet, style, personnages, lieux) |
| `project_bible_update` | `projectId, input: { tone?, era?, palette?, stylePresetId? }` | `ProjectBible` (prompts rafraîchis) |
| `characters_list` | `projectId` | `Vec<Character>` |
| `character_create` / `character_update` / `character_delete` | `input` / `id, input` / `id` | `Character` / `Character` / `()` |
| `script_get` | `projectId` | `ScriptManifest` (épisodes → scènes → lignes) |
| `script_split_text` | `input: { projectId, text?, providerId?, model? }` | `ScriptManifest` |
| `episode_update` | `id, input: { title?, summary? }` | `ScriptManifest` |
| `episodes_reorder` | `projectId, orderedIds[]` | `ScriptManifest` |
| `scene_create` / `scene_update` / `scene_delete` | `input` / `id, input` / `id` | `ScriptManifest` |
| `scenes_reorder` | `episodeId, orderedIds[]` | `ScriptManifest` |
| `line_create` / `line_update` / `line_delete` | `input` / `id, input` / `id` | `ScriptManifest` |
| `lines_reorder` | `episodeId, orderedIds[]` | `ScriptManifest` |
| `line_regenerate` | `id, input: { providerId?, model?, instructions? }` | `ScriptManifest` |
| `storyboard_get` | `episodeId` | `StoryboardResult` |
| `storyboard_generate` | `episodeId` | `StoryboardResult` (`N = ceil(durée / 3600 ms)`) |
| `storyboard_update_shot` | `shotId, input: { description?, prompt?, cropFocusX?, cropFocusY? }` | `StoryboardResult` |
| `storyboard_regenerate_prompt` | `shotId` | `StoryboardResult` |
| `storyboard_regenerate_image` | `shotId, input: { providerId?, model?, inputReferences?, resolution? }` | `StoryboardResult` |

Les mutations de personnages/lieux/bible/style recalculent les `prompt_hash` des plans et signalent les images obsolètes.

## Production média

| Server function | Arguments | Retour |
| --- | --- | --- |
| `voice_generate_episode` | `episodeId, input: { voiceProfileId?, providerId?, model?, force?, lineIds? }` | `VoiceGenerationResult` (générées/ignorées/échecs + items + timings) |
| `voice_get_timings` | `episodeId` | `EpisodeTimings` |
| `media_list` | `projectId, kind?, favoritesOnly?` | `Vec<MediaAsset>` |
| `media_import_file` | `input: { projectId, sourcePath, kind?, episodeId? }` (desktop) / upload (web) | `MediaAsset` |
| `media_delete` | `id` | `()` (`CONFLICT` si référencé) |
| `media_set_favorite` | `id, favorite` | `MediaAsset` |
| `media_preview` | `id` | `MediaPreview` (data URL bornée) |
| `media_replace_shot_image` | `shotId, assetId` | `StoryboardResult` |
| `media_replace_scene_image` | `sceneId, assetId` | `StoryboardResult` |
| `storyboard_generate_episode_images` | `episodeId, input: { providerId?, model?, resolution?, inputReferences?, shotIds?, force? }` | `EpisodeImagesResult` |
| `soundtrack_get` | `episodeId` | `SoundtrackSettings` |
| `soundtrack_update` | `episodeId, input: { mode?, assetId?, loopMusic?, ducking?, voiceVolumeDb?, musicVolumeDb?, fadeInMs?, fadeOutMs?, synthFrequencyHz?, synthNoiseLevel? }` | `SoundtrackSettings` |
| `soundtrack_import_music` | `episodeId, sourcePath, loopMusic?` | `SoundtrackSettings` |
| `soundtrack_preview` | `episodeId` | `SoundtrackPreviewResult` (MP3 15 s max + data URL) |
| `soundtrack_mix` | `episodeId` | `SoundtrackMixResult` (`out/<ep>-mix.wav`, `integratedLufs`) |
| `review_update_shot` | `shotId, input: { status?, flags?[] }` | `StoryboardResult` |
| `review_generate_contact_sheet` | `episodeId` | `ContactSheetResult` |

## Plateformes, animations, sous-titres et rendu

| Server function | Arguments | Retour |
| --- | --- | --- |
| `platform_presets_list` / `platform_preset_get` | — / `id` | `Vec<PlatformPreset>` / `PlatformPreset` |
| `animation_presets_list` | — | `Vec<AnimationPreset>` |
| `project_animation_get` | `projectId` | `ProjectAnimation` |
| `project_animation_update` | `projectId, input: { animationPresetId?, scenes?: [{ sceneId, motionStyle?, transitionStyle? }] }` | `ProjectAnimation` |
| `subtitle_style_get` / `subtitle_style_update` | `projectId` / `projectId, input: { fontName?, fontSize?, outline?, marginV?, bold?, primaryColor?, outlineColor?, alignment?, maxChars?, maxLines? }` | `SubtitleStyle` |
| `subtitle_fonts_list` | — | `Vec<String>` |
| `subtitles_generate` | `episodeId, platformPresetId?` | `SubtitleResult` (ASS `out/<ep>-<slug>.ass`) |
| `render_start` | `input: { episodeId, platformPresetIds?, includeSubtitles? }` | `Job` (kind `render`, suivi par polling/SSE) |
| `render_preview` | `episodeId, platformPresetId` | `RenderPreview` (extrait 360p/15 s en data URL) |
| `render_validate` | `episodeId, platformPresetId` | `RenderQaReport` |
| `render_outputs_list` | `episodeId` | `Vec<RenderOutputFile>` (`fileName`, `relativePath`, `kind` video/subtitles/metadata/audio, `platformSlug?`, `bytes`) — fichiers `out/<NN>-*` de l'épisode |
| `render_output_transfer` | `episodeId, fileName` | `FileTransfer` (base64, ≤ 64 Mo) pour télécharger un rendu depuis le navigateur ou la webview desktop |

Le résultat du job `render` contient `RenderBatchResult` : `outputs` (`out/<ep>-<slug>.mp4`, metadata JSON, probe et QA), `errors` par plateforme.

## Voix locale Kokoro et lexique de prononciation

| Server function | Arguments | Retour |
| --- | --- | --- |
| `local_tts_list_voices` | — | `Vec<LocalTtsVoice>` (nom, langue, taille, licence, URL, SHA-256, `downloaded`) |
| `local_tts_download_voice` | `voiceId` | `LocalTtsVoice` (téléchargement `.part` reprenable + SHA-256 ; progression réelle via `local_tts_download_status` ; annulation coopérative via `local_tts_cancel_download`) |
| `local_tts_download_status` | `voiceId` | `Option<LocalVoiceDownloadEvent>` (`voiceId`, `fileName`, `downloadedBytes`, `totalBytes`, `status: downloading\|done\|error\|cancelled`, `error?`) — partagé avec le téléchargement automatique de `ensure_models` |
| `local_tts_cancel_download` | `voiceId` | `bool` |
| `local_tts_delete_voice` | `voiceId` | `Vec<LocalTtsVoice>` |
| `pronunciation_rules_list` | `projectId` | `Vec<PronunciationRule>` |
| `pronunciation_rule_save` | `projectId, input: { id?, source, replacement, mode? }` | `Vec<PronunciationRule>` |
| `pronunciation_rule_delete` | `projectId, id` | `Vec<PronunciationRule>` |
| `pronunciation_rules_seed` | `projectId` | `Vec<PronunciationRule>` (noms du conte) |
| `pronunciation_preview` | `projectId, text` | `PronunciationPreview` |
| `pronunciation_rewrite_text` | `projectId, input: { text, providerId?, model?, instructions? }` | `PhoneticRewriteResult` | Réécriture LLM phonétique (`phonetic.rs`) : lexique d'abord, sortie JSON validée, repli lexique en cas d'échec ; utilisée par `voice_generate_episode` avec `usePhoneticLlm`. |
| `pronunciation_synthesize_preview` | `projectId, input: TtsSynthesizeInput` | `PronunciationSynthesizePreview` |
| `pronunciation_lexicon_export` / `pronunciation_lexicon_export_file` | `projectId` / `projectId, destination` | JSON / chemin écrit |
| `pronunciation_lexicon_import` | `projectId, json` | `Vec<PronunciationRule>` |

Le provider intégré `local-kokoro` (priorité 0, `tts: true`, modèle `kokoro-82m`) utilise la voix française `ff_siwis` sans clé API via `media_synthesize_speech`/`voice_generate_episode` ; les règles de prononciation `ipa` sont converties en phonèmes Kokoro et passées via `TtsSynthesizeInput.phonemeText` (champ interne optionnel) pour la synthèse locale uniquement, sans modifier le texte de la ligne ni les sous-titres ; le modèle `kokoro-v1.0.onnx` (~325 Mo) et `voices-v1.0.bin` (~28 Mo) sont téléchargés au premier appel dans `models/kokoro/` (SHA-256 vérifié ; chemins surchargeables par `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH`). `voice_generate_episode` accepte `lineIds` pour une régénération ciblée (et `voice_regenerate_line` force une ligne). Le lexique est inclus dans `manifest.json` et les exports/imports ZIP de projet ; par défaut les règles orthographiques sont `Makeda→Makéda`, `Arwe→Arwé`, `Axoum→Aksoum`, `teff→tèf` (les règles `ipa` sont converties en phonèmes Kokoro pour la synthèse locale et ignorées par les fournisseurs cloud).

## Publication réseaux sociaux

### Métadonnées de publication (manuelle)

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `publication_metadata_get` | `episodeId, platformPresetId` | `PublicationMetadata` | Titre, description/caption, tags/hashtags, mention IA, visibilité, URL publiée. |
| `publication_metadata_generate` | `episodeId, platformPresetId, input?: { providerId?, model?, instructions? }` | `PublicationMetadata` | Génère via LLM (fallback heuristique) ; éditable ensuite. |
| `publication_metadata_update` | `episodeId, platformPresetId, input: { title?, description?, tags?, makeForKids?, isAigc?, privacy? }` | `PublicationMetadata` | Persisté dans le manifeste/DB et export JSON metadata. |
| `publication_metadata_export` | `episodeId, platformPresetId` | JSON / fichier | Exporte `out/<ep>-<slug>.metadata.json`. |

### Comptes sociaux et publication automatique (un clic)

| Server function | Arguments | Retour | Notes |
| --- | --- | --- | --- |
| `social_accounts_list` | — | `Vec<SocialAccount>` | Sans secrets : provider, endpoint URL, account/channel/page ID configurés, `hasCredentials`. |
| `social_account_create` | `input: { provider: "treg"\|\"postiz\"\|\"tiktok\"\|\"youtube\"\|\"instagram\"\|\"facebook\", name, endpointUrl?, accountId?, metadata? }` | `SocialAccount` | URLs/endpoints et IDs **éditables**, aucun endpoint figé. |
| `social_account_update` / `social_account_delete` | `id, input` / `id` | `SocialAccount` / `()` | — |
| `social_account_set_credentials` | `id, credentials` | `SocialAccount` | Stockage keyring OS uniquement ; jamais renvoyé. |
| `social_account_test` | `id` | `SocialConnectionTest` | Teste la connexion (ex. validation compte treg/Postiz/API). |
| `publication_publish` | `input: { episodeId, platformPresetIds?, accountIds?, scheduleAt?, mode?: "now"\|\"schedule\"\|\"draft" }` | `Job` (kind `publish`) | Crée un job de publication ; progression via jobs polling/SSE. |
| `publication_get` / `publications_list` | `id` / `episodeId?` | `Publication` / `Vec<Publication>` | Statut, URL publiée, erreur, provider, timestamps. |

Providers/endpoints treg utilisés (catalogue vérifié) : `tiktok.tiktok.video.publish.init` (+ `status`), `youtube.youtube.video.upload`, `instagram.instagram.media.container.create` + `instagram.instagram.post.publish`, `facebook.facebook.page.video.create`, et `postiz.postiz.media.upload` + `postiz.postiz.post.create` (mode `now`/`schedule`/`draft`). Les URLs/IDs de comptes sont configurables ; les credentials restent dans le keyring ou le compte connecté treg.

## DebugPanel (dev uniquement)

Les appels `api_client` sont journalisés dans le DebugPanel (onglet Runtime) avec leur résultat/erreur ; les champs sensibles (`apiKey`, `password`, `secret`, `token`, `authorization`) sont remplacés par `[REDACTED]`. Le DebugPanel est compilé uniquement en `debug_assertions` et absent du bundle de production.
