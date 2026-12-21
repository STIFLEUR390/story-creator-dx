# Logo et icônes (STO-47)

Les logos/icônes du projet Tauri ont été repris dans ce dépôt le 2026-12-21 (`app-icon.png`, `packages/web/assets/`, `packages/ui/assets/logo.png`, `packages/desktop/assets/icon.*` et `icons/`).

Logo retenu : oiseau huppe stylisé (clin d'œil au conte Makeda), palette ocre / terracotta / indigo profond, généré le 2026-12-15 via FreeLLMAPI (`generate_image`, 1024×1024, 4 variantes), fond crème détouré en transparence (variante 2).

## Pipeline de régénération

1. Générer 3–4 variantes 1024×1024 avec le prompt :

   > Minimalist mascot logo, stylized hoopoe bird silhouette with a crown crest forming a play triangle, ochre #D9A14A and terracotta #B5502F with deep indigo #1F2A5A accents, flat vector, solid cream background, centered, generous margins, no text, no watermark, legible at 32px.

2. Détourer le fond crème (`srgb(253,242,214)`) et forcer RGBA 8 bits :

   ```bash
   magick variante.png -fuzz 9% -transparent "srgb(253,242,214)" -alpha on -depth 8 PNG32:app-icon.png
   ```

3. Décliner les icônes pour le workspace Dioxus (desktop + web) avec ImageMagick :

   ```bash
   mkdir -p packages/desktop/assets packages/web/assets packages/ui/assets
   cp app-icon.png packages/desktop/assets/icon.png
   magick app-icon.png -define icon:auto-resize=256,128,64,48,32,16 packages/desktop/assets/icon.ico
   magick app-icon.png -resize 256x256 packages/web/assets/logo.png
   magick app-icon.png -resize 64x64 packages/web/assets/favicon.ico
   magick app-icon.png -resize 64x64 packages/ui/assets/logo.png
   ```

4. Référencer l'icône dans la configuration de fenêtre Dioxus desktop (`packages/desktop/src/main.rs`, `dioxus::desktop::Config` / `WindowBuilder`) et le favicon dans `packages/web` (`document::Link { rel: "icon", href: FAVICON }`). Pour macOS, générer un `.icns` (par ex. avec `iconutil` sur macOS) à partir des tailles PNG et le déclarer dans le bundle desktop. Vérifier le rendu à 32 px et dans la barre des tâches.
