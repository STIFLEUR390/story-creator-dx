# Audit sécurité et robustesse — Story Creator DX

Date : 2026-12-22. Périmètre : portage Dioxus 0.7.10 (workspace `packages/{ui,api,web,desktop,mobile}`), workflows CI/release/deps en place, dépendances Rust. Objectif : reprendre les garanties du projet Tauri `story-creator` (clés API, SSRF, path traversal, archives, processus ffmpeg, fichiers temporaires) et couvrir les nouveaux risques propres à Dioxus fullstack (surface HTTP des server functions, mode web).

> **État** : backend DX-1→DX-5, UI DX-6, desktop natif DX-7 et cible web DX-8 (transferts, en-têtes de sécurité, conteneur, déploiement Dokploy) portés. L'authentification et les sessions web restent à implémenter en **DX-11** : tant qu'elles manquent, l'instance web ne doit pas être exposée publiquement sans protection du reverse proxy.

## 1. Vérifications automatisées (cible)

- `cargo audit` (workflow hebdomadaire `.github/workflows/deps.yml`) exécuté le 2026-12-22 avec `cargo-audit 0.23.0` : 7 vulnérabilités signalées, toutes sur `zip` 6.0.0, plus 3 avertissements `unsound` (`glib`, `lru`, `rand`) et des avertissements « unmaintained » (`chrono`, `zbus_names`, `zvariant`, `zvariant_derive`). Aucun correctif applicable sans casser des dépendances amont ; les avis concernés sont ignorés explicitement (voir §4 bis) et restent visibles dans le log CI.
- Suite Rust : tests par module (migrations, stockage/export/import, jobs/annulation effective, binaires, providers/fallback/genai, presets/prompts, TTS cloud et Kokoro local (téléchargement SHA-256, synthèse WAV), lexique, téléchargement/reprise/hash des voix, images, bible, scénario, storyboard, voix off, bibliothèque, lots d'images, mixage audio, revue, plateformes/animations, ASS/safe zones, golden render + 4 plateformes 1080×1920 + QA étendue + aperçu, sécurité/SSRF/traversal, archivage/overview), dont `api::security::tests*`.
- CI `.github/workflows/ci.yml` : `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `dx build --web --package web` ; release desktop sur tag (`deb` + `rpm`, sidecars ffmpeg/ffprobe, signature minisign optionnelle) ; veille dépendances hebdomadaire.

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

- **Authentification (desktop + web)** : à implémenter en DX-11 (compte seedé `admin` / `story-creator`, hachage Argon2id, comparaison à temps constant, limitation des tentatives, session HttpOnly/SameSite + jeton CSRF côté web, invalidation à la modification, Réglages → Compte). En attendant : ne pas exposer l'instance publiquement (protéger par basic auth du reverse proxy ou réseau privé).
- **Server functions = frontière de confiance** : chaque `#[post]`/`#[get]`/`#[server]` valide ses arguments (identifiants, chemins, tailles, enums sur liste blanche) et retourne une erreur `{ code, message }` sans secret. Aucune fonction interne n'est exposée sans validation. Désactiver/limiter les server functions de debug en production ; le DebugPanel n'est compilé qu'en `debug_assertions`.
- **Desktop** : le client compile `api/server` et exécute les server functions en processus (pas de serveur HTTP local exposé, pas d'ouverture de ports) ; la WebView charge une origine interne `dioxus://index.html/` et les liens externes validés passent par `open`.
- **Web (Dokploy)** : l'application Axum sert une CSP (`default-src 'self'`, `connect-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `form-action 'self'`, `frame-ancestors 'none'`) plus `nosniff`, `X-Frame-Options: DENY`, `Referrer-Policy`, HSTS, `Permissions-Policy`, COOP/CORP ; corps HTTP plafonné à 96 Mo (transferts web ≤ 64 Mo) ; les POST dont l'`Origin` ne correspond pas au `Host` sont rejetés. **Compromis assumé** : `script-src` contient `'unsafe-inline'` (scripts d'hydratation SSR injectés par Dioxus), `'unsafe-eval'`/`'wasm-unsafe-eval'` (interpréteur wasm). Aucune couche CORS n'est ajoutée (same-origin uniquement). Déploiement Dokploy : https://story-creator.applix.fr, volume persistant `/data`. **Avant exposition publique** : DX-11 (auth/session/CSRF), limitation de débit et sauvegardes ; mono-utilisateur, pas d'isolation multi-comptes.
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
- **Veille** : workflow hebdomadaire `.github/workflows/deps.yml` (`cargo audit` + `cargo update --dry-run` informatif) ; CI sur chaque push/PR.

## 4 bis. Avis RustSec acceptés (2026-12-22)

| Avis | Crate | Dépendance source | Justification |
| --- | --- | --- | --- |
| RUSTSEC-2026-0368 / 0547 / 0429 / 0369 / 0367 / 0545 / 0548 | `zip` 6.0.0 | `ndarray-npy` ← `kokoro-micro` (vendorisé) | NPZ utilisé pour lire `voices-v1.0.bin` (URL GitHub fixe, SHA-256 vérifié) et écrire des archives locales ; aucun `extract()` d'archive non fiable. À corriger en mettant à jour `ndarray-npy`/`zip` quand l'amont le permettra. |
| RUSTSEC-2024-0429 | `glib` 0.18.5 | WebKitGTK/GTK via Dioxus desktop | Unsoundness de l'itérateur `VariantStrIter`, non utilisé directement ; correction via une mise à jour de la pile webkit2gtk/wry. |
| RUSTSEC-2026-0253 | `lru` 0.16.4 | `dioxus-server` | Use-after-free potentiel seulement si `LruCache::pop()` panique ; pas d'usage exposé. À corriger avec une version de Dioxus qui relève `lru`. |

La commande `cargo audit` du workflow `deps.yml` ignore ces identifiants (avec commentaire) : toute **nouvelle** alerte fait échouer la CI. Les avertissements « unmaintained » ne sont pas bloquants.

## 5. Risques résiduels acceptés

- **Rebinding DNS** : la résolution est contrôlée avant la requête mais `reqwest` résout à nouveau au moment de la connexion ; fenêtre résiduelle difficile à éliminer sans résolveur personnalisé. Accepté pour une application locale mono-utilisateur.
- **Annulation de rendu** : le processus ffmpeg est surveillé toutes les 50 ms, arrêté (SIGTERM puis SIGKILL après 800 ms sur Unix), le fichier de sortie partiel est supprimé et le job passe `cancelled`.
- **QA filigrane** : détection basée sur les marqueurs de revue visuelle, pas de vision par ordinateur.
- **Mode web** : l'authentification n'est pas encore implémentée (DX-11) ; l'instance https://story-creator.applix.fr ne doit pas rester exposée publiquement sans protection du reverse proxy. L'isolation multi-utilisateur n'est pas prévue (mono-utilisateur).
- **Fallback clés par variables d'environnement** : pratique de développement ; en production, utiliser le keyring OS.

## 6. Commandes de vérification

```bash
cargo audit
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace -j 1
dx build --web --package web
dx build --desktop --package desktop
```
