# 3. Lexique de prononciation

Le lexique de prononciation corrige les mots que le moteur TTS lit mal (noms propres, sigles, nombres, homographes) **sans modifier le texte des lignes ni les sous-titres**. C'est une couche appliquée uniquement au moment de la synthèse vocale.

## 3.1 Où le trouver

Dans **Studio**, ouvrir un projet et un épisode, puis la carte **Lexique de prononciation** (sous la carte Voix off de l'épisode).

![Lexique de prononciation](screenshots/10-studio-lexique.png)

## 3.2 Deux modes de correction

| Mode | Usage | Exemple | Moteurs |
| --- | --- | --- | --- |
| **Réécriture** (`orthographic`) | Remplacer le mot par son orthographe phonétique | `Makeda` → `Makéda` ; `Arwe` → `Arwé` ; `fils` → `fisse` | Kokoro local et TTS cloud |
| **Phonèmes IPA** (`ipa`) | Prononciation phonétique explicite, convertie en phonèmes Kokoro pour la synthèse locale | `Axoum` → `aksˈum` ; `Saba` → `sabˈa` | Kokoro local uniquement (injecté dans l'audio, texte et sous-titres inchangés) ; cloud : réécriture orthographique uniquement |

Les règles s'appliquent sur les **mots ou expressions entières**, sans tenir compte de la casse, en respectant la casse du mot d'origine dans la réécriture (`Makeda` → `Makéda`, `MAKEDA` → `MAKÉDA`).

Règles pré-remplies à la création d'un projet (bouton **Noms du conte** pour les ré-ajouter) : `Makeda → Makéda`, `Arwe → Arwé`, `Axoum → Aksoum`, `teff → tèf` (réécritures orthographiques adaptées à Kokoro). Supprimez ou adaptez celles qui ne concernent pas votre récit.

## 3.3 Ajouter et gérer des règles

1. Saisir **Mot ou expression** et **Prononciation**, choisir le **Mode**, puis cliquer **Ajouter la règle**.
2. Les règles existantes apparaissent en badges ; **supprimer** retire une règle, **Recharger** relit la liste.
3. **Noms du conte** ajoute les règles par défaut manquantes (sans écraser les vôtres).
4. **Importer JSON** / **Exporter JSON** échangent le lexique sous forme de tableau :

```json
[
  { "source": "Makeda", "replacement": "Makéda", "mode": "orthographic" },
  { "source": "Axoum", "replacement": "Aksoum", "mode": "orthographic" }
]
```

L'import ajoute ou met à jour les règles par source (sans supprimer les autres). Le lexique est stocké dans la table `pronunciation_rules` (SQLite dans `packages/api`), inclus dans `manifest.json` et conservé lors des exports/imports ZIP du projet.

## 3.4 Aperçu, prononciation et regénération ciblée

Sous **Aperçu par ligne**, chaque ligne de l'épisode propose :

- **Aperçu** : affiche le texte réécrit envoyé au TTS, les règles appliquées et les **candidats** détectés automatiquement (noms propres, nombres, sigles). Cliquer sur un candidat le recopie dans le champ source.
- **Prononcer** : synthétise un court aperçu audio de la ligne avec le lexique et la voix du projet (Kokoro local ou cloud).
- **Regénérer la ligne** : regénère uniquement cette ligne en forçant la mise à jour du cache, des timings et de l'asset audio.

## 3.5 Effet sur le cache et les sous-titres

- Le hash de ligne inclut le texte source **et** le texte transformé : ajouter une règle invalide automatiquement les lignes dont la synthèse change, sans toucher aux autres.
- Les lignes et les sous-titres ASS gardent toujours le texte original (`Makeda` reste `Makeda` à l'écran) tandis que le moteur vocal reçoit `Makéda` (réécriture orthographique).
- La trace est conservée dans les métadonnées de l'audio : `sourceText`, `synthesizedText`, `lexiconApplied`.

## 3.6 Limites

- Les règles **IPA** sont supportées par Kokoro local : elles sont converties en phonèmes Kokoro et injectées pour la synthèse audio uniquement (le cloud ignore le mode `ipa` et reçoit le texte réécrit) ; en cas de symbole IPA inconnu, repli sur le texte orthographique.
- Le lexique n'effectue pas de correction grammaticale ni de traduction ; il remplace des chaînes de texte selon des limites de mots.
- La détection de candidats est heuristique (mots capitalisés hors début de phrase, nombres, sigles) : une relecture reste nécessaire.
