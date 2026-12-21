# TTS hors ligne : benchmark et choix du moteur (STO-36)

Date : 2026-12-15. Poste de mesure : Linux, CPU 4 cœurs, pas de GPU. Objectif : une voix française stable d'une vidéo à l'autre, gratuite, hors ligne, avec surcharge de prononciation fiable pour les noms propres du conte (Makeda, Arwé, Axoum, teff, Salomon, Saba), les nombres, sigles et homographes.

## Décision

**Moteur retenu : Piper en sidecar** (binaire `piper` officiel, processus séparé comme ffmpeg ; empaqueté côté desktop Dioxus, configuré côté serveur web) avec la voix **`fr_FR-siwis-medium`** (CC-BY 4.0, attribution obligatoire dans l'app). La voix `tom` (AGPLv3) est exclue du catalogue et `upmc` (CC BY-SA 4.0) n'est pas proposée par défaut pour éviter les obligations de partage à l'identique. La réécriture orthographique du lexique de prononciation (STO-45) est appliquée avant synthèse ; l'injection de phonèmes IPA `[[ ... ]]` est supportée par Piper et réservée aux cas que l'orthographe ne corrige pas.

Plan B si la contrainte GPL du sidecar devient bloquante pour une vente : `sherpa-onnx` (runtime Apache-2.0) avec Kokoro-82M (modèle Apache-2.0) et voix CC-BY, ou Piper compilé sans lier espeak-ng selon faisabilité. Le sidecar GPL-3.0 en processus séparé reste acceptable en distribution commerciale à condition de fournir licence, notices et code source du sidecar (voir `docs/LICENSES.md`).

## Tableau comparatif

| Critère | Piper `fr_FR-siwis-medium` (retenu) | Kokoro-82M `ff_siwis` | Supertonic 3 |
| --- | --- | --- | --- |
| Licence moteur | Piper 1.8.0 officiel (OHF-Voice/piper1-gpl) : GPL-3.0-or-later + espeak-ng GPL-3.0 (sidecar séparé) | Apache-2.0 | Code MIT, modèle OpenRAIL-M (pas OSI) ; dépôt archivé le 2026-09-09 |
| Licence voix FR | `siwis` CC-BY 4.0 (attributions dans l'app) ; `mls` CC-BY 4.0 ; `gilles` CC0 ; `upmc` CC BY-SA 4.0 ; `tom` AGPLv3 exclue | `ff_siwis` CC-BY 4.0 (SIWIS), une seule voix FR | non retenu |
| Taille modèle + voix | **60,3 Mio** ONNX + **6,2 Kio** JSON (mesuré localement) | 82 M paramètres ; non installé sur le poste, taille non mesurée | 99 M paramètres ; non testé |
| Vitesse (10 phrases, 4 cœurs) | **10,69 s** total brut, **11,31 s** avec réécritures (≈ 0,9–1,3 s/phrase CLI, chargement modèle inclus) ; audio produit 21,35 s / 21,67 s | non mesurée | non mesurée |
| RAM (max RSS) | **≈ 186 Mio** par processus CLI (mesuré `/usr/bin/time -v`) | non mesurée | non mesurée |
| Format de sortie | WAV PCM 16 bits, 22 050 Hz, mono | WAV | WAV |
| Qualité perçue | Correcte, un peu mécanique (medium, 22 kHz) ; suffisante pour un conte narré | Annoncée supérieure (grade B-) mais une seule voix FR | non évaluée |
| Surcharge de prononciation | **Validée** : réécriture orthographique (`Makeda`→`Makéda`) et phonèmes IPA `[[ ... ]]` (espeak-ng) | G2P misaki, français limité (fallback espeak-ng), pas de surcharge par mot documentée (issue hexgrad/kokoro #156 ouverte) | Peu de contrôle documenté |
| Intégration Rust / Dioxus | Binaire `piper` officiel en sidecar (même modèle que ffmpeg) ; `piper-rs` possible mais lie espeak-ng | `kokoro-onnx`/`sherpa-onnx` (Python/ONNX Runtime) | portage Rust, dépôt archivé |

## Méthode de correction de prononciation validée

Deux mécanismes sont disponibles dans Piper 1.8 (phonémiseur espeak-ng) :

1. **Réécriture orthographique** (retenue comme défaut du lexique, lisible et portable) : remplacer le mot dans le texte envoyé au moteur par sa forme phonétique française, le sous-titre gardant l'orthographe originale.
2. **Phonèmes IPA bruts** : bloc `[[ ... ]]` dans le texte envoyé à Piper, ex. `[[makedˈa]]` ou `[[aʁwˈe]]`. Le mode debug de Piper confirme la phonémisation brute (`phonemes=[['m','a','k','ˈ','e','d','a', ...]]`).

### 10 phrases pièges mesurées

Phonèmes obtenus via `espeak-ng -v fr -q --ipa` ; durée et temps Piper mesurés sur `fr_FR-siwis-medium`.

| # | Phrase originale | Correction appliquée | Phonèmes avant → après | Durée audio avant → après | Temps avant → après | Effet |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Makeda marche vers le fleuve. | Makéda marche vers le fleuve. | `makdˈa` → `makedˈa` | 1,99 s → 1,95 s | 1,26 s → 1,22 s | ✅ corrige « makda » en « makéda » |
| 2 | Arwe raconte l'histoire du royaume. | Arwé raconte l'histoire du royaume. | `aʁˈw` → `aʁwˈe` | 2,04 s → 2,04 s | 1,00 s → 1,34 s | ✅ corrige la finale |
| 3 | Axoum était une grande cité. | Aksoum était une grande cité. | `aksˈum` → `aksˈum` | 1,78 s → 1,81 s | 1,22 s → 1,22 s | déjà correct (orthographe conservée) |
| 4 | Le teff pousse sur les hautes terres. | Le tèf pousse sur les hautes terres. | `tˈɛf` → `tˈɛf` | 2,07 s → 2,08 s | 1,14 s → 0,94 s | déjà correct |
| 5 | Salomon et Saba sont dans le conte. | Salomon et Saba sont dans le conte. | `salomˈɔ̃` `sabˈa` → identique | 2,11 s → 2,10 s | 0,97 s → 0,89 s | déjà correct ; IPA `[[salomˈɔ̃]]` `[[sabˈa]]` disponible |
| 6 | En 1984, 250 personnes vivaient ici. | En mille neuf cent quatre-vingt-quatre, deux cent cinquante personnes vivaient ici. | `mil nœfsɑ̃ katʁəvɛ̃kˈatʁ` → `mˈil nˈœf sˈɑ̃ kˈatʁvˈɛ̃tkˈatʁ` | 4,00 s → 3,97 s | 1,16 s → 1,14 s | nombres déjà lus en lettres ; réécriture possible pour forcer la lecture |
| 7 | L'UNESCO protège le site. | L'Unesco protège le site. | `lynɛskˈo` → `lynɛskˈo` | 1,66 s → 1,64 s | 0,91 s → 0,95 s | sigle déjà lu « Unesco » |
| 8 | Il est à l'est du fleuve. | Il est à l'este du fleuve. | `il ɛt a lɛ` → `il ɛt a lˈɛst` | 1,44 s → 1,60 s | 0,98 s → 0,94 s | ✅ distingue « est » (verbe) de « est » (orient) |
| 9 | Il n'a plus faim et veut plus de teff. | Il n'a pu faim et veut plusse de teff. | `ply` `ply` → `pˈy` `plˈys` | 2,07 s → 2,08 s | 0,96 s → 1,27 s | ✅ distingue les deux « plus » |
| 10 | Tous les enfants lisent tous les livres. | Tousse les enfants lisent tous les livres. | `tu` `tu` → `tˈus` `tu` | 2,19 s → 2,40 s | 1,10 s → 1,40 s | ✅ distingue « tous » pronom et déterminant |

Total 10 phrases : **21,35 s** d'audio brut, **21,67 s** après réécritures ; **10,69 s** de synthèse brute, **11,31 s** après réécritures (moyenne ≈ 1,1 s/phrase, chargement du modèle inclus, sur 4 cœurs CPU). Les sous-titres et le texte des lignes conservent l'orthographe originale : seule la chaîne envoyée au moteur est réécrite.

## Ce qui reste à faire (tâches liées)

- STO-45 / DX-4 : lexique de prononciation par projet (règles, aperçu, import/export, invalidation du cache) et pré-remplissage des noms du conte.
- STO-37 / DX-4 : intégration du provider local Piper (sidecar), catalogue de voix FR téléchargeables dans Réglages → Voix, vérification sha256, mode hors ligne (portage Dioxus à faire).
- STO-46 : conformité licences pour une distribution commerciale (notices Piper/espeak-ng GPL, attribution CC-BY de `siwis`).
