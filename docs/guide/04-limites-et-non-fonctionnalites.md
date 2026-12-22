# 4. Éléments à prendre en compte et limites

## 4.1 Ce que l'application fait

- Gestion multi-projets locale, assistant de création, découpage LLM en épisodes/scènes/lignes, édition manuelle, bible de projet.
- Voix off ligne par ligne : **Kokoro-82M local hors ligne intégré** (voix `ff_siwis`, modèle/voix téléchargés au premier usage avec SHA-256) et/ou TTS cloud compatible OpenAI ; cache par hash, reprise, timings exacts ffprobe.
- Lexique de prononciation par projet (réécriture orthographique / IPA, aperçu, regénération ciblée, import/export JSON).
- Storyboard `ceil(durée/3,6 s)` avec prompts, génération d'images par lots de 3 (cache/retries/fallback), revue visuelle et bibliothèque média.
- Bande son : voix seule, nappe synthétique ou musique importée (boucle, ducking, loudnorm -16 LUFS).
- Sous-titres ASS (styles, safe zones, templates), animations/transitions, rendu H.264/AAC 1080×1920 30 fps faststart pour TikTok, YouTube Shorts, Instagram Reels et Facebook Reels.
- QA automatique : ffprobe (dimensions, fps, codecs, bitrate, faststart, durée), frames clés, plans noirs, images figées, silences, safe zones, marqueurs de revue.
- Export/import ZIP des projets, sauvegarde locale, clés API dans le keyring OS.
- Authentification login/mot de passe (défaut `admin` / `story-creator`, modifiable dans Réglages → Compte) sur desktop et web.
- URL d’API et modèles par défaut entièrement éditables dans Réglages → Fournisseurs IA (aucune valeur figée).

## 4.2 Ce que l'application ne fait pas

- **Pas de publication automatique sur les réseaux sociaux** : aucun envoi vers TikTok, YouTube, Instagram ou Facebook. Les vidéos sont rendues et exportées localement (MP4 + métadonnées JSON) ; la publication reste manuelle. Aucun compte social n'est connecté dans l'application.
- **Pas de connexion treg / intégration agent dans l'application** : le MCP treg ou un service tiers n'est pas appelé par l'application.
- **Pas de reconnaissance vocale (STT/Whisper)** : les timings et sous-titres viennent des durées des lignes TTS, pas d'un alignement automatique sur un audio existant.
- **Pas de doublage/voix cloning** ni de génération de musique par IA ; uniquement Kokoro/TTS et nappe/musique importée.
- **Pas de multi-utilisateur, cloud sync ni édition collaborative** : desktop et web auto-hébergé restent mono-utilisateur (un login/mot de passe protège l'accès, mais pas d'isolation multi-comptes). La version web partage le même code Rust (Dioxus fullstack + Axum) ; le mobile (`packages/mobile`) est réservé pour plus tard.
- **Pas de vérification automatique des mises à jour au démarrage** : vérification manuelle dans Réglages → Mises à jour uniquement.
- **Pas de détection automatique de filigrane** : la QA s'appuie sur les marqueurs de la revue visuelle, pas sur une analyse d'image avancée.
- **Pas de traduction/localisation complète** : interface et presets en français ; le champ langue existe par projet mais les prompts/plateformes sont orientés français.
- **Pas d'éditeur vidéo libre** (timeline, coupes manuelles, effets personnalisés) : le montage est piloté par le storyboard, les presets d'animation et xfade.
- **Pas de restauration de base après passage à une version majeure** : une version plus ancienne ne peut pas ouvrir une base SQLite créée/migrée par une version plus récente.

## 4.3 Éléments à prendre en compte

### Coûts et fournisseurs IA
- Le TTS local et le rendu sont gratuits ; le texte (découpage/regénération) et les images utilisent les fournisseurs configurés et peuvent consommer des crédits/quota (FreeLLMAPI, OpenRouter, etc.).
- Les clés sont dans le keyring OS ; le fallback par variables d'environnement est réservé au développement. Ne partagez jamais vos clés dans un projet ou un ZIP.
- Sans réseau, le TTS local et le rendu fonctionnent si la voix est déjà téléchargée ; le découpage LLM et la génération d'images nécessitent un fournisseur accessible.

### Voix locale Kokoro
- Kokoro est intégré directement (aucun binaire ni sidecar `piper` à installer). Au premier appel, l'application télécharge ~310 Mo de modèle Kokoro-82M et ~27 Mo de voix dans `models/kokoro/` (SHA-256 vérifié) ; une connexion est donc requise la première fois. Ensuite la synthèse fonctionne hors ligne. Le téléchargement affiche sa progression réelle (octets/total, fichier courant), peut être annulé et reprend ensuite depuis le fichier `.part`.
- La voix française fournie est `ff_siwis` (CC-BY 4.0, SIWIS). Les voix cloud OpenAI-compatibles restent configurables en secours.
- Le lexique de prononciation par projet est porté : réécritures orthographiques et règles `ipa` converties en phonèmes Kokoro injectés pour la synthèse locale uniquement (texte original conservé pour les sous-titres).

### Rendu et QA
- Les presets plateformes visent 30–90 s ; un épisode de moins de 30 s rend quand même mais génère un avertissement de durée.
- Les sous-titres ASS utilisent des polices système (ex. DejaVu Sans) : installez une police lisible et vérifiez le rendu sur votre machine.
- Le rendu est réalisé avec les sidecars ffmpeg/ffprobe GPL fournis ; la redistribution de builds GPL implique des obligations de licence/source (voir docs/LICENSES.md) et l'usage H.264 peut dépendre de brevets selon le pays.
- L'annulation d'un job de rendu arrête le processus ffmpeg et supprime le fichier partiel ; les autres jobs (images, voix) restent coopératifs.

### Qualité du contenu
- Le LLM peut introduire des incohérences (personnages, détails) : dans l'exemple « Le Corbeau et le Renard », il a écrit « le loup » et « le félin » au lieu du renard. **Relisez le scénario** avant de générer voix et images.
- Les images générées par IA peuvent contenir du texte/artefacts ou manquer de cohérence entre plans ; utilisez la revue visuelle (valider/rejeter, marqueurs, remplacer par un média local) et le focus de recadrage.
- Les prompts et styles sont configurables dans la bible de projet et Réglages → Styles.
- La détection de candidats du lexique est heuristique ; relisez les règles avant de publier.

### Données, compatibilité et sauvegarde
- Données dans `~/.local/share/story-creator/` sur Linux (chemins équivalents macOS/Windows, surcharge `STORY_CREATOR_DATA_DIR` ; dossier configurable côté serveur web). Sauvegardez via Exporter ZIP ou en copiant ce dossier.
- **Ne pas rétrograder** l'application après qu'une nouvelle version a migré la base (une version ancienne ne peut pas ouvrir une base créée/migrée par une version plus récente).
- Les caches et les modèles téléchargés ne sont pas dans le ZIP d'export ; ils peuvent être régénérés/retéléchargés.
- L'export ZIP contient `manifest.json` (dont le lexique) et `media/` ; il ne contient ni clés API ni cache.
