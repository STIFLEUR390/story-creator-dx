# Cahier des charges fonctionnel — Story Creator

Statut : portage Dioxus 0.7.10 du cahier des charges validé pour la Phase 0 (MVP local-first, usage personnel, français prioritaire).

## 1. Vision et périmètre

Story Creator DX est une application multi-plateformes Rust (Dioxus 0.7.10 fullstack : desktop et web, mobile en réserve) qui transforme un récit ou un conte en une série d'épisodes vidéo courts au format vertical 9:16, prêts à publier sur TikTok, YouTube Shorts, Instagram Reels et Facebook Reels.

- **Local-first** : les projets, médias et l'état de l'application vivent sur la machine de l'utilisateur. Aucun compte, aucun cloud, aucune télémétrie obligatoire.
- **Autonome** : en desktop, l'application embarque ffmpeg/ffprobe et le moteur Kokoro intégré (sans sidecar) ; l'utilisateur ne doit pas installer de dépendances système pour produire une vidéo. En version web, ces binaires sont fournis par le serveur.
- **Fournisseurs IA configurables** : TTS local hors ligne prioritaire pour la voix off (Kokoro-82M + voix `ff_siwis` téléchargés au premier usage, lexique de prononciation en DX-4), fournisseurs distants OpenAI-compatibles (FreeLLMAPI, OpenRouter) pour texte/images et TTS de secours. **Toutes les URL d'API et tous les modèles par défaut sont modifiables dans les Réglages** (aucune valeur figée dans le code ; seeds initiaux réinitialisables). Les clés API restent dans le keyring du système d'exploitation.
- **Langue** : interface et voix off en français au MVP ; le modèle de données prévoit une langue par projet.
- **Usage personnel** : pas de multi-utilisateur, pas de synchronisation, priorité à la qualité de rendu et à la simplicité du parcours.

Hors périmètre MVP : édition collaborative, entraînement de modèles, moteur de rendu distribué. La **publication manuelle assistée** (métadonnées prêtes à copier) et la **publication automatique optionnelle en un clic** vers les réseaux configurés sont dans le périmètre (la publication automatique nécessite des comptes/API configurés dans Réglages).

## 1 bis. Accès et authentification

- L'application (desktop et web) est protégée par un login et un mot de passe.
- Compte par défaut au premier lancement : identifiant `admin`, mot de passe `story-creator` (stockés hachés, Argon2id).
- L'utilisateur peut modifier son identifiant et son mot de passe dans **Réglages → Compte** (mot de passe actuel requis) ; ces valeurs ne sont pas figées dans le code.
- La version web hébergée (Dokploy) utilise la même authentification, avec session sécurisée et changement obligatoire recommandé du mot de passe par défaut.

## 2. Utilisateurs et principes UX

Utilisateur cible : créateur de contenu seul, à l'aise avec un outil desktop (ou une instance web auto-hébergée), qui veut produire plusieurs épisodes cohérents à partir d'un texte long sans manipuler ffmpeg.

Principes :

1. **Assistant guidé par étapes** : Projet → Cadrage → Scénario → Voix off / Images → Revue → Rendu / Export.
2. **Tout est modifiable** : le texte du scénario, les prompts, les images, les lignes et les réglages restent éditables avant le rendu.
3. **Rien n'est perdu** : sauvegarde automatique à chaque action, reprise après crash ou fermeture de l'application, jobs interrompus relancés ou réessayables.
4. **Les opérations longues sont visibles** : progression, journal, annulation et nouvelle tentative sans geler l'interface.
5. **Erreurs compréhensibles** : chaque erreur indique l'étape concernée, la cause probable et l'action corrective (ex. chemin ffmpeg manquant, clé API absente, quota fournisseur).
6. **Accessibilité** : navigation clavier, libellés explicites, contrastes suffisants, respect de `prefers-reduced-motion`, zones de statut annoncées (`aria-live`) pour les jobs et les erreurs.

## 3. Parcours fonctionnels

### 3.1 Gestion des projets

- Liste de tous les projets (nom, date de modification, nombre d'épisodes, statut du dernier rendu).
- Actions : créer un projet vide, créer depuis un texte/collé, ouvrir, renommer, dupliquer (métadonnées + médias), supprimer avec confirmation, importer un projet depuis une archive zip, exporter un projet en archive zip.
- Réouverture de l'application : l'état complet des projets (métadonnées, médias, jobs) est restauré depuis la base SQLite locale et le dossier du projet.

### 3.2 Création depuis un texte ou un conte

1. L'utilisateur colle un texte long (conte, nouvelle, script) ou saisit un résumé.
2. Il choisit la langue (français par défaut), le style narratif/visuel, le nombre d'épisodes cible ou laisse l'application découper selon la durée.
3. L'application crée le projet et lance la génération du découpage en épisodes/parties (via LLM configuré). Règle : si la durée totale estimée dépasse la durée maximale d'une vidéo (90 s par défaut), le récit est découpé en **plusieurs parties** (ex. « Le Corbeau et le Renard » ⇒ 2 parties / 2 vidéos), sans troncature ; l'utilisateur peut imposer le nombre de parties.

### 3.3 Cadrage plateforme / style / durée / voix / sous-titres / musique

Écran de cadrage — réglages enregistrés par projet :

- **Plateforme** : TikTok, YouTube Shorts, Instagram Reels, Facebook Reels. Chaque preset fixe le format (1080×1920, 9:16), la cadence (25/30 fps), la durée cible (30–90 s), les safe zones et les métadonnées de publication (titre, description, hashtags).
- **Style** : preset narratif et visuel (phrase de style fixe, suffixe anti-anachronisme/filigrane) + description de la bible projet (personnages, lieux, époque, palette, ton).
- **Durée** : durée cible par épisode (55–90 s par défaut) et durée totale indicative.
- **Voix** : profil de voix (fournisseur, modèle, voix française, instructions, paramètres), prévisualisation d'une ligne.
- **Fournisseurs** : URL de base et modèles texte/image/TTS éditables, clés masquées dans le keyring, profils ajoutables/supprimables, valeurs par défaut réinitialisables.
- **Sous-titres** : activation, style (police, taille, contour, position dans la safe zone), découpage par ligne.
- **Musique / bande son** : nappe synthétique générée, musique importée ou silence, volume voix/musique.

Validation avant poursuite : les réglages minimaux (plateforme, style, voix) sont présents ; sinon message clair et lien direct vers Réglages.

### 3.4 Génération scénario + storyboard

- Découpage du récit en épisodes/parties de 55–90 s (jamais un seul épisode si l'histoire dépasse la durée cible ; couverture complète du texte vérifiée), puis en scènes et lignes de narration courtes (~100 mots/min, 15–21 phrases par épisode), au présent, dans un style oral, sans trahir l'histoire.
- Calcul du nombre d'images par épisode à partir de la durée audio réelle (`ceil(durée / 3.6)`), répartition par scène, génération d'un prompt par image (style fixe + description concrète + composition verticale centrée + consignes « sans texte, sans signature, sans objets modernes »).
- Mapping scène → image → durée affiché sous forme de storyboard.

### 3.5 Revue et édition

- Édition manuelle des lignes (texte, ordre, ajout, suppression) et des scènes (description, prompt, ordre).
- Régénération ciblée : une ligne de texte, un prompt, une image ; choix du focus de recadrage 9:16 par image.
- Revue visuelle par planches contact : validation, rejet, régénération des images rejetées.
- Toute modification est sauvegardée automatiquement et se reflète dans le manifeste et le rendu.

### 3.6 Rendu et export multi-plateformes

- Génération de la voix off ligne par ligne avec cache par hash (texte + voix + paramètres), durée exacte mesurée avec ffprobe, reprise après crash sans tout regénérer.
- Sous-titres ASS générés depuis les timings réels, avec safe zones par plateforme.
- Montage ffmpeg : 1080×1920, H.264 + AAC 48 kHz, faststart, animations (mouvements/transitions) et mixage voix/musique.
- QA automatique du rendu : durée, résolution, pistes audio/vidéo, sous-titres, échantillon visuel.
- Export d'une vidéo par épisode/partie et par plateforme, avec métadonnées de publication proposées (titre, description/caption, tags/hashtags, mention IA) éditables et copiables, export JSON. L'export du projet en zip reste disponible séparément pour la sauvegarde.
- **Publication réseaux sociaux** : manuelle (copier/coller métadonnées + MP4) ou automatique en un clic depuis Studio via un compte/provider configuré dans Réglages (treg MCP, Postiz ou API officielles TikTok/YouTube/Instagram/Facebook ; URLs/endpoints, IDs et clés modifiables, secrets keyring), avec job de publication, statut et retry.

## 4. Mode local-first et modèle de données

- Base SQLite locale dans le dossier de données applicatif (`story-creator.db`), migrations versionnées.
- Médias stockés en fichiers dans `projects/<projectId>/` : `manifest.json`, `media/img`, `media/audio`, `out`, `cache`.
- Les chemins stockés sont relatifs au dossier projet pour rester portables entre machines et systèmes d'exploitation.
- Le manifeste JSON versionné contient les métadonnées du projet ; l'export zip embarque le manifeste et les médias, jamais les clés API ni le cache.
- Les configurations fournisseurs ne contiennent pas de secrets : les clés sont stockées dans le keyring OS et peuvent être surchargées par variables d'environnement en développement.

## 5. Gestion des jobs longs et des erreurs

Types de jobs : génération de texte/scénario, génération d'images, synthèse vocale, rendu vidéo.

Chaque job expose : identifiant, type, projet/épisode, état (`queued`, `running`, `done`, `error`, `cancelled`), progression 0–100, journal horodaté, résultat ou message d'erreur.

- Exécution en arrière-plan avec concurrence limitée : l'interface Dioxus reste réactive pendant plusieurs rendus/générations (état rafraîchi par ressources/signaux).
- Annulation coopérative ; état `cancelled` visible.
- Nouvelle tentative (`retry`) pour les jobs en erreur ou annulés.
- Persistance en base : au redémarrage, les jobs en attente sont relancés et les jobs en cours sont remis en file.
- Suivi UI : mise à jour du job et nouveaux logs lus au fil de l'eau (polling `use_resource` ou SSE Axum).
- Erreurs : messages en français, code d'erreur stable (`VALIDATION_ERROR`, `NOT_FOUND`, `CONFLICT`, `INTERNAL_ERROR`), pas de perte de données.

## 6. Critique d'acceptation (Phase 0 / portage)

- Un nouveau développeur comprend les flux projet → scénario → voix/images → montage → rendu en lisant `docs/ARCHITECTURE.md`.
- Le schéma SQL initial couvre les entités listées et s'applique sur une base vierge.
- Le présent document décrit tous les parcours, les décisions local-first, la langue, l'accessibilité et la gestion des jobs/erreurs.
- Le portage Dioxus conserve les mêmes parcours fonctionnels ; l'UI et l'API sont en Rust (`packages/ui` + server functions `packages/api`).
