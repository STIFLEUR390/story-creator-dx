# Story Creator

Prototype **local-first** d'une application qui transforme un conte en épisodes vidéo verticaux (9:16). Tout est simulé localement : aucun compte, aucun backend et aucune requête réseau obligatoire.

## Lancement

```bash
bun install
bun run dev
```

Le projet fonctionne aussi avec npm (`npm install && npm run dev`). Ouvrez l'URL affichée par Vite.

Scripts : `bun run build` (typecheck + build), `bun run preview`, `bun test` (Vitest).

## Ce que fait le prototype

- **`/` — Projets** : grille de projets, recherche instantanée, filtres par statut et plateforme, tri, ouverture, duplication, archivage, suppression confirmée, import/export JSON, dépôt de `.txt`/`.md`/`.json`.
- **`/wizard` — Assistant** : six étapes (cadrage, source, scénario, storyboard, production, rendu), estimations temps/coût, confirmations avant génération, file de jobs annulable, aperçu 9:16 et export.
- **`/studio` — Atelier** : bible éditable, bibliothèque d'images, storyboard réordonnable par glisser-déposer, aperçu vidéo simulé, narration et formes d'onde, lexique de prononciation, ducking/loudnorm et panneau QA.
- **`/settings` — Réglages** : fournisseurs IA et keyring masqué, styles, voix Kokoro simulées, presets plateformes, préférences (langue, thème), diagnostics, échantillons, notifications et mises à jour.

Un jeu de démo « Le Corbeau et le Renard » (deux épisodes, scènes, vignettes SVG et voix simulées) est chargé automatiquement au premier lancement.

Raccourci développeur : `Ctrl/Cmd + D` ouvre un panneau de debug avec les réglages et logs **redactés** (uniquement en mode développement).

## Architecture

```
src/
  features/        dashboard, wizard, studio, settings — une route = un dossier
  components/      composants partagés (Card, Chip, Modal, Stepper, JobQueue,
                   StoryboardEditor, VideoPreview916, SubtitleOverlay, QaPanel, Toast…)
  hooks/           useProjects, useWizard, useStudio, useJobs, useSettings
  store/           Zustand + persistance des préférences d'interface
  lib/
    db.ts          Dexie / IndexedDB : projets, images, voix, jobs, réglages, keyring, lexique
    mock-ai.ts     découpage déterministe (hash du texte), prompts, sous-titres
    mock-images.ts placeholders SVG déterministes + cache par hash
    mock-voice.ts  WAV silencieux/bip court via Web Audio / dataURL
    jobs.ts        file simulée, progression, logs, AbortController
    export.ts      manifeste JSON + aperçu HTML autonome
    platform/      couche système : web (navigateur) et desktop (Tauri 2)
    validation.ts  validation des entrées et des projets importés
    redaction.ts   masquage des clés et secrets dans les logs/UI
```

Les états métier sont écrits dans IndexedDB ; Zustand garde un miroir en mémoire et persiste uniquement les préférences d'interface. Au rechargement, les jobs encore « running » sont marqués `canceled`.

## Brancher de vrais providers

Remplacez les mocks sans toucher aux features :

1. `lib/mock-ai.ts` → appelez le fournisseur configuré via `platform.invoke`-like IPC (`tauri command generate_script`) ou `fetch` vers la base URL du profil. La clé se lit avec `platform.keyringGet(profileId)` et ne doit jamais être mise dans un projet, un log ou un export.
2. `lib/mock-images.ts` → remplacez `generateImageDataUrl` par un appel IPC qui renvoie un dataURL ; gardez le cache par hash.
3. `lib/mock-voice.ts` → remplacez le WAV simulé par la voix Kokoro/cloud réelle, en conservant `VoiceLine.durationMs`.
4. `lib/jobs.ts` → faites rapport progress/logs via les mêmes hooks ; l'annulation doit toujours appeler `abort`.
5. `lib/export.ts` → remplacez la génération HTML/JSON par un vrai rendu ffmpeg via une commande Tauri.

Les composers et hooks ne dépendent que des types dans `types.ts` : changer l'implémentation de `lib/` suffit.

## Desktop (Tauri 2)

Un scaffold minimal est fourni dans `src-tauri/`. Pour basculer :

```bash
VITE_PLATFORM=desktop bun run dev   # puis cargo tauri dev dans src-tauri/
```

`VITE_PLATFORM=desktop` sélectionne l'adaptateur Tauri dès que la passerelle `__TAURI_INTERNALS__` est présente ; sinon l'adaptateur web prend le relais. Les commandes Rust du scaffold (`pick_text_file`, `pick_image_file`, `save_file`, `notify`, `ffmpeg_status`, `disk_space`, `keyring_*`) correspondent exactement à l'interface `PlatformAdapter`. L'empaquetage natif nécessite la toolchain Rust et les icônes Tauri ; il n'a pas été exécuté dans ce prototype.

## Limites assumées

- Le rendu vidéo est un lecteur HTML/CSS séquençant les plans ; aucun ffmpeg n'est appelé et aucun MP4 n'est encodé.
- L'export est un manifeste JSON et un fichier HTML autonome, pas une vraie archive ZIP binaire.
- Le keyring est un stockage local non chiffré (les valeurs ne sont jamais affichées en clair).
- Les estimations de temps et de coût sont indicatives.
