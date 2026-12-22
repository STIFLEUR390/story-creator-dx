use dioxus::prelude::*;

use crate::components::AppShell;
use crate::debug::DebugPanel;
use crate::features::{
    DashboardPage as Dashboard, SettingsPage as Settings, StudioPage as Studio,
    WizardPage as Wizard,
};
use crate::state::{load_prefs, AppUi};
use crate::utils::{apply_motion, apply_theme};

const APP_CSS: Asset = asset!("/assets/app.css");
const FAVICON: Asset = asset!("/assets/favicon.ico");

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[layout(AppShell)]
    #[route("/")]
    Dashboard {},
    #[route("/wizard")]
    Wizard {},
    #[route("/studio")]
    Studio {},
    #[route("/settings")]
    Settings {},
}

#[component]
pub fn App() -> Element {
    let mut ui = use_context_provider(|| AppUi {
        theme: Signal::new("system".to_string()),
        lang: Signal::new("fr".to_string()),
        animations_enabled: Signal::new(true),
        notifications_enabled: Signal::new(false),
        current_project_id: Signal::new(None),
        current_episode_id: Signal::new(None),
        toasts: Signal::new(Vec::new()),
    });

    let prefs = use_resource(|| async { load_prefs().await });
    let mut hydrated = use_signal(|| false);

    use_effect(move || {
        #[cfg(not(feature = "server"))]
        document::eval("document.documentElement.lang = 'fr';");
    });

    use_effect(move || {
        let theme = ui.theme();
        apply_theme(&theme);
    });
    use_effect(move || {
        let enabled = ui.animations_enabled();
        apply_motion(enabled);
    });
    // Hydrate preferences exactly once from SQLite. This effect must not read
    // the reactive UI signals it writes, otherwise each user change re-runs it
    // with the stale initial snapshot and reverts the preference.
    use_effect(move || {
        let loaded = prefs.read().clone();
        if let Some(prefs) = loaded {
            if !*hydrated.peek() {
                ui.theme.set(prefs.theme);
                ui.lang.set(prefs.lang);
                ui.animations_enabled.set(prefs.animations_enabled);
                ui.notifications_enabled.set(prefs.notifications_enabled);
                ui.current_project_id.set(prefs.current_project_id);
                ui.current_episode_id.set(prefs.current_episode_id);
                hydrated.set(true);
            }
        }
    });

    rsx! {
        document::Title { "Story Creator" }
        // Apply the system theme before the stylesheet to avoid a dark flash.
        document::Script {
            "document.documentElement.dataset.theme = (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) ? 'light' : 'dark';"
        }
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: APP_CSS }
        Router::<Route> {}
        DebugPanel {}
    }
}
