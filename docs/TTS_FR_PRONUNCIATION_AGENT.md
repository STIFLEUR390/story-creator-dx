# Knowledge Base: French Pronunciation & Text Normalization for TTS Agents

> **Story Creator DX — base de connaissances de l'agent LLM de prétraitement phonétique.**
> État au 2026-12-22 : le TTS local Kokoro-82M est intégré (`packages/api/src/kokoro.rs`, voix `ff_siwis`) et l'agent LLM de réécriture est implémenté dans `packages/api/src/phonetic.rs` (`pronunciation_rewrite_text` ; options `usePhoneticLlm`, `phoneticProviderId`, `phoneticModel`, `phoneticInstructions` dans `voice_generate_episode`). Le lexique déterministe reste prioritaire, les sorties sont validées et un repli lexique s'applique en cas d'échec LLM. Les règles `ipa` du lexique sont converties vers l'alphabet phonétique Kokoro et injectées directement dans le moteur local (`synthesize_phonemes_with_options`) : le texte des lignes et des sous-titres reste inchangé. Lire les sections 6.1 à 6.7 pour le contrat, les garde-fous et les sources.

This document is designed for **AI pre-processing agents** (LLMs) tasked with rewriting or normalizing French text before sending it to a **Text-to-Speech (TTS)** engine. Because most TTS models do not natively read IPA (International Phonetic Alphabet) or fail on French prosody, liaisons, and silent letters, use these rules to adapt input text orthographically so the TTS produces natural, accurate French speech.

---

## 1. Core Architecture: French Rhythm & Prosody Control

### 1.1 Syllabic Equality & Final Stress
- **Rule**: French syllables have roughly equal duration and intensity, except the **last pronounced syllable of a rhythmic group**, which is slightly longer.
- **TTS Hint**: Avoid inserting unnecessary commas or periods inside logical noun/verb phrases (rhythmic groups), as they break syllabic continuity and introduce unnatural pauses.
  - *Good*: `Un cinéma multiplex ouvrira bientôt à dix minutes de chez moi.`
  - *Bad*: `Un cinéma, multiplex, ouvrira, bientôt, à dix minutes, de chez moi.`

### 1.2 Disambiguating Meaning with Pauses (Demarcative Function)
- **Rule**: Use light punctuation (commas or slashes converted to brief pauses) to separate ambiguous rhythmic groups when meaning changes.
  - *Example*: `Un marchand de draps, anglais.` (The merchant is English) vs `Un marchand, de draps anglais.` (The sheets are English).

### 1.3 Intonation Triggers
- **Declarative**: Ends with `.` (falling pitch).
- **Questions without interrogative words**: Must end with `?` (rising pitch). Example: `C'est difficile ?`
- **Commands / Exclamations**: End with `!` for sharp rising/falling contours.

---

## 2. Rewriting Rules for Silent Letters & E-Caduc (`/ə/`)

### 2.1 Silent Final Consonants & `-ent` Verb Endings
- Never expand or force pronunciation of silent plural verb endings `-ent` (`ils arrivent` -> sounds like `il zariv`).
- **Common Exception Overrides (Phonetic Spelling for TTS)**:
  - `Monsieur` -> rewrite as `Meusieu` if the TTS mispronounces the `on`.
  - `neuf heures` -> rewrite as `neu-vheures` (voiced liaison `/v/`).
  - `vingt heures` -> rewrite as `vin-theures` (liaison `/t/`).

### 2.2 Managing the Unstable `e` (`/ə/` - E-caduc)
To make conversational TTS sound natural (standard/casual style), apply the **Three-Consonant Rule**:
1. **Drop `e`** after a **single pronounced consonant**: `C (e) C`
   - *Formal*: `Nous reviendrons`, `Je me dépêche`, `Samedi`.
   - *Casual/TTS rewrite*: `Nous r'viendrons` (or keep standard if TTS handles it), `J'me dépêche`, `Sam'di`.
2. **Keep `e`** after **two or more pronounced consonants**: `C C e C`
   - *Example*: `D'autres idées`, `Ils reviennent le vingt-cinq`.
3. **Never drop `e`** at the end of an imperative/stressed position:
   - *Example*: `Fais-le avec soin !`, `Parce que !`

---

## 3. Continuity: Enchaînement & Liaisons

When TTS engines skip mandatory liaisons or add forbidden liaisons, rewrite the text explicitly using hyphenation or phonetic spelling (only for problematic words).

### 3.1 Mandatory Liaisons (Force if TTS misses them)
Apply between:
- **Compound nouns / fixed expressions**: `Les États-Unis` (`Les z'États-z'Unis`), `De plus en plus`.
- **Determiner/Adjective + Noun**: `Des idées` (`Dé z'idées`), `Un ancien ordinateur` (`Un n'ancien n'ordinateur`).
- **Monosyllabic Adverb + Adjective**: `Très intéressant` (`Trè z'intéressant`).
- **Pronoun + Verb**: `Ils ont un enfant` (`Il z'ont un n'enfant`), `On accepte` (`On n'accepte`).
- **Verb + Inverted Pronoun**: `Prends-en !` (`Pren z'en !`), `Vas-y !` (`Va z'y !`).

### 3.2 Forbidden Liaisons (Prevent if TTS over-applies them)
Insert a slight space/break if your TTS erroneously links these:
- After `et`, `selon`, `sinon`: `Mon frère et / une amie` (never `é-tune`).
- After plural/accented nouns across groups: `Un dossier / incomplet`.
- Before **aspirated `h`** or numerals `un`, `une`, `onze`:
  - `Les Halles` (no `/z/`), `Un héros` (no `/n/`), `En haut` (no `/n/`).

### 3.3 Mandatory Consonant Enchaînement
A word ending in a pronounced consonant attaches smoothly to the next word starting with a vowel:
- `La terre est sèche` -> syllabified orally as `la-tè-rè-sèch`.
- `Il sert un café` -> `il-sè-run-ca-fé`.

---

## 4. Style Adaptation Matrix (For Persona-Based TTS)

| Feature | Soutenu (Formal / News) | Courant (Standard AI) | Familier (Casual / Chat) |
| :--- | :--- | :--- | :--- |
| **Optional Liaisons** | Pronounced (`Je suis z'étudiant`) | Mostly dropped (`Je sui étudiant`) | Dropped |
| **`e` caduc / Ellisions** | Preserved (`Je ne sais pas`) | Natural drops (`Je n'sais pas`) | Aggressive drops (`Chais pas`, `T'as raison`, `I' font`) |
| **Truncated Words** | Avoid (`publicité`, `restaurant`, `anniversaire`) | Standard | Use naturally (`pub`, `resto`, `anniv`, `p'tit déj`, `coloc`) |

---

## 5. Vowel & Consonant Pitfalls (Quick Normalization Guide)

When a TTS engine confuses French minimal pairs, add explicit context or respelling:
- **`/i/` vs `/y/`** (`prix` / `pu`, `vie` / `vue`, `lit` / `lu`): Ensure French diacritics (`u` vs `i`) are intact.
- **`/u/` vs `/y/`** (`roue` / `rue`, `doux` / `du`): Distinguish `ou` cleanly from `u`.
- **Nasal Vowels** (`/ɑ̃/` *blanc*, `/ɔ̃/` *blond*, `/ɛ̃/` *brin*, `/œ̃/` *brun*): Never allow TTS models to pronounce a hard trailing `n` or `m` before a consonant or pause (e.g., *plan*, *long*, *cinq*).
- **Foreign Loanwords**: French stresses the final syllable even on English/foreign loans (*football*, *handball*, *karaoké*, *weekend*). Do not wrap them in English SSML tags unless you specifically want a foreign accent.

---

## 6. Story Creator DX — intégration prévue (contrat pour l'agent LLM)

Ces règles s'ajoutent au contenu ci-dessus et priment en cas de conflit.

### 6.1 Rôle exact de l'agent LLM

L'agent LLM n'est **pas** le moteur TTS et ne produit **pas** d'IPA à envoyer à Kokoro. Son rôle implémenté (`phonetic.rs`) est de transformer le **texte d'une ligne de narration** en une **orthographe française simplifiée pour la synthèse**, de façon fidèle au sens :

```
texte original de la ligne (affiché dans les sous-titres, jamais modifié)
        │
        ▼
1. règles déterministes du lexique de prononciation du projet (prioritaires)
2. agent LLM phonétique (normalisation nombres/sigles/ponctuation/liaisons choisies)
3. validation (sens, longueur, sortie texte brut uniquement)
        ▼
texte réécrit envoyé à Kokoro (`ff_siwis`, synthèse WAV 24 kHz)
```

- Le texte original reste la source de vérité pour les sous-titres ASS, le storyboard et l'export.
- Le texte réécrit est stocké à côté (`sourceText`, `synthesizedText`, règles appliquées) et **entre dans le hash de cache TTS** : toute modification invalide uniquement les lignes concernées.
- Le lexique de prononciation du projet doit rester **autoritaire** : l'agent reçoit les règles applicables et ne doit jamais contredire une réécriture explicite de l'utilisateur ; en cas de doute, appliquer le lexique après la normalisation LLM ou refuser de modifier le terme.
- Aucun secret, aucune clé API, aucune URL interne ne doit être inclus dans les prompts ou les journaux.

### 6.2 Contraintes propres à Kokoro-82M / `ff_siwis`

- **Une seule voix française** : `ff_siwis` (féminine, Apache-2.0 modèle + voix CC-BY 4.0 SIWIS ; données d'entraînement < 11 h, qualité cible B-). La langue est choisie par le préfixe de voix (`ff_` → français) ; ne pas demander une autre voix française ni un autre accent.
- **Texte français brut, pas de SSML** : pour le texte normal, le moteur intégré (`kokoro-micro`, règles G2P romanes) attend du **texte français brut** ; ne jamais envoyer de balises `<break>`, `<prosody>`, etc. Les règles `ipa` du lexique projet ne sont pas envoyées telles quelles : le backend les convertit en alphabet phonétique Kokoro (validation des symboles, `g→ɡ`, `r→ʁ`) et appelle la synthèse directe sur phonèmes pour la partie concernée ; le reste de la ligne passe par le G2P français. Si un symbole IPA est inconnu, la ligne se replie sur le texte orthographique.
- **Pas de dictionnaire de prononciation modifiable par l'agent** : Kokoro-micro utilise des règles (nasales, consonnes muettes, liaisons de base, nombres écrits en lettres). Les noms propres, sigles, nombres en chiffres et mots étrangers doivent donc être **réécrits en orthographe phonétique française** par l'agent ou le lexique du projet.
- **Nombres en chiffres non fiables** : les chiffres arabes, dates, heures, pourcentages, montants et unités doivent être écrits en toutes lettres avant synthèse (voir 6.3).
- **Longueur** : le modèle est faible sur les énoncés très courts (< ~10–20 tokens) et « s'emballe » sur les énoncés très longs (> ~400 tokens). Privilégier des phrases de longueur moyenne, sans supprimer ni ajouter de contenu ; ne pas fusionner plusieurs lignes.
- **Ponctuation significative** : la virgule, le point, les deux-points, les points de suspension et les guillemets sont des tokens de pause pour Kokoro. Ne pas ajouter de virgules décoratives à l'intérieur d'un groupe rythmique ; ne pas supprimer une ponctuation nécessaire au sens.

### 6.3 Normalisation linguistique à faire par l'agent (avant Kokoro)

L'agent doit transformer uniquement ce qui est nécessaire à la prononciation, sans reformuler le style :

| Catégorie | Exemple source | Réécriture attendue |
| --- | --- | --- |
| Nombres cardinaux | `1984`, `250`, `21`, `80`, `100`, `200` | `mille neuf cent quatre-vingt-quatre`, `deux cent cinquante`, `vingt et un`, `quatre-vingts`, `cent`, `deux cents` |
| Années / dates | `en 1984`, `le 21 mai 2026` | `en mille neuf cent quatre-vingt-quatre`, `le vingt et un mai deux mille vingt-six` |
| Ordinaux | `1er`, `2e`, `XXIe` | `premier`, `deuxième`, `vingt et unième` |
| Décimaux / unités | `1,5 kg`, `10 %`, `20 €`, `9h30` | `un virgule cinq kilogrammes`, `dix pour cent`, `vingt euros`, `neuf heures trente` |
| Sigles | `UNESCO`, `SNCF`, `SDF` | selon l'usage : `Unesco` (mot), `S N C F` (épellation si nécessaire), `S D F` |
| Abréviations | `M.`, `Mme`, `Dr`, `av.` | `Monsieur`, `Madame`, `Docteur`, `avenue` |
| Noms du conte | `Makeda`, `Arwe`, `Axoum`, `Saba`, `teff` | `Makéda`, `Arwé`, `Aksoum`, `Saba`, `tèf` (sauf réécriture déjà fixée par le lexique) |

> Règle d'or : ne jamais traduire, résumer, ajouter d'information ni changer le registre. Seule l'orthographe nécessaire à la prononciation change.

### 6.4 Homographes et cas pièges à traiter par l'agent

Le G2P de Kokoro-micro ne connaît pas le contexte sémantique ; l'agent doit réécrire l'homographe si nécessaire, avec parcimonie :

| Graphie | Sens / prononciation | Réécriture de secours (si Kokoro se trompe) |
| --- | --- | --- |
| `est` | verbe être /ɛ/ vs orient /ɛst/ | `est` reste pour le verbe ; pour l'orient, `este` ou reformulation `à l'est` → `à l'este` |
| `plus` | comparatif/négation /ply/ vs « davantage » /plys/ | pour le sens « davantage », `plusse` (dernier recours, à valider à l'écoute) |
| `tous` | pronom /tus/ vs déterminant /tu/ | pour le pronom, `tousse` (dernier recours) |
| `fils` | /fis/ (jamais /fil/) | pas de réécriture sauf erreur constatée : `fisse` en dernier recours |
| `os` | singulier /ɔs/ vs pluriel /o/ | `osse` / `o` si nécessaire |
| `six`, `dix`, `vingt` | consonne finale variable selon le mot suivant | laisser à Kokoro (géré par ses règles) ou expliciter |
| `monsieur` | /məsjø/ irrégulier | `Meussieu` en dernier recours |
| `neuf heures`, `vingt heures` | liaison /v/, /t/ | `neuve heures`, `vingt-teures` en dernier recours, seulement si la liaison manque |

Les réécritures « dernier recours » ne doivent jamais être appliquées systématiquement : elles dégradent l'écrit et peuvent créer des erreurs. Toujours vérifier à l'écoute et ne conserver dans le lexique projet que les corrections réellement utiles.

### 6.5 Format d'échange de l'agent (implémenté dans `phonetic.rs`)

L'appel LLM prévu doit être **structuré** (sortie JSON stricte, température basse) :

```json
{
  "language": "fr",
  "style": "narration",
  "sourceText": "En 1984, Makeda avait 25 ans.",
  "lexicon": [
    { "source": "Makeda", "replacement": "Makéda" },
    { "source": "teff", "replacement": "tèf" }
  ],
  "context": { "projectId": "…", "tone": "conte oral" }
}
```

Sortie attendue :

```json
{
  "synthesizedText": "En mille neuf cent quatre-vingt-quatre, Makéda avait vingt-cinq ans.",
  "appliedRules": ["Makeda → Makéda", "1984 → mille neuf cent quatre-vingt-quatre", "25 → vingt-cinq"],
  "warnings": []
}
```

Contraintes de validation appliquées côté backend (`phonetic.rs`) :

- sortie **texte brut français uniquement**, sans markdown, emoji, SSML, IPA ni commentaire ;
- pas de nouvelle information, pas de suppression de sens ; ratio de longueur borné (par exemple ≤ 1,8× la source après normalisation, hors chiffres développés) ;
- si l'agent échoue ou dépasse les bornes : **repli sur le texte source + lexique déterministe uniquement**, puis signaler l'avertissement ;
- journaliser `appliedRules` et le fournisseur LLM utilisé (sans clé API) pour audit ;
- appliquer le lexique du projet comme contrainte dure (les entrées du lexique ne doivent pas être contredites par l'agent).

### 6.6 Points de vigilance sur le document d'origine

- Les réécritures phonétiques proposées en section 2.1 et 5 (`Meusieu`, `neu-vheures`, `vin-theures`, `plusse`, `tousse`, etc.) sont des **derniers recours de contournement**, pas des règles générales à appliquer à tout le texte : Kokoro-82M est entraîné sur de l'orthographe française standard et les règles G2P de Kokoro-micro gèrent déjà les nasales, les consonnes finales muettes, une partie des liaisons et les nombres écrits en lettres. Ne réécrire que les cas où la synthèse se trompe réellement.
- Les règles de liaisons facultatives/obligatoires/interdites varient selon le registre, la région et le locuteur ; pour un conte oral en français standard, rester sobre : ne pas multiplier les liaisons facultatives, ne jamais lier après `et`, devant un `h` aspiré ou devant `onze`/`un`/`huit` (sauf cas fixé).
- Le document d'origine est en anglais et certains exemples sont des aides mnémotechniques ; la sortie finale destinée à Kokoro doit toujours être en **français orthographique**, pas en pseudo-orthographe anglaise.
- Pour les textes de conte : conserver les noms propres tels que validés par le lexique du projet, éviter d'ajouter des pauses artificielles, et garder les phrases courtes (le moteur découpe déjà les textes longs en phonèmes ≤ 510).

### 6.7 Références et recherches complémentaires

- **Kokoro-82M — voices** (voix française unique `ff_siwis`, code langue `f`, qualité cible B-, < 11 h d'entraînement, licence CC-BY 4.0 SIWIS) : https://huggingface.co/hexgrad/Kokoro-82M/blob/main/VOICES.md
- **Kokoro-82M — fiche modèle** (Apache-2.0, 82 M paramètres) : https://huggingface.co/hexgrad/Kokoro-82M
- **SIWIS Speech Database** (attribution CC-BY 4.0) : https://datashare.ed.ac.uk/handle/10283/2353
- **kokoro-onnx** (modèle ONNX et voix `voices-v1.0.bin`) : https://github.com/thewh1teagle/kokoro-onnx
- **kokoro-micro** (crate Rust Apache-2.0 ; copie locale `vendor/kokoro-micro` limitée aux langues romanes pour Story Creator DX) : https://crates.io/crates/kokoro-micro
- **Liaison en français** (catégories obligatoire/facultative/interdite) : https://fr.wikipedia.org/wiki/Liaison_en_français
- **E caduc** (e muet, chute, contexte de registre) : https://fr.wikipedia.org/wiki/E_caduc
- **Enchaînement consonantique** : https://fr.wikipedia.org/wiki/Enchaînement_(linguistique)
- **Story Creator DX** : intégration Kokoro (`docs/TTS_OFFLINE.md`, `packages/api/src/kokoro.rs`), lexique orthographique déterministe (`packages/api/src/pronunciation.rs`) et orchestration voix (`voice.rs`) portés en DX-4 ; l'agent LLM de réécriture phonétique décrit ici reste à configurer.
