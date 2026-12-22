# Audit sécurité et robustesse — Story Creator DX

Date : 2026-12-21. Périmètre : portage Dioxus 0.7.1 (workspace `packages/{ui,api,web,desktop,mobile}`), workflows CI/release à venir, dépendances Rust. Objectif : reprendre les garanties du projet Tauri `story-creator` (clés API, SSRF, path traversal, archives, processus ffmpeg, fichiers temporaires) et couvrir les nouveaux risques propres à Dioxus fullstack (surface HTTP des server functions, mode web).

> **État** : backend DX-1→DX-5 et UI DX-6 portés ; l'audit ci-dessous décrit le modèle de sécurité **cible** à maintenir pendant le portage et les points de vigilance restant à implémenter dans `packages/desktop` et `packages/web` (auth DX-11, uploads/DX-8, desktop DX-7).

## 1. Vérifications automatisées (cible)

- `cargo audit --workspace` : **0 vulnérabilité connue** attendue (les dépendances sont portées depuis le projet Tauri : `zip` 9.9.0, etc.) ; suivre les avertissements « unmaintained » transitoires (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`).
- Suite Rust : tests par module (migrations, stockage/export/import, jobs/annulation effective, binaires, providers/fallback/genai, presets/prompts, TTS cloud et Kokoro local (téléchargement SHA-256, synthèse WAV), lexique, téléchargement/reprise/hash des voix, images, bible, scénario, storyboard, voix off, bibliothèque, lots d'images, mixage audio, revue, plateformes/animations, ASS/safe zones, golden render + 4 plateformes 1080×1920 + QA étendue + aperçu, sécurité/SSRF/traversal, archivage/overview), dont `api::security::tests*`.
- CI : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`, `cargo test --workspace --locked`, `dx check --web --package web`, `dx check --desktop --package desktop`, build desktop.

## 2. Constats et correctifs repris du projet Tauri

| Sévérité | Finding | Statut |
| --- | --- | --- |
| Critique (RUSTSEC-2026-0369) | `zip` 2.6.1 : permissions Unix appliquées à travers des symlinks hors du dossier de destination | **Corrigé** dans la référence : `zip` 9.9.0 ; à conserver au portage |
| Élevée (RUSTSEC-2026-0367) | `zip` 2.6.1 : conservation des bits SUID/SGID à l'extraction | **Corrigé** : `zip` 9.9.0 |
| Élevée (RUSTSEC-2026-0429) | `zip` 2.6.1 : `extract()` avorte sur symlink avec taille déclarée énorme | **Corrigé** : `zip` 9.9.0 ; extraction manuelle des seules entrées `media/` |
| Élevée (RUSTSEC-2026-0368) | `zip` 2.6.1 : `extract()` crée des symlinks hors destination | **Corrigé** : `zip` 9.9.0 + extraction manuelle sans symlinks |
| Moyenne (RUSTSEC-2026-0545 / 2026-0548) | `zip` 2.6.1 : AES sans vérification du tag, noms locaux divergents | **Corrigé** : `zip` 9.9.0 ; archives projet lues en deflate sans AES |
| Élevée | Sidecars macOS du script de téléchargement ffmpeg cassés (HTTP 410 / hôte disparu) | **Corrigé** dans la référence : builds `eugeneware/ffmpeg-static` b6.1.1 |
| Faible | Test de binaires dépendant du PATH système | **Corrigé** : chemin PATH injectable dans `binaries.rs` |

## 3. Contrôles à maintenir (pas de finding high/critical)

- **Authentification (desktop + web)** : compte par défaut `admin` / `story-creator` seedé avec mot de passe haché en Argon2id (jamais en clair), comparaison à temps constant, limitation des tentatives, session HttpOnly/SameSite + jeton CSRF côté web, invalidation de session à la modification des identifiants, changement dans Réglages → Compte. Le mot de passe par défaut doit être changé avant toute exposition publique ; documenter clairement ce risque dans le README/guide.
- **Server functions = frontière de confiance** : chaque `#[post]`/`#[get]`/`#[server]` valide ses arguments (identifiants, chemins, tailles, enums sur liste blanche) et retourne une erreur `{ code, message }` sans secret. Aucune fonction interne n'est exposée sans validation. Désactiver/limiter les server functions de debug en production ; le DebugPanel n'est compilé qu'en `debug_assertions`.
- **Desktop** : le serveur fullstack embarqué écoute uniquement sur la boucle locale (`127.0.0.1`) et n'est pas joignable depuis le réseau ; la WebView charge l'origine locale. Pas d'ouverture de ports.
- **Web (Dokploy)** : l'application Axum sert une CSP stricte (`default-src 'self'`, `connect-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`), limite la taille des uploads (corps HTTP), vérifie l'origine (CSRF), impose l'authentification par session et ne sert que l'application. Le déploiement Dokploy est géré via le MCP `dokploy-applix` (domaine HTTPS, volume persistant, secrets hors dépôt). **Avant exposition publique** : changer le mot de passe par défaut, activer HTTPS, limitation de débit et sauvegardes ; le modèle reste mono-utilisateur local-first (pas d'isolation multi-comptes).
- **Clés API / secrets** : stockage keyring OS (`secrets.rs`, service `story-creator`), aucune clé dans SQLite, manifests, exports ou logs ; fallback variables d'environnement documenté pour le développement uniquement ; redaction des champs sensibles (`apiKey`, `password`, `secret`, `token`, `authorization`) dans `api_client`/DebugPanel ; les server functions provider ne renvoient que `hasApiKey`/`apiKeySource`.
- **Navigation / liens externes** : validation centralisée `security::validate_external_url`, schémas limités à `http(s)`, `mailto`, `tel`, identifiants refusés ; côté desktop, navigation de la WebView verrouillée hors origine locale ; côté web, liens cibles rendus avec `rel="noopener noreferrer"` et ouverture contrôlée.
- **SSRF / réseau** : `validate_outbound_url` (http(s), identifiants refusés, IP privées/boucle locale/link-local/CGNAT/ULA/multicast/documentation bloquées, hôtes `.local`/`.internal`/`.home.arpa` refusés, HTTP limité à loopback), `validate_url_resolution` (rejet des noms résolvant vers une IP privée), redirections limitées à 3 sauts de même origine (`ai_http.rs`), téléchargement du modèle Kokoro limité aux URLs GitHub fixes avec vérification SHA-256 (redirections HTTPS plafonnées), téléchargements d'images distants HTTPS uniquement, data URI images limitées à 8 Mo, réponses binaires plafonnées.
- **Chemins / archives** : `validate_id_component`, `validate_relative_path` (pas de `..`, pas d'absolu, pas d'antislash, racines `media`/`out`), containment canonique anti-symlink, lecture plafonnée ; import zip borné (10 000 entrées, 5 Mo manifeste, 200 Mo/fichier, 500 Mo décompressé), liens symboliques refusés, seules les entrées `media/` sont écrites, chemins d'assets revalidés, rollback en cas d'échec. En web, les archives uploadées suivent les mêmes limites dans un fichier temporaire isolé.
- **Processus / ffmpeg** : `Command::new` avec arguments séparés (jamais de shell), chemins binaires validés (fichier régulier exécutable), styles d'animation/sous-titres filtrés sur listes blanches, polices et couleurs ASS assainies contre l'injection de lignes de style. En desktop, sidecars embarqués ; en web, binaires configurés par l'administrateur du serveur.
- **Fichiers temporaires / écritures** : écritures atomiques (`.tmp` + rename) pour manifeste, cache images et médias ; nettoyage des fichiers orphelins ; archives de téléchargement ffmpeg nettoyées dans un `finally`.
- **Gestion d'erreurs** : `ApiError { code, message }` sérialisé, statuts HTTP cohérents (`AsStatusCode`), retries/backoff bornés sur 402/429/5xx et timeouts, corps d'erreur tronqué, aucun secret dans les messages.

## 4. Dépendance alpha `genai` et veille dépendances

- **Décision** : rester épinglé sur `genai = "=0.8.0-alpha.2"` (dernière version publiée, aucune stable). Fonctionnalités utilisées : `Client`, `ChatRequest`/`ChatOptions`, `ChatResponseFormat`/`JsonSpec`, `AdapterKind::OpenAI`, `ServiceTargetResolver`/`ServiceTarget`/`ModelIden`/`AuthData`/`Endpoint`. Tout est isolé dans `providers.rs` (`execute_genai_chat`) et `script.rs`.
- **Plan de sortie** : si la crate casse ou qu'une faille est publiée, remplacer l'appel isolé par `reqwest` direct (chat completions + JSON schema) sans toucher au reste du pipeline.
- **Veille** : workflow hebdomadaire (`cargo audit`, `dx`/Cargo updates) à porter dans `.github/workflows/deps.yml`.

## 5. Risques résiduels acceptés

- **Rebinding DNS** : la résolution est contrôlée avant la requête mais `reqwest` résout à nouveau au moment de la connexion ; fenêtre résiduelle difficile à éliminer sans résolveur personnalisé. Accepté pour une application locale mono-utilisateur.
- **Annulation de rendu** : le processus ffmpeg est surveillé toutes les 50 ms, arrêté (SIGTERM puis SIGKILL après 800 ms sur Unix), le fichier de sortie partiel est supprimé et le job passe `cancelled`.
- **QA filigrane** : détection basée sur les marqueurs de revue visuelle, pas de vision par ordinateur.
- **Mode web** : l'authentification login/mot de passe par défaut (`admin` / `story-creator`) est requise sur desktop et web ; changer ce mot de passe dans Réglages → Compte avant toute exposition sur Dokploy. L'isolation multi-utilisateur n'est pas implémentée (mono-utilisateur).
- **Fallback clés par variables d'environnement** : pratique de développement ; en production, utiliser le keyring OS.

## 6. Commandes de vérification

```bash
cargo audit --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked
CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked -j 1
dx check --web --package web
dx check --desktop --package desktop
```
