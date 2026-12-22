# Licences et composants tiers

Date : 2026-12-21. Ce document est un inventaire technique, pas un avis juridique : vérifier les licences à jour auprès des sources avant toute distribution. Inventaire adapté au portage Dioxus 0.7.10 (le dépôt Tauri d'origine reste la référence pour les dépendances Astro/React/Tauri retirées au portage).

## Licence de l'application

Story Creator DX est distribué sous licence **MIT** (voir [`LICENSE`](../LICENSE), à copier depuis le dépôt d'origine si absent). Les composants tiers restent sous leurs licences respectives ; les obligations ci-dessous s'appliquent dès qu'un binaire est distribué.

## Décisions de conformité (STO-46)

- **Application** : MIT (open source).
- **Moteur TTS local** : [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (**Apache-2.0**) intégré directement via le crate Rust [`kokoro-micro`](https://crates.io/crates/kokoro-micro) 1.3.0 (**Apache-2.0**) et ONNX Runtime (`ort` / `ort-sys`, **MIT** ; le crate local `vendor/ort-sys` ne modifie que la feature TLS du build pour utiliser Rustls). Aucun binaire TTS GPL ni sidecar : plus d'obligation de fourniture de source binaire Piper/espeak-ng.
- **Voix française Kokoro** : `ff_siwis` (**CC-BY 4.0**, SIWIS, Université d'Édimbourg ; attribution obligatoire). Le modèle et les voix ne sont pas embarqués dans l'installeur : ils sont téléchargés à la demande dans `<app_data>/models/kokoro/` et vérifiés SHA-256 (`kokoro-v1.0.onnx` 325 532 387 o, `voices-v1.0.bin` 28 214 398 o).
- **Sidecars ffmpeg/ffprobe** : builds **GPL** (BtbN GPLv3 pour Linux/Windows, eugeneware/ffmpeg-static GPL pour macOS), processus séparés lancés avec des arguments contrôlés. Si distribués : joindre la licence GPLv3, l'offre de source amont et les notices ; alternative non-GPL possible via build `libopenh264` (BSD) ou licence commerciale H.264, et tenir compte des brevets H.264 selon la juridiction.
- **Voix cloud** : aucun modèle embarqué ; l'utilisateur configure ses fournisseurs (FreeLLMAPI, OpenRouter, OpenAI-compatible) et reste soumis à leurs conditions.
- **Autres moteurs TTS écartés** : Piper (GPL-3.0-or-later + espeak-ng) retiré ; Supertonic 3 (OpenRAIL-M, dépôt archivé) non embarqué.

### Attribution CC-BY 4.0 (voix SIWIS)

> Voix française SIWIS (Speech Interaction with Wikipedia and Siri), Université d'Édimbourg, licence Creative Commons Attribution 4.0 International (CC-BY 4.0), https://datashare.is.ed.ac.uk/handle/10283/2353 — utilisée via le modèle Kokoro-82M et la voix `ff_siwis`.

## Inventaire des composants distribués

### Binaires / sidecars

| Composant | Source | Licence |
| --- | --- | --- |
| `ffmpeg`/`ffprobe` Linux/Windows | BtbN/FFmpeg-Builds `ffmpeg-n9.1-latest-*-gpl-9.1` | GPLv3 (inclut libx264/libx265 GPL) |
| `ffmpeg`/`ffprobe` macOS | eugeneware/ffmpeg-static b6.1.1 | GPL (build statique, libx264) |

### Modèles et voix téléchargés à la demande

| Modèle | Licence | Taille | URL / SHA-256 (voir `packages/api/src/kokoro.rs` et `packages/api/src/local_tts.rs`) |
| --- | --- | --- | --- |
| `kokoro-v1.0.onnx` (Kokoro-82M) | Apache-2.0 | 325 532 387 o | GitHub `thewh1teagle/kokoro-onnx` `model-files-v1.0`, SHA-256 `7d5df8ec…3636a6c5` |
| `voices-v1.0.bin` (dont `ff_siwis`) | CC-BY 4.0 (voix SIWIS) | 28 214 398 o | GitHub `thewh1teagle/kokoro-onnx` `model-files-v1.0`, SHA-256 `bca610b8…9f29f1fbf7d` |

### Dépendances Rust directes (cible `packages/*/Cargo.toml`)

| Crate | Licence |
| --- | --- |
| dioxus, dioxus-desktop, dioxus-web, dioxus-server, axum | MIT OR Apache-2.0 |
| dioxus-cli (outil de développement, non embarqué) | MIT OR Apache-2.0 |
| rfd, notify-rust, single-instance, directories, tracing, fs2 | MIT / Apache-2.0 |
| serde, serde_json, tokio, uuid, zip, rusqlite, log, futures, chrono, base64, sha2, reqwest, keyring, genai, tempfile (dev) | MIT / Apache-2.0 (rusqlite, tokio, zip : MIT) |
| kokoro-micro, ort, ort-sys (patch TLS Rustls local), onnxruntime | Apache-2.0 / MIT (ONNX Runtime MIT) |
| web-sys / wasm-bindgen (crate web) | Apache-2.0 OR MIT |

### Frontend et dépendances JS

Aucune dépendance JavaScript d'exécution n'est prévue dans le portage : l'UI est en Rust (`rsx!`), le CSS est embarqué via `asset!`. Les dépendances Astro/React/Tailwind/TypeScript du projet Tauri d'origine ne sont plus distribuées. Les polices système (ex. DejaVu Sans) restent utilisées pour les sous-titres ASS ; une police d'interface éventuelle devra être documentée (OFL-1.1 si embarquée).

Les notices complètes de toutes les dépendances transitives peuvent être générées avant release avec `cargo license` / `cargo about` (Rust). Une page **Réglages → Licences** dans l'application rappelle ces licences et attributions.

### Polices

Les sous-titres ASS référencent les polices système (ex. DejaVu Sans). L'application n'embarque aucune police de sous-titre ; l'utilisateur reste responsable des polices qu'il utilise dans ses rendus.
