# 2. Exemple complet : « Le Corbeau et le Renard »

Cet exemple reprend la fable de Jean de La Fontaine, exécutée de bout en bout dans l'application desktop d'origine **v0.2.0** : import du texte, assistant, voix locale Kokoro, storyboard, images, sous-titres, rendu et QA. Les parcours sont conservés à l'identique dans le portage Dioxus 0.7.10 ; les captures d'écran proviennent encore de ce projet Tauri réel et seront actualisées après le portage de l'UI.

## 2.1 Texte utilisé

```text
Maître Corbeau, sur un arbre perché, tenait en son bec un fromage.
Maître Renard, par l'odeur alléché, lui tint à peu près ce langage :
« Hé ! bonjour, Monsieur du Corbeau. Que vous êtes joli ! que vous me semblez beau !
Sans mentir, si votre ramage se rapporte à votre plumage, vous êtes le Phénix des hôtes de ces bois. »
À ces mots le Corbeau ne se sent pas de joie ; et pour montrer sa belle voix, il ouvre un large bec, laisse tomber sa proie.
Le Renard s'en saisit, et dit : « Mon bon Monsieur, apprenez que tout flatteur vit aux dépens de celui qui l'écoute : cette leçon vaut bien un fromage, sans doute. »
Le Corbeau, honteux et confus, jura, mais un peu tard, qu'on ne l'y prendrait plus.
```

## 2.2 Créer le projet avec l'assistant

1. Ouvrir **`/wizard`** (bouton **Assistant de création** sur l'accueil).
2. Renseigner le **Nom du projet** (`Le Corbeau et le Renard`) et coller le **Texte source**.
3. Choisir la plateforme cible (Facebook Reels par défaut dans le projet d'exemple ; TikTok, YouTube Shorts et Instagram Reels sont aussi disponibles), le style, l'animation, la voix (`Narrateur local — Siwis`) et les sous-titres.
4. Cliquer **Créer le projet et continuer**. L'application crée le projet, enregistre le texte source et attribue le profil de voix local au projet.

![Assistant — cadrage](screenshots/05-assistant-cadrage.png)

Dans l'assistant, chaque génération lourde (LLM, voix, images, rendu) demande une confirmation et affiche une estimation de temps/coût. Le coût de la voix locale est de **0 €** ; le texte et les images utilisent le fournisseur IA sélectionné.

## 2.3 Découper le récit en scènes et lignes (Studio)

Ouvrir le projet (**Ouvrir** sur l'accueil), puis dans **Studio** descendre jusqu'à **Scénario et édition manuelle** et cliquer **Découper le récit**.

Résultat obtenu sur cet exemple :

- **2 parties / 2 vidéos** : « Partie 1 » et « Partie 2 » (l’ancienne version produisait par erreur un seul épisode « Le Flatteur rusé » ; la règle corrigée découpe toute histoire dépassant la durée cible d’une vidéo, ici ~160 mots ≈ 96 s > 90 s) ;
- **3 scènes** réparties sur les deux parties : « Le Fromage de Corbeau », « L'Odeur Tentante », « Les Louanges du Renard » ;
- **9 lignes** de narration au total (environ 100 mots/min, durées estimées puis réelles après synthèse), réparties sans troncature de l’histoire.

Toutes les lignes, scènes, durées et locuteurs restent éditables et réordonnables. La bible de projet (personnages, lieux, ton, époque, palette) enrichit les prompts.

> **À vérifier systématiquement** : le LLM peut introduire de petites incohérences narratives. Sur cet exemple il a écrit « le loup » et « le félin » au lieu du renard dans deux lignes ; corrigez ces lignes dans l'éditeur avant de générer voix et images.

![Studio](screenshots/06-studio.png)

![Scénario](screenshots/07-studio-scenario.png)

## 2.4 Générer la voix off locale

Dans la carte **Voix off de l'épisode** (section Storyboard par épisode), cliquer **Générer la voix off**.

- 9 lignes générées avec **Kokoro-82M / ff_siwis** (exemple v0.2.0 d’origine : Piper), 0 échec ;
- durée totale de narration : **31,7 s** ;
- fichiers canoniques `media/audio/01-01.wav` … `01-09.wav` ;
- timings sous-titres calculés et affichés ligne par ligne ;
- cache par hash : une deuxième génération ne régénère que les lignes modifiées.

![Voix off](screenshots/09-studio-voix.png)

## 2.5 Lexique de prononciation (optionnel)

La carte **Lexique de prononciation** permet de corriger la prononciation sans toucher aux sous-titres (voir [03-lexique-prononciation.md](03-lexique-prononciation.md)). Des règles par défaut sont pré-remplies pour les noms du conte Makeda (`Makeda → Makéda`, `Arwe → Arwé`, etc.) ; adaptez-les à votre récit (noms propres, sigles, nombres, homographes) ou ajoutez vos règles.

Sur les lignes de cet épisode, le bouton **Aperçu** montre le texte transformé envoyé au moteur (par exemple `Axoum → [[aksˈum]]`), **Prononcer** synthétise un aperçu audio, et **Regénérer la ligne** met à jour uniquement la ligne concernée.

![Lexique](screenshots/10-studio-lexique.png)

## 2.6 Générer le storyboard et les images

Dans **Storyboard et prompts d'images** :

1. Cliquer **Générer le storyboard** : le nombre de plans est calculé à partir de la durée audio réelle (`ceil(durée / 3,6 s)`) — **9 plans** pour 31,7 s.
2. Cliquer **Images manquantes** (ou **Tout regénérer**). Les images sont produites par lots de 3 avec cache, reprise et fallback fournisseur. Résultat : **9 images générées, 0 échec**, enregistrées en PNG canonique `media/img/01-01.png` … `01-09.png`.
3. Chaque plan affiche sa vignette, la narration/sous-titres correspondants, la description, le prompt éditable, le focus de recadrage 9:16 et les contrôles de revue visuelle (À relire / Validée / Rejetée, marqueurs hors-sujet, doublon, filigrane, basse qualité).

![Storyboard](screenshots/08-studio-storyboard.png)

## 2.7 Sous-titres, bande son et rendu

1. **Sous-titres ASS** : cliquez **Générer le .ass** dans la section Sous-titres. Le fichier est écrit dans `out/01-<plateforme>.ass` avec le style du projet, les safe zones et les templates d'animation.
2. **Bande son** (optionnelle) : mode **Voix seule** (sans musique) par défaut dans cet exemple ; vous pouvez activer une **nappe synthétique** ou importer une musique locale avec boucler/ducking et loudnorm cible -16 LUFS, puis **Prévisualiser** ou **Mixer l'épisode**.
3. **Rendu et export plateformes** : sélectionnez les variantes (TikTok, YouTube Shorts, Instagram Reels, Facebook Reels) et cliquez **Lancer le rendu**. Le job apparaît dans la file avec progression, logs, annulation et reprise.

Résultat du rendu de l'exemple :

| Variante | Durée | Format | QA |
| --- | --- | --- | --- |
| Facebook Reels | 31,7 s | 1080×1920, 30 fps, H.264/AAC, faststart | OK — 0 erreur, 0 avertissement |
| Instagram Reels | 31,7 s | idem | OK |
| TikTok | 31,7 s | idem | OK |
| YouTube Shorts | 31,7 s | idem | OK |

La QA automatique vérifie dimensions, fps, codecs, faststart, durée cible, loudness/silence et extrait des images clés (`out/qa/`). La durée cible des presets est de 30–90 s ; les épisodes plus courts produisent un simple avertissement, pas une erreur bloquante.

**Publication** : dans **Studio → Publication**, chaque partie/plateforme propose un titre, une description/caption, des tags/hashtags et une mention IA éditables (copie manuelle + export JSON), et peut être publiée en un clic vers les réseaux configurés dans **Réglages → Publication** (treg/Postiz/APIs directes).

![Rendu](screenshots/11-studio-rendu.png)

## 2.8 Fichiers produits et vérification

Dans le dossier de données de l'application (`~/.local/share/story-creator/projects/<project-id>/` sur Linux, ou `STORY_CREATOR_DATA_DIR/projects/<project-id>/`) :

```text
media/audio/01-01.wav … 01-09.wav          voix off ligne par ligne
media/img/01-01.png … 01-09.png            images canoniques du storyboard
out/01-tiktok.mp4                          variantes vidéo
out/01-instagram-reels.mp4
out/01-youtube-shorts.mp4
out/01-facebook-reels.mp4
out/01-tiktok.ass                          sous-titres ASS par plateforme
out/01-tiktok.metadata.json                métadonnées de publication
out/01-mix.wav                             mix audio de l'épisode
out/qa/                                    images clés extraites par la QA
```

Vérification ligne de commande (remplacer `<project-id>`) :

```bash
ffprobe -v error -show_entries format=duration:stream=width,height,codec_name,r_frame_rate \
  -of default=nw=1 "$HOME/.local/share/story-creator/projects/<project-id>/out/01-tiktok.mp4"
```

Pour un nouvel épisode, créez un nouveau projet avec **Nouveau projet** ou l'assistant ; le projet d'exemple reste disponible dans l'application pour comparaison.

## 2.9 Ce que l'exemple démontre

- Le parcours complet **texte → scénario → voix locale → storyboard → images → sous-titres → rendu multi-plateformes → QA** fonctionne dans l'application desktop, sans intervention CLI.
- Le TTS local Kokoro-82M (`ff_siwis`) permet une voix française stable **sans clé API et hors ligne** une fois le modèle téléchargé.
- Les 4 variantes sont rendues et validées automatiquement (31,7 s chacune, au-dessus de la cible minimale de 30 s).
- Une relecture humaine du scénario reste nécessaire : le LLM a introduit deux incohérences de personnages sur cet exemple.
