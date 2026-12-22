# Patch local de `kokoro-micro` 1.3.0

Copie locale limitée aux langues romanes (français, espagnol, italien,
portugais) pour Story Creator DX :

- suppression des backends anglais, hindi, japonais (`jpreprocess` +
  dictionnaire NAIST) et mandarin (`jieba-rs`, `pinyin`) et de leurs données ;
- suppression des dépendances correspondantes dans `Cargo.toml` ;
- `g2p::phonemize` renvoie une erreur explicite pour ces langues.

Le reste du code (inférence Kokoro/ONNX, chargement des voix, G2P roman,
sauvegarde WAV) est inchangé. Licence Apache-2.0, notices d'origine conservées
dans `NOTICE` et `LICENSE`.

## Ajout pour Story Creator DX

- `TtsEngine::synthesize_phonemes_with_options` et `chunk_raw_phonemes` :
  synthèse directe depuis l'alphabet phonétique Kokoro, sans repasser par le
  G2P, pour injecter les prononciations IPA converties du lexique projet.
