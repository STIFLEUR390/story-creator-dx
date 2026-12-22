# UI

Composants, pages et client API Dioxus 0.7 partagés par les entrées `web`, `desktop` et `mobile`.

```
ui/
├─ assets/
│  ├─ app.css        # tokens du prototype (thèmes sombre/clair/système), composants, responsive, motion
│  └─ favicon.ico
└─ src/
   ├─ lib.rs         # exports App, Route, api_client, redaction, utils
   ├─ app.rs         # App + Route (/ , /wizard, /studio, /settings), hydratation des préférences
   ├─ api_client/    # un module typé par domaine (aucun appel server function direct ailleurs)
   ├─ components/    # AppShell, primitives UI et composants partagés (JobQueue, StoryboardEditor, …)
   ├─ features/      # dashboard, wizard, studio, settings
   ├─ state.rs       # contexte AppUi, toasts, préférences `ui_*` persistées via settings
   ├─ debug.rs       # DebugPanel dev uniquement (Ctrl/⌘+D), redaction des secrets
   ├─ redaction.rs   # redaction/masquage des champs sensibles (tests unitaires)
   └─ utils.rs       # formatage, téléchargements, thème/motion, eval côté client
```

Ce crate ne doit pas dépendre d'API natives d'une plateforme (les intégrations desktop vivent dans `packages/desktop`).
