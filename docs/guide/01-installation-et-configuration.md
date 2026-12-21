# 1. Installation et configuration

## 1.1 Prérequis

- Linux, Windows ou macOS (application desktop Dioxus 0.7.1) ou navigateur (version web servie par le serveur Axum du workspace).
- Pour l'installation depuis les paquets : télécharger l'artefact desktop publié dans la page GitHub Releases du dépôt `story-creator-dx` (AppImage/.deb/.rpm, installeur Windows, dmg macOS) — à produire une fois le portage et le workflow release en place.
- Pour le développement depuis les sources : Rust stable, Dioxus CLI `dx` ≥ 0.7, cible `wasm32-unknown-unknown` pour le web, et les dépendances système WebKitGTK pour le desktop Linux (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `patchelf`).

```bash
# Desktop (WebView native + serveur local)
dx serve --desktop --package desktop

# Web (wasm + serveur Axum)
dx serve --web --package web
# port par défaut : 8080 (dx serve --web --package web --port <port>)

# Build de distribution desktop
dx bundle --desktop --package desktop
```

Les sidecars `ffmpeg`/`ffprobe` (et Piper) sont embarqués côté desktop dans l'application installée : aucune installation système de ffmpeg n'est requise pour l'utilisateur final. En version web, ffmpeg/ffprobe/Piper sont fournis par le serveur.

## 1.1 bis. Connexion par défaut

Identifiants par défaut (desktop et web) : **`admin`** / **`story-creator`**. Ils sont stockés hachés et modifiables dans **Réglages → Compte**. Changez le mot de passe avant d’héberger l’application sur Dokploy.

## 1.2 Voix locale Piper (hors ligne, recommandée)

La voix off par défaut est **locale et gratuite** : Piper + voix françaises. Les modèles ne sont pas embarqués dans l'installeur ; ils sont téléchargés à la demande dans le dossier de données de l'application.

1. Installer le binaire `piper` officiel (paquet `piper-tts`, par exemple via `uv tool install piper-tts` ou le paquet de votre distribution) et s'assurer qu'il est exécutable :
   - soit dans le `PATH` (`piper --help` fonctionne),
   - soit son chemin est configuré via le réglage `piper_path` ou la variable d'environnement `STORY_CREATOR_PIPER_PATH`.
2. Ouvrir **Réglages → Voix**, section **Voix locales hors ligne (Piper)**.
3. Cliquer **Télécharger** sur la voix souhaitée :
   - **Siwis** (moyenne, recommandée) — ~60 Mo, CC-BY 4.0 ;
   - **MLS** (moyenne) — ~73 Mo, CC-BY 4.0 ;
   - **Gilles** (légère, rapide) — ~60 Mo, CC0.
4. Le téléchargement affiche sa progression, peut être annulé et **reprend après interruption**. Le fichier est vérifié par **SHA-256** avant d'être validé.
5. Un profil de voix locale est automatiquement proposé en premier dans l'assistant : « Narrateur local — Siwis (recommandée) », « Gilles » ou « MLS ». Le profil est associé au projet (choix par projet).

![Voix locales](screenshots/03-reglages-voix.png)

> Aucune clé API n'est nécessaire pour la voix locale. Incluez l'attribution CC-BY des voix SIWIS/MLS si vous redistribuez les audios générés (elle est aussi affichée dans Réglages → Voix et Licences).

## 1.3 Fournisseurs IA (texte, images, TTS cloud de secours)

Ouvrir **Réglages → Fournisseurs IA**.

1. Deux profils sont préconfigurés, avec **URL et modèles entièrement modifiables** dans Réglages (rien n’est figé ; réinitialisation possible) :
   - **FreeLLMAPI (priorité)** — URL par défaut `https://ia-freellmapi.applix.fr/v1` (modifiable, ex. `http://localhost:3001/v1`), modèle texte `auto` et modèles images/TTS éditables ;
   - **OpenRouter (secours)** — URL par défaut `https://openrouter.ai/api/v1`, modèles éditables.
2. Saisir la clé API de chaque fournisseur dans le champ **Clé API** puis cliquer **Enregistrer la clé**. Les clés sont stockées dans le **keyring du système d'exploitation** (Secret Service Linux, Keychain macOS, Credential Manager Windows), jamais dans SQLite, les manifests, les exports ZIP ou les logs.
3. Cliquer **Tester la connexion** pour vérifier la clé et lister les modèles disponibles (FreeLLMAPI et OpenRouter ont répondu 448 et 547 modèles lors de la validation).
4. Fallback développement uniquement : variables `STORY_CREATOR_API_KEY_FREELLMAPI` et `STORY_CREATOR_API_KEY_OPENROUTER` (ou `STORY_CREATOR_API_KEY_<ID_PROVIDER>`).
5. Un fournisseur **TTS local (Piper)** (`local-piper`) est intégré et prioritaire pour la voix, sans clé API. Les fournisseurs cloud restent utilisables en secours si Piper échoue ou si vous choisissez un profil cloud.

![Fournisseurs](screenshots/02-reglages-fournisseurs.png)

Les autres réglages utiles se trouvent sur la même page :

- **Styles narratifs et visuels** : presets intégrés (peinture africaine cinématographique, photoréaliste, estampe, aquarelle, animation 2D) éditables.
- **Diagnostic** : chemins ffmpeg/ffprobe, espace disque et permissions du dossier de données.
- **Tests d'échantillons** : tester chat, image 9:16 et TTS directement depuis les Réglages.
- **Notifications système** et **Mises à jour** (vérification manuelle uniquement, jamais au démarrage).
- **À propos et licences** : licence MIT de l'application et rappel des licences tierces.

## 1.4 Écrans de l'application

- **`/` — Accueil** : liste des projets, recherche, filtres actifs/archivés/tous, création (texte collé ou fichier `.txt`/`.md`), import/export ZIP, duplication, archivage, suppression.
- **`/wizard` — Assistant** : cadrage (plateforme, style, animation, voix, sous-titres, musique, estimations), puis scénario → storyboard → génération → rendu.
- **`/studio` — Studio** : atelier unique de production (texte source, bible, médias, scénario, voix + lexique de prononciation, storyboard/images, animations, sous-titres, bande son, rendu et file de jobs). L'ancienne route `/storyboard` a été retirée.
- **`/settings` — Réglages** : fournisseurs (URL/modèles/clés éditables), styles, voix, compte (identifiant/mot de passe), langue/thème, diagnostic, échantillons, système, notifications, mises à jour, licences.

## 1.5 Données, sauvegarde et export

- **Dossier de données** (crate `directories`, identifiant `story-creator`, surcharge `STORY_CREATOR_DATA_DIR`) :
  - Linux : `~/.local/share/story-creator/` ;
  - macOS : `~/Library/Application Support/story-creator/` ;
  - Windows : `%APPDATA%\story-creator\` ;
  - web : dossier configuré côté serveur.
- Il contient `story-creator.db` (SQLite), `projects/<id>/` (manifeste JSON + `media/`, `out/`, `cache/`), `models/piper/` (voix locales téléchargées) et les logs.
- **Export projet** : bouton **Exporter** sur l'accueil (archive `.zip` avec `manifest.json` et `media/`). En desktop, dialogue natif `rfd` ; en web, téléchargement HTTP. Les clés API ne sont jamais incluses. Le lexique de prononciation fait partie du manifeste et survit à l'export/import ZIP.
- **Sauvegarde** : dupliquer un projet depuis l'accueil ou exporter le ZIP avant une mise à jour majeure.

## 1.6 Licences et mises à jour

- L'application est publiée sous **MIT** (`LICENSE`). Les sidecars **ffmpeg/ffprobe** (builds GPL) et **Piper** (GPL-3.0-or-later + espeak-ng) sont des processus séparés ; les voix sont CC-BY 4.0 (Siwis, MLS) ou CC0 (Gilles). Voir [docs/LICENSES.md](../LICENSES.md).
- **Mise à jour manuelle** (desktop) : Réglages → Mises à jour → « Vérifier les mises à jour ». L'application n'interroge pas le serveur au démarrage et vérifie la signature avant installation. La version web est mise à jour en déployant le nouveau serveur.

![Licences](screenshots/04-reglages-licences.png)
