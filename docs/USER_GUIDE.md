# Guide utilisateur — Story Creator DX

> Guide complet, illustré et pas à pas (installation, configuration, exemple « Le Corbeau et le Renard », limites, dépannage) : [guide/README.md](guide/README.md).

> **Note de portage** : ce guide décrit l'application portée vers Dioxus 0.7.10. Les captures d'écran proviennent de l'application Tauri d'origine (`story-creator`) et seront remplacées au fur et à mesure du portage ; les libellés et parcours fonctionnels sont conservés.

Story Creator DX transforme un conte ou un récit en épisodes vidéo verticaux 9:16 sous-titrés, prêts pour TikTok, YouTube Shorts, Instagram Reels et Facebook Reels. L'application est locale-first : projets, médias et rendus restent sur votre machine ; seuls les appels aux fournisseurs IA configurés sortent du réseau local.

## 1. Installation

Prérequis : Rust stable, Dioxus CLI `dx` ≥ 0.7, cible `wasm32-unknown-unknown` pour le web, et les dépendances système WebKitGTK pour le desktop Linux (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
# Desktop (WebView native + serveur local)
dx serve --desktop --package desktop

# Web (wasm + serveur Axum)
dx serve --web --package web
```

Pour produire un paquet desktop : `dx bundle --desktop --package desktop`. Les binaires ffmpeg/ffprobe sont embarqués en sidecars côté desktop ; Kokoro TTS est intégré dans le binaire : aucune installation système de ffmpeg n'est requise pour l'utilisateur final. Voir [LICENSES.md](LICENSES.md) pour leurs licences.

## 1 bis. Connexion par défaut

Au premier lancement (desktop ou web), se connecter avec :

- **Identifiant** : `admin`
- **Mot de passe** : `story-creator`

Modifier ces identifiants dans **Réglages → Compte** (mot de passe actuel requis). Aucune URL ni modèle n’est figé : tout se règle dans **Réglages → Fournisseurs IA** (URL de base, modèles texte/image/TTS, priorité, activation, clé), avec réinitialisation possible aux valeurs par défaut.

## 2. Configurer la voix et un fournisseur IA

**TTS local hors ligne (recommandé, 0 €)** : Kokoro-82M est intégré à l'application (aucun binaire externe). Au premier appel, le modèle `kokoro-v1.0.onnx` (~310 Mo, Apache-2.0) et les voix `voices-v1.0.bin` (~27 Mo, dont `ff_siwis` CC-BY 4.0 SIWIS) sont téléchargés dans `models/kokoro/` et vérifiés par SHA-256. Le profil « Narrateur local — Siwis (Kokoro) » est proposé en premier. Aucune clé API n'est nécessaire.

1. Ouvrir **Réglages → Fournisseurs**.
2. Deux profils sont préconfigurés (**FreeLLMAPI** prioritaire et **OpenRouter**), mais **tout est modifiable** : nom, URL de base, modèles texte/image/TTS, priorité, activation. Vous pouvez ajouter tout endpoint compatible OpenAI et réinitialiser les valeurs par défaut.
3. Saisir la clé API dans le champ prévu : elle est stockée dans le keyring de l'OS (Secret Service, Keychain, Credential Manager), jamais dans SQLite, les manifests ou les exports.
4. Cliquer sur **Tester la connexion** puis **Lister les modèles** pour valider les modèles texte/image/TTS.
5. Fallback développement uniquement : variables d'environnement `STORY_CREATOR_API_KEY_FREELLMAPI` / `STORY_CREATOR_API_KEY_OPENROUTER` (ou clé du provider). Ne pas utiliser en production.

Endpoints utilisés : `POST /chat/completions` (texte structuré via `genai`), `POST /images` ou `POST /images/generations` (images), `POST /audio/speech` (voix).

## 3. Créer un épisode en moins de 15 minutes

1. **Accueil** : *Nouveau projet*, collez votre conte (ou importez un fichier texte), choisissez un style visuel et une plateforme (TikTok, YouTube Shorts, Instagram Reels, Facebook Reels).
2. **Assistant** (`/wizard`) : cadrez la durée, le style, les sous-titres, la musique et la voix, puis validez les estimations avant les générations lourdes.
3. **Scénario** (`/studio`) : découpez le texte en **parties/épisodes** et lignes de narration (100 mots/min environ). Un conte plus long que la durée d’une vidéo (90 s par défaut) doit produire plusieurs parties — ex. « Le Corbeau et le Renard » = **2 parties / 2 vidéos** ; l’assistant permet de fixer le nombre de parties. Chaque ligne est éditable, réordonnable, supprimable ou régénérable.
4. **Bible de projet** : renseignez personnages, lieux, époque, palette et ton. Ces fiches sont injectées dans tous les prompts ; modifier une fiche signale les images à regénérer.
5. **Voix off** : synthèse française ligne par ligne via Kokoro local (hors ligne) ou l'API TTS OpenAI-compatible en secours. Les fichiers sont nommés `<ep>-<NN>.wav`, mis en cache par hash texte+voix+paramètres et repris après interruption. Le **lexique de prononciation** (dans Studio → Voix) permet d'ajouter des règles mot → réécriture ou phonèmes IPA : le moteur reçoit le texte transformé, les lignes et sous-titres gardent l'orthographe originale ; aperçu, bouton « Prononcer », regénération ciblée d'une ligne, import/export JSON ; les noms du conte (Makeda → Makéda, Arwe → Arwé, etc.) sont prêts via « Noms du conte ».
6. **Storyboard** : le nombre d'images est calculé à partir des durées audio réelles (`ceil(durée / 3,6)`), avec un prompt par image (style fixe + description + cadrage vertical + consignes anti-texte/filigrane). Générez par lots de 3 maximum ; les échecs sont retentis et seules les images manquantes sont régénérées.
7. **Revue visuelle** : planches contact par épisode, marquage des images hors-sujet/brouillons/filigranes, remplacement par la bibliothèque média ou regénération. La bibliothèque permet d'importer images/audio locaux, définir le focus de recadrage 9:16, marquer les favoris et supprimer.
8. **Bande son** : nappe synthétique paramétrable (drone + bruit rose filtré, fades) ou musique importée en boucle, ducking sous la voix, loudnorm -16 LUFS.
9. **Sous-titres et animations** : style ASS (police, taille, contour, marge verticale, couleurs, surlignage), découpage ~42 caractères sur 2 lignes maximum, safe zones par plateforme. Styles de mouvement (zoom, pan, parallaxe), transitions et templates de sous-titres/overlays sont prévisualisables.
10. **Rendu** : file de jobs avec progression, logs, annulation et reprise. Le rendu assemble les plans (recadrage 9:16 centré, Ken Burns, `xfade` 0,35 s, normalisation fps/format), mixe l'audio et encode H.264 + AAC 48 kHz avec faststart. Une QA automatique vérifie durée, dimensions, fps, codecs, bitrate, frames clés et signale les anomalies avant validation.
11. **Export** : le même épisode peut être exporté en variantes TikTok, YouTube Shorts, Instagram Reels et Facebook Reels (1080×1920, 30 fps, ~8 Mb/s, durées cibles 30–90 s).
12. **Publication** : dans Studio → Publication, générez/éditez le titre, la description/caption, les tags/hashtags et la mention IA par plateforme (copie en un clic ou export JSON) pour une publication **manuelle**. Pour la publication **automatique en un clic**, configurez d’abord **Réglages → Publication** (provider treg/Postiz/API directe, URL/endpoint, ID de compte/page/chaîne et clé/OAuth dans le keyring), puis cliquez **Publier** sur les plateformes choisies ; le job affiche progression, statut et erreurs.

## 4. Presets plateformes

| Plateforme | Format | Durée cible | Safe zones (UI / sous-titres) |
| --- | --- | --- | --- |
| TikTok | 9:16 1080×1920, 30 fps, H.264/AAC 48 kHz, 8 Mb/s | 30–90 s | top 120 / bottom 420 / left-right 60, marge sous-titres 220 |
| YouTube Shorts | idem | 30–90 s | top 140 / bottom 380, marge sous-titres 200 |
| Instagram Reels | idem | 30–90 s | top 140 / bottom 400, marge sous-titres 220 |
| Facebook Reels | idem | 30–90 s | top 120 / bottom 420, marge sous-titres 220 |

Les presets sont consultables et modifiables depuis **Réglages → Styles & plateformes** (les presets intégrés restent restaurés au démarrage).

## 5. Dépannage

- **Binaires manquants** : renseigner un chemin dans **Réglages → Diagnostic** (`ffmpeg_path` / `ffprobe_path`), ou variables `STORY_CREATOR_FFMPEG_PATH` / `STORY_CREATOR_FFPROBE_PATH`. En développement desktop, lancer `node scripts/fetch-ffmpeg.mjs` (sidecars dans `packages/desktop/binaries/`). En version web, installer ffmpeg/ffprobe sur le serveur.
- **Aucun encodeur H.264** : le diagnostic liste les encodeurs détectés (`libx264`, `libopenh264`, `h264_vaapi`, `h264_nvenc`, `h264_qsv`, `h264_videotoolbox`, `h264_amf`). Utiliser un build ffmpeg avec au moins un encodeur H.264.
- **Polices de sous-titres** : les polices sont détectées parmi celles installées sur le système (`fc-list` sous Linux) et validées pour éviter l'injection ASS. Installer une police française lisible (ex. DejaVu Sans) si la liste est vide.
- **Sous-titres hors cadre** : réduire taille/contour ou augmenter la marge verticale ; vérifier les safe zones du preset plateforme.
- **Erreurs fournisseur** : HTTP 401/403 = clé refusée ; 402 = crédit/quota épuisé ; 429 = limite de débit (retries automatiques avec backoff) ; 5xx = erreur serveur (retries). Les clés ne sont jamais affichées en clair dans l'interface ou les logs.
- **Rendu bloqué** : l'annulation arrête le processus ffmpeg (SIGTERM puis SIGKILL), supprime le MP4 partiel et marque le job `cancelled` ; consulter les logs du job.
- **TTS local indisponible** : vérifier l'accès réseau lors du premier téléchargement du modèle Kokoro dans `models/kokoro/` (SHA-256 vérifié) ou définir `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH` en développement. En cas d'échec, le rendu bascule sur le fournisseur cloud configuré.
- **QA filigrane** : la détection s'appuie sur les marqueurs de la revue visuelle, pas sur une analyse d'image automatique.
- **Desktop Linux / WebViewGTK** : vérifier les dépendances système (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, etc.) et relancer `dx serve --desktop --package desktop`. Le serveur de développement web écoute par défaut sur le port Dioxus (8080) ; en cas de port occupé, `dx serve --web --package web --port <port>`.

## 6. Licences des binaires et des voix

Voir [LICENSES.md](LICENSES.md). En résumé : l'application est sous licence MIT ; ffmpeg/ffprobe sont des binaires tiers GPL lancés en sidecars ; Kokoro-82M et `kokoro-micro` sont Apache-2.0, la voix `ff_siwis` est CC-BY 4.0 (SIWIS, attribution) et le modèle/les voix sont téléchargés à la demande ; aucune police de sous-titre n'est embarquée.

## 7. Modèle de données

- **SQLite** (`story-creator.db` dans le dossier app data : `~/.local/share/story-creator/` sur Linux, `STORY_CREATOR_DATA_DIR` pour surcharger) : `projects`, `episodes`, `scenes`, `lines`, `characters`, `locations`, `style_presets`, `voice_profiles`, `providers`, `platform_presets`, `animation_presets`, `assets`, `storyboard_shots`, `pronunciation_rules`, `jobs`, `job_logs`, `settings`, etc. Les migrations versionnées sont dans `packages/api/migrations/`.
- **Fichiers projet** (`projects/<id>/`) : `manifest.json` versionné (format `story-creator-project`, version 1), `media/img`, `media/audio`, `out/`, `cache/`. Les chemins du manifeste sont relatifs et portables ; l'export/import zip ne contient aucun secret.
- **Flux** : projet → épisodes/lignes → voix (audio + durées) → scénario/storyboard (shots/prompts) → images → bande son → sous-titres/animation → rendu/QA → exports plateformes. Détails complets dans [ARCHITECTURE.md](ARCHITECTURE.md) et le contrat API dans [API.md](API.md).
