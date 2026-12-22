use dioxus::prelude::*;

use crate::state::{set_theme, AppUi};
use crate::utils::{apply_motion, apply_theme};
use crate::{components::Icon, components::ToastHost, Route};

struct NavItem {
    route: Route,
    label: &'static str,
    icon: &'static str,
}

fn nav_items() -> Vec<NavItem> {
    vec![
        NavItem {
            route: Route::Dashboard {},
            label: "Projets",
            icon: "grid",
        },
        NavItem {
            route: Route::Wizard {},
            label: "Assistant",
            icon: "sparkles",
        },
        NavItem {
            route: Route::Studio {},
            label: "Atelier",
            icon: "film",
        },
        NavItem {
            route: Route::Settings {},
            label: "Réglages",
            icon: "settings",
        },
    ]
}

#[component]
pub fn AppShell() -> Element {
    let ui = use_context::<AppUi>();
    let route = use_route::<Route>();
    let theme = ui.theme();
    let current_project_id = ui.current_project_id();
    let current_project = use_resource(move || {
        let project_id = current_project_id.clone();
        async move {
            match project_id {
                Some(id) => crate::api_client::project_get(id).await.ok(),
                None => None,
            }
        }
    });
    let active_project_name = current_project
        .read()
        .as_ref()
        .and_then(|result| result.as_ref().map(|project| project.name.clone()));

    let page_label = match route {
        Route::Dashboard {} => "Projets",
        Route::Wizard {} => "Assistant",
        Route::Studio {} => "Atelier",
        Route::Settings {} => "Réglages",
    };

    let theme_icon = match theme.as_str() {
        "light" => "sun",
        "system" => "monitor",
        _ => "moon",
    };
    let theme_for_cycle = theme.clone();
    let cycle_theme = move |_| {
        let next = match theme_for_cycle.as_str() {
            "dark" => "light",
            "light" => "system",
            _ => "dark",
        };
        set_theme(ui, next.to_string());
        apply_theme(next);
    };

    // Keep the in-app motion preference applied and restore it after navigation.
    use_effect(move || {
        apply_motion(ui.animations_enabled());
    });

    rsx! {
        div { class: "app-root",
            a { href: "#main-content", class: "skip-link", "Aller au contenu" }
            aside { class: "app-sidebar",
                div { class: "brand",
                    span { class: "brand-icon", Icon { name: "film", size: "18px".to_string() } }
                    div {
                        strong { class: "brand-name", "Story Creator" }
                        span { class: "brand-sub", "Studio de récits verticaux" }
                    }
                }
                nav { class: "side-nav", aria_label: "Navigation principale",
                    for item in nav_items() {
                        Link {
                            key: "{item.label}",
                            to: item.route,
                            class: "nav-link",
                            active_class: "nav-link-active",
                            Icon { name: item.icon, size: "18px".to_string() }
                            span { "{item.label}" }
                        }
                    }
                }
                div { class: "side-footer",
                    if let Some(name) = active_project_name {
                        div { class: "active-project",
                            span { class: "muted text-xs", "Projet actif" }
                            span { class: "truncate text-sm font-semibold", "{name}" }
                        }
                    }
                    div { class: "status-line",
                        span { "Mode local-first" }
                        span { class: "status-dot", title: "Stockage local actif" }
                    }
                }
            }

            header { class: "topbar",
                div { class: "topbar-brand",
                    span { class: "topbar-brand-icon", Icon { name: "film", size: "16px".to_string() } }
                    strong { "Story Creator" }
                }
                span { class: "topbar-title", "{page_label}" }
                div { class: "topbar-right",
                    span { class: "topbar-note", "Aucun compte · aucune donnée envoyée" }
                    button {
                        r#type: "button",
                        class: "btn btn-icon",
                        aria_label: "Thème : {theme}. Changer",
                        title: "Changer de thème",
                        onclick: cycle_theme,
                        Icon { name: theme_icon, size: "18px".to_string() }
                    }
                }
            }

            main { id: "main-content", class: "main",
                Outlet::<Route> {}
            }

            nav { class: "mobile-nav", aria_label: "Navigation mobile",
                for item in nav_items() {
                    Link {
                        key: "{item.label}",
                        to: item.route,
                        class: "mobile-nav-link",
                        active_class: "nav-link-active",
                        Icon { name: item.icon, size: "20px".to_string() }
                        span { "{item.label}" }
                    }
                }
            }

            ToastHost {}
        }
    }
}
