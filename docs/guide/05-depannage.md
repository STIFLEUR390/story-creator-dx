# 5. Dépannage

| Symptôme | Cause probable | Solution |
| --- | --- | --- |
| « Binaire ffmpeg/ffprobe introuvable » | Sidecars absents en dev ou chemin invalide | En dev desktop, lancer `node scripts/fetch-ffmpeg.mjs` ; dans l'application installée, vérifier Réglages → Diagnostic et les chemins `ffmpeg_path` / `ffprobe_path` (ou variables `STORY_CREATOR_FFMPEG_PATH` / `STORY_CREATOR_FFPROBE_PATH`) ; en web, installer ffmpeg/ffprobe sur le serveur |
| Voix locale Kokoro échoue | Modèle/voix absent ou téléchargement interrompu | Vérifier l'accès réseau au premier appel ; les fichiers sont dans `models/kokoro/` (SHA-256 vérifié) ; surcharger en dev avec `STORY_CREATOR_KOKORO_MODEL_PATH` / `STORY_CREATOR_KOKORO_VOICES_PATH` |
| Téléchargement de voix bloqué ou interrompu | Coupure réseau | Cliquer **Annuler** puis relancer **Télécharger** : le fichier `.part` est repris et vérifié SHA-256 à la fin |
| « Clé API absente » / erreur keyring | Clé non saisie ou trousseau OS indisponible | Réglages → Fournisseurs → Enregistrer la clé, ou définir la variable d'environnement `STORY_CREATOR_API_KEY_<ID>` (développement) |
| Erreur HTTP 401/403 | Clé refusée ou scopes manquants | Tester la connexion dans Réglages → Fournisseurs et vérifier la clé/base URL |
| HTTP 402 / 429 / 5xx | Quota/crédit épuisé, limite de débit ou erreur fournisseur | L'application retente avec backoff pour 402/429/5xx ; vérifier le crédit du fournisseur ou basculer sur un autre profil |
| Rendu bloqué dans la file | Job long ou ffmpeg occupé | Ouvrir la file de jobs, consulter les logs, cliquer **Annuler** (arrêt ffmpeg et nettoyage du MP4 partiel) puis **Réessayer** |
| Avertissement « Durée X s hors cible 30–90 s » | Épisode plus court/long que la cible | Avertissement non bloquant ; allonger le texte ou augmenter le nombre de lignes, ou adapter le preset plateforme |
| Sous-titres illisibles / police manquante | Police système absente | Installer une police française lisible (ex. DejaVu Sans), vérifier les réglages de sous-titres dans Studio → Sous-titres (et les polices détectées) |
| « Database schema version X is newer than supported version Y » | Application ancienne ouverte sur une base migrée par une version plus récente | Utiliser la même version ou une version plus récente ; restaurer une sauvegarde antérieure si besoin |
| La page dev web est blanche / erreur wasm | Cible wasm absente ou port occupé | `rustup target add wasm32-unknown-unknown` ; relancer `dx serve --web --package web` ; si le port 8080 est occupé, utiliser `--port <port>` |
| Le desktop ne démarre pas sous Linux | Dépendances WebKitGTK manquantes | Installer `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev patchelf` puis relancer `dx serve --desktop --package desktop` |
