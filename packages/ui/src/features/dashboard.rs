use dioxus::prelude::*;

use api::models::ProjectOverview;

use crate::api_client;
use crate::components::{Button, Card, Chip, ConfirmDialog, EmptyState, MediaThumb, ProgressBar};
use crate::state::{notify, set_current_project, AppUi, ToastKind};
use crate::utils::{download_text, format_date, slugify};
use crate::Route;

fn status_tone(status_code: &str) -> &'static str {
    match status_code {
        "rendered" => "ok",
        "ready" => "ok",
        "images_missing" => "warn",
        "storyboard_pending" => "accent",
        "script_pending" => "accent",
        _ => "neutral",
    }
}

fn progress_percent(overview: &ProjectOverview) -> f64 {
    if overview.shots_count == 0 {
        return 0.0;
    }
    (overview.images_count as f64 / overview.shots_count as f64 * 100.0).clamp(0.0, 100.0)
}

#[component]
pub fn DashboardPage() -> Element {
    let ui = use_context::<AppUi>();
    let navigator = use_navigator();
    let mut query = use_signal(String::new);
    let mut status_filter = use_signal(|| "all".to_string());
    let mut platform_filter = use_signal(|| "all".to_string());
    let mut sort_key = use_signal(|| "updated".to_string());
    let mut refresh = use_signal(|| 0u32);
    let mut to_delete = use_signal(|| None::<ProjectOverview>);

    let overviews = use_resource(move || {
        let _ = refresh();
        async move { api_client::projects_overview().await }
    });
    let platforms = use_resource(|| async { api_client::platform_presets_list().await });

    let platform_options = match &*platforms.read() {
        Some(Ok(list)) => list
            .iter()
            .map(|preset| (preset.id.clone(), preset.name.clone()))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };

    let snapshot = overviews.read().clone();
    let all: Vec<ProjectOverview> = match snapshot {
        Some(Ok(list)) => list,
        Some(Err(error)) => {
            return rsx! {
                div { class: "page",
                    div { class: "page-head",
                        div {
                            h1 { "Mes projets" }
                            p { class: "subtitle", "Vos récits restent sur cet appareil. Aucun compte, aucun réseau requis." }
                        }
                    }
                    div { class: "error-banner", role: "alert",
                        "Impossible de charger les projets : {error.message}"
                        div { class: "mt-2",
                            Button {
                                small: true,
                                icon: Some("refresh".to_string()),
                                onclick: move |_| refresh.set(refresh() + 1),
                                "Réessayer"
                            }
                        }
                    }
                }
            };
        }
        None => {
            return rsx! {
                div { class: "page",
                    div { class: "page-head",
                        div {
                            h1 { "Mes projets" }
                            p { class: "subtitle", "Vos récits restent sur cet appareil. Aucun compte, aucun réseau requis." }
                        }
                    }
                    div { class: "loading-box",
                        div { class: "text-center",
                            span { class: "spinner" }
                            p { class: "mt-3", "Ouverture du stockage local…" }
                        }
                    }
                }
            };
        }
    };

    let q = query().trim().to_lowercase();
    let current_status = status_filter();
    let current_platform = platform_filter();
    let current_sort = sort_key();
    let mut filtered: Vec<ProjectOverview> = all
        .iter()
        .filter(|overview| {
            let project = &overview.project;
            if current_status == "archived" {
                if !project.is_archived {
                    return false;
                }
            } else if current_status != "all"
                && (project.is_archived || overview.status_code != current_status)
            {
                return false;
            }
            if current_platform != "all" {
                let by_id =
                    project.platform_preset_id.as_deref() == Some(current_platform.as_str());
                let by_name = platform_options
                    .iter()
                    .find(|(id, _)| id == &current_platform)
                    .map(|(_, name)| overview.platform_names.iter().any(|item| item == name))
                    .unwrap_or(false);
                if !by_id && !by_name {
                    return false;
                }
            }
            if !q.is_empty() {
                let haystack = format!(
                    "{} {}",
                    project.name,
                    project.description.clone().unwrap_or_default()
                )
                .to_lowercase();
                if !haystack.contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();
    match current_sort.as_str() {
        "title" => filtered.sort_by(|a, b| {
            a.project
                .name
                .to_lowercase()
                .cmp(&b.project.name.to_lowercase())
        }),
        "created" => filtered.sort_by(|a, b| b.project.created_at.cmp(&a.project.created_at)),
        _ => filtered.sort_by(|a, b| b.project.updated_at.cmp(&a.project.updated_at)),
    }

    let total = all.len();
    let delete_target = to_delete();
    let status_options = [
        ("all", "Tous"),
        ("draft", "Brouillon"),
        ("script_pending", "À découper"),
        ("storyboard_pending", "Storyboard à générer"),
        ("images_missing", "Images manquantes"),
        ("ready", "Prêt à rendre"),
        ("rendered", "Rendu disponible"),
        ("archived", "Archivés"),
    ];

    rsx! {
        div { class: "page",
            div { class: "page-head",
                div {
                    h1 { "Mes projets" }
                    p { class: "subtitle", "Vos récits restent sur cet appareil. Aucun compte, aucun réseau requis." }
                }
                div { class: "button-row",
                    Button {
                        icon: Some("refresh".to_string()),
                        aria_label: Some("Actualiser les projets".to_string()),
                        onclick: move |_| refresh.set(refresh() + 1),
                        "Actualiser"
                    }
                    Button {
                        icon: Some("upload".to_string()),
                        onclick: move |_| {
                            let mut refresh = refresh;
                            spawn(async move {
                                match api_client::dialog_pick_file("archive".to_string()).await {
                                    Ok(Some(path)) => match api_client::project_import_zip(path).await {
                                        Ok(project) => {
                                            notify(ui, ToastKind::Success, format!("Projet importé : {}", project.name));
                                            refresh.set(refresh() + 1);
                                        }
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    },
                                    Ok(None) => {}
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                            });
                        },
                        "Importer un ZIP"
                    }
                    Button {
                        variant: "primary".to_string(),
                        icon: Some("plus".to_string()),
                        onclick: move |_| {
                            navigator.push(Route::Wizard {});
                        },
                        "Nouveau projet"
                    }
                }
            }

            div { class: "panel filters",
                div { class: "filter-search",
                    label { class: "label", r#for: "project-search", "Recherche" }
                    div { class: "search-wrap",
                        span { class: "search-icon", crate::components::Icon { name: "search", size: "15px".to_string() } }
                        input {
                            id: "project-search",
                            class: "input search-input",
                            placeholder: "Titre ou description…",
                            value: "{query}",
                            oninput: move |event| query.set(event.value()),
                        }
                    }
                }
                div {
                    label { class: "label", r#for: "filter-status", "Statut" }
                    select {
                        id: "filter-status",
                        class: "select",
                        value: "{status_filter}",
                        onchange: move |event| status_filter.set(event.value()),
                        for (value, label) in status_options {
                            option { value: "{value}", "{label}" }
                        }
                    }
                }
                div {
                    label { class: "label", r#for: "filter-platform", "Plateforme" }
                    select {
                        id: "filter-platform",
                        class: "select",
                        value: "{platform_filter}",
                        onchange: move |event| platform_filter.set(event.value()),
                        option { value: "all", "Toutes" }
                        for (id, name) in platform_options.iter() {
                            option { key: "{id}", value: "{id}", "{name}" }
                        }
                    }
                }
                div {
                    label { class: "label", r#for: "sort-projects", "Tri" }
                    select {
                        id: "sort-projects",
                        class: "select",
                        value: "{sort_key}",
                        onchange: move |event| sort_key.set(event.value()),
                        option { value: "updated", "Modifié récemment" }
                        option { value: "created", "Date de création" }
                        option { value: "title", "Titre (A→Z)" }
                    }
                }
            }

            if total == 0 {
                EmptyState {
                    icon: "film".to_string(),
                    title: "Aucun projet pour l'instant".to_string(),
                    description: "Créez un projet depuis un conte collé ou un fichier texte, ou importez un projet JSON.".to_string(),
                    action: rsx! {
                        Button {
                            variant: "primary".to_string(),
                            icon: Some("plus".to_string()),
                            onclick: move |_| {
                                navigator.push(Route::Wizard {});
                            },
                            "Créer mon premier projet"
                        }
                    },
                }
            } else if filtered.is_empty() {
                EmptyState {
                    icon: "search".to_string(),
                    title: "Aucun résultat".to_string(),
                    description: "Modifiez la recherche ou les filtres pour retrouver vos projets.".to_string(),
                    action: rsx! {
                        Button {
                            onclick: move |_| {
                                query.set(String::new());
                                status_filter.set("all".to_string());
                                platform_filter.set("all".to_string());
                            },
                            "Réinitialiser les filtres"
                        }
                    },
                }
            } else {
                div { class: "project-grid",
                    for overview in filtered.iter() {
                        {
                            let project = overview.project.clone();
                            let project_id = project.id.clone();
                            let cover = overview.cover_asset_id.clone();
                            let progress = progress_percent(overview);
                            let status_label = overview.status.clone();
                            let status_code = overview.status_code.clone();
                            let platform_names = overview.platform_names.clone();
                            let episodes_count = overview.episodes_count;
                            let quiet_id = project.id.clone();
                            let dup_id = project.id.clone();
                            let export_id = project.id.clone();
                            let export_name = project.name.clone();
                            let archive_id = project.id.clone();
                            let archive_flag = !project.is_archived;
                            let delete_overview = overview.clone();
                            let open_project = project.clone();
                            let open_title = project.name.clone();
                            rsx! {
                                Card { key: "{project_id}", class: "project-card",
                                    button {
                                        r#type: "button",
                                        class: "project-open",
                                        aria_label: "Ouvrir {open_title}",
                                        onclick: move |_| {
                                            let id = open_project.id.clone();
                                            set_current_project(ui, Some(id));
                                            navigator.push(Route::Studio {});
                                        },
                                        div {
                                            class: "project-cover",
                                            style: "background: linear-gradient(135deg, #4b8f8c 0%, #101820 70%);",
                                            if let Some(asset_id) = cover {
                                                MediaThumb { asset_id: asset_id, class: "project-cover-img".to_string(), alt: format!("Jaquette de {open_title}") }
                                            }
                                            div { class: "project-cover-pattern", style: "pointer-events: none;" }
                                            span { class: "project-cover-title", "{open_title}" }
                                            span { class: "project-cover-badge", "9:16" }
                                        }
                                    }
                                    div { class: "project-card-body",
                                        div { class: "flex flex-wrap items-center gap-2",
                                            Chip { tone: status_tone(&status_code).to_string(), "{status_label}" }
                                            if project.is_archived {
                                                Chip { tone: "neutral".to_string(), "Archivé" }
                                            }
                                            for name in platform_names.iter() {
                                                Chip { key: "{name}", "{name}" }
                                            }
                                        }
                                        p { class: "muted text-xs mt-3",
                                            {project.description.clone().unwrap_or_else(|| "Aucune description".to_string())}
                                        }
                                        div { class: "project-meta",
                                            span { "{episodes_count} épisode(s)" }
                                            span { "{format_date(&project.updated_at)}" }
                                        }
                                        div { class: "mt-2",
                                            ProgressBar { value: progress, label: format!("Progression {}", project.name) }
                                        }
                                        div { class: "project-actions",
                                            Button {
                                                variant: "primary".to_string(),
                                                small: true,
                                                icon: Some("right".to_string()),
                                                onclick: move |_| {
                                                    set_current_project(ui, Some(quiet_id.clone()));
                                                    navigator.push(Route::Studio {});
                                                },
                                                "Ouvrir"
                                            }
                                            Button {
                                                small: true,
                                                variant: "ghost".to_string(),
                                                icon: Some("copy".to_string()),
                                                aria_label: Some("Dupliquer".to_string()),
                                                title: "Dupliquer",
                                                onclick: move |_| {
                                                    let id = dup_id.clone();
                                                    spawn(async move {
                                                        match api_client::project_duplicate(id).await {
                                                            Ok(project) => {
                                                                notify(ui, ToastKind::Success, format!("Projet « {} » dupliqué", project.name));
                                                                refresh.set(refresh() + 1);
                                                            }
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                            }
                                            Button {
                                                small: true,
                                                variant: "ghost".to_string(),
                                                icon: Some("download".to_string()),
                                                aria_label: Some("Exporter le projet".to_string()),
                                                title: "Exporter (ZIP en desktop, JSON en web)",
                                                onclick: move |_| {
                                                    let id = export_id.clone();
                                                    let name = export_name.clone();
                                                    spawn(async move {
                                                        let default_name = format!("{}.zip", slugify(&name));
                                                        match api_client::dialog_save_file("archive".to_string(), Some(default_name)).await {
                                                            Ok(Some(destination)) => {
                                                                match api_client::project_export_zip(id, destination).await {
                                                                    Ok(path) => notify(ui, ToastKind::Success, format!("Projet exporté (ZIP) : {path}")),
                                                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                }
                                                            }
                                                            Ok(None) => {}
                                                            Err(error) if error.code == "DESKTOP_ONLY" => {
                                                                match api_client::project_get(id).await {
                                                                    Ok(project) => {
                                                                        if let Ok(json) = serde_json::to_string_pretty(&project) {
                                                                            download_text(&format!("{}.json", slugify(&project.name)), &json, "application/json");
                                                                            notify(ui, ToastKind::Success, "Projet exporté (JSON)");
                                                                        }
                                                                    }
                                                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                }
                                                            }
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                            }
                                            Button {
                                                small: true,
                                                variant: "ghost".to_string(),
                                                icon: Some("archive".to_string()),
                                                aria_label: Some(if archive_flag { "Archiver".to_string() } else { "Désarchiver".to_string() }),
                                                title: if archive_flag { "Archiver" } else { "Désarchiver" },
                                                onclick: move |_| {
                                                    let id = archive_id.clone();
                                                    spawn(async move {
                                                        match api_client::project_set_archived(id, archive_flag).await {
                                                            Ok(_) => {
                                                                notify(ui, ToastKind::Info, if archive_flag { "Projet archivé" } else { "Projet désarchivé" });
                                                                refresh.set(refresh() + 1);
                                                            }
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                            }
                                            Button {
                                                small: true,
                                                variant: "ghost".to_string(),
                                                icon: Some("trash".to_string()),
                                                aria_label: Some("Supprimer".to_string()),
                                                title: "Supprimer",
                                                onclick: move |_| {
                                                    to_delete.set(Some(delete_overview.clone()));
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            ConfirmDialog {
                open: delete_target.is_some(),
                title: "Supprimer ce projet ?".to_string(),
                description: delete_target.as_ref().map(|overview| format!(
                    "« {} », ses images, ses voix et ses jobs seront supprimés définitivement de cet appareil.",
                    overview.project.name
                )),
                confirm_label: "Supprimer".to_string(),
                danger: true,
                on_cancel: move |_| to_delete.set(None),
                on_confirm: move |_| {
                    let Some(overview) = to_delete() else { return; };
                    let id = overview.project.id.clone();
                    let was_current = ui.current_project_id() == Some(id.clone());
                    spawn(async move {
                        match api_client::project_delete(id.clone()).await {
                            Ok(()) => {
                                if was_current {
                                    set_current_project(ui, None);
                                }
                                notify(ui, ToastKind::Info, "Projet supprimé");
                                to_delete.set(None);
                                refresh.set(refresh() + 1);
                            }
                            Err(error) => notify(ui, ToastKind::Error, error.message),
                        }
                    });
                },
                if let Some(overview) = delete_target {
                    p { class: "text-sm", "Épisodes : {overview.episodes_count} · Scènes : {overview.scenes_count} · Images : {overview.images_count}" }
                }
            }
        }
    }
}
