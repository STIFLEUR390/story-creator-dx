# Web

Entrée web fullstack Dioxus : `src/main.rs` lance `ui::App` (le même `App`/`Route` que desktop et mobile). Le build `dx build --web --package web` produit le client wasm et le serveur Axum qui expose les server functions `packages/api` et sert les assets.

```bash
dx serve --web --package web --port 8123
```
