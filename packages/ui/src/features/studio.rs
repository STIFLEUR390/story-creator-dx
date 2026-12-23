use std::collections::HashMap;

use dioxus::prelude::*;

use api::models::{
    Character, CreateCharacterInput, CreateLocationInput, EpisodeImageRequest, ImportMediaInput,
    Location, MediaAsset, Project, ProjectBible, PronunciationPreview, PronunciationRuleInput,
    RegenerateShotImageInput, RenderInput, RenderPreview, RenderQaReport, ScriptEpisode,
    SoundtrackSettings, TtsSynthesizeInput, UpdateCharacterInput, UpdateLocationInput,
    UpdateProjectBibleInput, UpdateSoundtrackInput, VoiceGenerateInput,
};

use crate::api_client;
use crate::components::{
    Button, Chip, ConfirmDialog, EmptyState, Field, Icon, JobQueue, MediaThumb, Modal, PreviewPlan,
    QaPanel, StoryboardEditor, VideoPreview916, Waveform,
};
use crate::features::common::{
    build_preview_plans, load_image_urls, resolve_episode_id, run_production,
};
use crate::state::{notify, set_current_episode, AppUi, ToastKind};
use crate::utils::{download_base64, download_text, format_bytes, format_date, format_duration};
use crate::Route;

#[component]
pub fn StudioPage() -> Element {
    let ui = use_context::<AppUi>();
    let navigator = use_navigator();
    let mut refresh = use_signal(|| 0u32);
    let mut render_open = use_signal(|| false);
    let mut platform_choice = use_signal(String::new);

    let project_id = ui.current_project_id();
    let project = use_resource(move || {
        let _ = refresh();
        let id = ui.current_project_id();
        async move {
            match id {
                Some(id) => Some(api_client::project_get(id).await),
                None => None,
            }
        }
    });
    let script = use_resource(move || {
        let _ = refresh();
        let id = ui.current_project_id();
        async move {
            match id {
                Some(id) => Some(api_client::script_get(id).await),
                None => None,
            }
        }
    });
    let platforms = use_resource(|| async { api_client::platform_presets_list().await });

    let project_snapshot = project.read().clone();
    let script_snapshot = script.read().clone();
    let platforms_snapshot = platforms.read().clone();

    let Some(pid) = project_id.clone() else {
        return rsx! {
            div { class: "page-ultra",
                EmptyState {
                    icon: "film".to_string(),
                    title: "Aucun projet ouvert".to_string(),
                    description: "Créez un projet avec l'assistant ou ouvrez-en un depuis le tableau de bord.".to_string(),
                    action: rsx! {
                        div { class: "flex flex-wrap gap-2 justify-center",
                            Button {
                                variant: "primary".to_string(),
                                onclick: move |_| {
                                    navigator.push(Route::Wizard {});
                                },
                                "Nouveau projet"
                            }
                            Button {
                                onclick: move |_| {
                                    navigator.push(Route::Dashboard {});
                                },
                                "Voir les projets"
                            }
                        }
                    },
                }
            }
        };
    };

    let project_loading = project_snapshot.is_none();
    let project_error = match &project_snapshot {
        Some(Some(Err(error))) => Some(error.message.clone()),
        _ => None,
    };
    let project_value: Option<Project> = match &project_snapshot {
        Some(Some(Ok(project))) => Some(project.clone()),
        _ => None,
    };

    let (episodes, script_error) = match script_snapshot {
        Some(Some(Ok(manifest))) => (manifest.episodes, None),
        Some(Some(Err(error))) => (Vec::new(), Some(error.message)),
        _ => (Vec::new(), None),
    };
    let selected_episode_id = ui.current_episode_id();
    let active_episode_id = resolve_episode_id(&episodes, selected_episode_id.as_deref());
    let active_episode_title = active_episode_id
        .as_ref()
        .and_then(|id| episodes.iter().find(|episode| &episode.id == id))
        .map(|episode| episode.title.clone())
        .unwrap_or_default();
    let active_episode: Option<ScriptEpisode> = active_episode_id
        .as_ref()
        .and_then(|id| episodes.iter().find(|episode| &episode.id == id).cloned());

    let platform_list: Vec<(String, String)> = match &platforms_snapshot {
        Some(Ok(list)) => list
            .iter()
            .map(|preset| (preset.id.clone(), preset.name.clone()))
            .collect(),
        _ => Vec::new(),
    };
    let effective_platform_id = {
        let chosen = platform_choice();
        if !chosen.is_empty() {
            chosen
        } else if let Some(project) = project_value.as_ref() {
            project
                .platform_preset_id
                .clone()
                .filter(|id| !id.trim().is_empty())
                .or_else(|| platform_list.first().map(|(id, _)| id.clone()))
                .unwrap_or_else(|| "platform-tiktok".to_string())
        } else {
            "platform-tiktok".to_string()
        }
    };
    let render_open_value = render_open();
    let episode_key = active_episode_id.clone().unwrap_or_default();

    rsx! {
        div { class: "page-ultra",
            if let Some(message) = project_error {
                div { class: "error-banner", role: "alert",
                    "Impossible de charger le projet : {message}"
                    div { class: "mt-2",
                        Button { small: true, icon: Some("refresh".to_string()), onclick: move |_| refresh.set(refresh() + 1), "Réessayer" }
                    }
                }
            }
            if project_loading {
                div { class: "loading-box", "Chargement du projet…" }
            } else if let Some(project) = project_value.clone() {
                div { class: "panel studio-header",
                    div { class: "grow",
                        h1 { class: "truncate text-xl", "{project.name}" }
                        p { class: "muted truncate text-xs", {project.description.clone().unwrap_or_default()} }
                    }
                    label { class: "flex items-center gap-2 text-xs muted", r#for: "studio-episode",
                        "Épisode"
                        select {
                            id: "studio-episode",
                            class: "select",
                            style: "width: auto; padding: 4px 8px;",
                            value: active_episode_id.clone().unwrap_or_default(),
                            onchange: move |event| {
                                let value = event.value();
                                set_current_episode(ui, if value.is_empty() { None } else { Some(value) });
                            },
                            if episodes.is_empty() {
                                option { value: "", "Aucun épisode" }
                            }
                            for (index, episode) in episodes.iter().enumerate() {
                                option {
                                    key: "{episode.id}",
                                    value: "{episode.id}",
                                    selected: active_episode_id.as_deref() == Some(episode.id.as_str()),
                                    "{index + 1}. {episode.title}"
                                }
                            }
                        }
                    }
                    label { class: "flex items-center gap-2 text-xs muted", r#for: "studio-platform",
                        "Plateforme"
                        select {
                            id: "studio-platform",
                            class: "select",
                            style: "width: auto; padding: 4px 8px;",
                            value: "{effective_platform_id}",
                            onchange: move |event| platform_choice.set(event.value()),
                            for (id, name) in platform_list.iter() {
                                option {
                                    key: "{id}",
                                    value: "{id}",
                                    selected: id == &effective_platform_id,
                                    "{name}"
                                }
                            }
                        }
                    }
                    Chip { tone: "accent".to_string(),
                        if project.is_archived { "Archivé" } else { "Projet local" }
                    }
                    Button {
                        variant: "primary".to_string(),
                        icon: Some("eye".to_string()),
                        disabled: active_episode_id.is_none(),
                        onclick: move |_| render_open.set(true),
                        "Rendu"
                    }
                }

                if let Some(message) = script_error.clone() {
                    div { class: "error-banner", role: "alert", "Impossible de charger le scénario : {message}" }
                }
                if episodes.is_empty() && script_error.is_none() {
                    div { class: "panel mb-4 flex flex-wrap items-center gap-3",
                        span { class: "muted text-sm", "Aucun épisode : générez le scénario dans l'assistant pour activer la production." }
                        Button {
                            small: true,
                            variant: "primary".to_string(),
                            icon: Some("sparkles".to_string()),
                            onclick: move |_| {
                                navigator.push(Route::Wizard {});
                            },
                            "Ouvrir l'assistant"
                        }
                    }
                }

                div { class: "studio-grid",
                    section { class: "studio-col", aria_label: "Bible et bibliothèque",
                        BiblePanel { project_id: pid.clone(), refresh: refresh }
                        LibraryPanel { project_id: pid.clone(), refresh: refresh }
                    }
                    section { class: "studio-col", aria_label: "Storyboard et aperçu",
                        StoryboardPanel { key: "{episode_key}", project_id: pid.clone(), episode_id: active_episode_id.clone(), refresh: refresh }
                        AudioLinesPanel { key: "{episode_key}", episode_id: active_episode_id.clone(), refresh: refresh }
                    }
                    section { class: "studio-col", aria_label: "Outils de production",
                        ToolsPanel {
                            project_id: pid.clone(),
                            episode_id: active_episode_id.clone(),
                            episode_title: active_episode_title.clone(),
                            episode: active_episode.clone(),
                            platform_id: effective_platform_id.clone(),
                            refresh: refresh,
                        }
                    }
                }

                if render_open_value {
                    Modal {
                        open: true,
                        title: "Rendu du projet".to_string(),
                        description: Some("Aperçu 9:16, rendu 1080×1920 et validation QA réelle.".to_string()),
                        wide: true,
                        on_close: move |()| render_open.set(false),
                        RenderDialog {
                            project_id: pid.clone(),
                            episode_id: active_episode_id.clone(),
                            platform_id: effective_platform_id.clone(),
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn BiblePanel(project_id: String, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let pid_for_bible = project_id.clone();
    let bible = use_resource(move || {
        let _ = refresh();
        let pid = pid_for_bible.clone();
        async move { api_client::project_bible_get(pid).await }
    });
    let styles = use_resource(move || {
        let _ = refresh();
        async move { api_client::style_presets_list().await }
    });
    let snapshot = bible.read().clone();
    let styles_snapshot = styles.read().clone();
    let styles_loaded = matches!(&styles_snapshot, Some(Ok(_)));
    let style_list = match styles_snapshot {
        Some(Ok(list)) => list,
        _ => Vec::new(),
    };

    let content = match snapshot {
        None => rsx! { div { class: "loading-box", "Chargement de la bible…" } },
        Some(Err(error)) => rsx! { p { class: "error-text", "{error.message}" } },
        Some(Ok(bible)) => {
            let bible_value: ProjectBible = bible;
            let project = bible_value.project.clone();
            let pid_style = project_id.clone();
            let pid_tone = project_id.clone();
            let pid_era = project_id.clone();
            let pid_palette = project_id.clone();
            let current_style_id = project.style_preset_id.clone().unwrap_or_default();
            let current_style_known = current_style_id.is_empty()
                || style_list.iter().any(|style| style.id == current_style_id);
            rsx! {
                div { class: "bible-grid",
                    Field { label: "Ton", html_for: "bible-tone",
                        input {
                            id: "bible-tone",
                            class: "input",
                            value: "{project.tone.clone().unwrap_or_default()}",
                            onchange: move |event| {
                                let value = event.value();
                                let pid = pid_tone.clone();
                                let mut refresh = refresh;
                                spawn(async move {
                                    match api_client::project_bible_update(pid, UpdateProjectBibleInput { tone: Some(value), ..Default::default() }).await {
                                        Ok(_) => refresh.set(refresh() + 1),
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                });
                            },
                        }
                    }
                    Field { label: "Époque", html_for: "bible-era",
                        input {
                            id: "bible-era",
                            class: "input",
                            value: "{project.era.clone().unwrap_or_default()}",
                            onchange: move |event| {
                                let value = event.value();
                                let pid = pid_era.clone();
                                let mut refresh = refresh;
                                spawn(async move {
                                    match api_client::project_bible_update(pid, UpdateProjectBibleInput { era: Some(value), ..Default::default() }).await {
                                        Ok(_) => refresh.set(refresh() + 1),
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                });
                            },
                        }
                    }
                    Field { label: "Palette", html_for: "bible-palette",
                        input {
                            id: "bible-palette",
                            class: "input",
                            value: "{project.palette.clone().unwrap_or_default()}",
                            onchange: move |event| {
                                let value = event.value();
                                let pid = pid_palette.clone();
                                let mut refresh = refresh;
                                spawn(async move {
                                    match api_client::project_bible_update(pid, UpdateProjectBibleInput { palette: Some(value), ..Default::default() }).await {
                                        Ok(_) => refresh.set(refresh() + 1),
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                });
                            },
                        }
                    }
                    Field { label: "Style", html_for: "bible-style",
                        if styles_loaded {
                            select {
                                id: "bible-style",
                                class: "select",
                                value: "{current_style_id}",
                                onchange: move |event| {
                                    let value = event.value();
                                    let pid = pid_style.clone();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::project_bible_update(pid, UpdateProjectBibleInput { style_preset_id: Some(value), ..Default::default() }).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                                option { value: "", selected: current_style_id.is_empty(), "Style par défaut" }
                                if !current_style_known {
                                    option { value: "{current_style_id}", selected: true, "Style actuel ({current_style_id})" }
                                }
                                for style in style_list.iter() {
                                    option {
                                        key: "{style.id}",
                                        value: "{style.id}",
                                        selected: style.id == current_style_id,
                                        "{style.name}"
                                    }
                                }
                            }
                        } else {
                            select {
                                id: "bible-style",
                                class: "select",
                                disabled: true,
                                option { value: "{current_style_id}", "Chargement des styles…" }
                            }
                        }
                    }
                }
                div { class: "mt-4",
                    div { class: "section-title", "Personnages" }
                    CharacterList { project_id: project_id.clone(), characters: bible_value.characters.clone(), refresh: refresh }
                }
                div { class: "mt-4",
                    div { class: "section-title", "Lieux" }
                    LocationList { project_id: project_id.clone(), locations: bible_value.locations.clone(), refresh: refresh }
                }
            }
        }
    };

    rsx! {
        div { class: "panel",
            div { class: "mb-3 flex items-center gap-2",
                span { class: "text-accent", Icon { name: "news", size: "16px".to_string() } }
                h2 { "Bible du projet" }
            }
            {content}
        }
    }
}

#[component]
fn CharacterList(project_id: String, characters: Vec<Character>, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let project_id = project_id;
    rsx! {
        div { class: "flex flex-col gap-2",
            for character in characters.iter() {
                {
                    let char_id_name = character.id.clone();
                    let char_id_desc = character.id.clone();
                    let char_id_delete = character.id.clone();
                    let char_name = character.name.clone();
                    let char_desc = character.description.clone().unwrap_or_default();
                    rsx! {
                        div { key: "{character.id}", class: "flex gap-1",
                            input {
                                class: "input",
                                value: "{char_name}",
                                aria_label: "Nom du personnage",
                                onchange: move |event| {
                                    let id = char_id_name.clone();
                                    let value = event.value();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::character_update(id, UpdateCharacterInput { name: Some(value), ..Default::default() }).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                            input {
                                class: "input",
                                value: "{char_desc}",
                                aria_label: "Description du personnage",
                                onchange: move |event| {
                                    let id = char_id_desc.clone();
                                    let value = event.value();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::character_update(id, UpdateCharacterInput { description: Some(value), ..Default::default() }).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                            Button {
                                variant: "ghost".to_string(),
                                small: true,
                                icon: Some("x".to_string()),
                                aria_label: Some("Retirer".to_string()),
                                onclick: move |_| {
                                    let id = char_id_delete.clone();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::character_delete(id).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                        }
                    }
                }
            }
            Button {
                small: true,
                variant: "ghost".to_string(),
                icon: Some("plus".to_string()),
                onclick: move |_| {
                    let pid = project_id.clone();
                    let mut refresh = refresh;
                    spawn(async move {
                        match api_client::character_create(CreateCharacterInput {
                            project_id: pid,
                            name: "Nouveau personnage".to_string(),
                            description: None,
                            visual_markers: None,
                            voice_profile_id: None,
                        }).await {
                            Ok(_) => refresh.set(refresh() + 1),
                            Err(error) => notify(ui, ToastKind::Error, error.message),
                        }
                    });
                },
                "Ajouter"
            }
        }
    }
}

#[component]
fn LocationList(project_id: String, locations: Vec<Location>, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    rsx! {
        div { class: "flex flex-col gap-2",
            for location in locations.iter() {
                {
                    let loc_id_name = location.id.clone();
                    let loc_id_desc = location.id.clone();
                    let loc_id_delete = location.id.clone();
                    let loc_name = location.name.clone();
                    let loc_desc = location.description.clone().unwrap_or_default();
                    rsx! {
                        div { key: "{location.id}", class: "flex gap-1",
                            input {
                                class: "input",
                                value: "{loc_name}",
                                aria_label: "Nom du lieu",
                                onchange: move |event| {
                                    let id = loc_id_name.clone();
                                    let value = event.value();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::location_update(id, UpdateLocationInput { name: Some(value), ..Default::default() }).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                            input {
                                class: "input",
                                value: "{loc_desc}",
                                aria_label: "Description du lieu",
                                onchange: move |event| {
                                    let id = loc_id_desc.clone();
                                    let value = event.value();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::location_update(id, UpdateLocationInput { description: Some(value), ..Default::default() }).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                            Button {
                                variant: "ghost".to_string(),
                                small: true,
                                icon: Some("x".to_string()),
                                aria_label: Some("Retirer".to_string()),
                                onclick: move |_| {
                                    let id = loc_id_delete.clone();
                                    let mut refresh = refresh;
                                    spawn(async move {
                                        match api_client::location_delete(id).await {
                                            Ok(_) => refresh.set(refresh() + 1),
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                    });
                                },
                            }
                        }
                    }
                }
            }
            Button {
                small: true,
                variant: "ghost".to_string(),
                icon: Some("plus".to_string()),
                onclick: move |_| {
                    let pid = project_id.clone();
                    let mut refresh = refresh;
                    spawn(async move {
                        match api_client::location_create(CreateLocationInput {
                            project_id: pid,
                            name: "Nouveau lieu".to_string(),
                            description: None,
                            visual_markers: None,
                        }).await {
                            Ok(_) => refresh.set(refresh() + 1),
                            Err(error) => notify(ui, ToastKind::Error, error.message),
                        }
                    });
                },
                "Ajouter"
            }
        }
    }
}

#[component]
fn LibraryPanel(project_id: String, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let pid_for_import = project_id.clone();
    let mut to_delete = use_signal(|| None::<MediaAsset>);
    let media = use_resource(move || {
        let _ = refresh();
        let pid = project_id.clone();
        async move { api_client::media_list(pid, None, None).await }
    });
    let snapshot = media.read().clone();
    let content = match snapshot {
        None => rsx! { div { class: "loading-box", "Chargement de la bibliothèque…" } },
        Some(Err(error)) => rsx! { p { class: "error-text", "{error.message}" } },
        Some(Ok(list)) => {
            let images: Vec<MediaAsset> = list
                .iter()
                .filter(|asset| asset.kind == "image")
                .cloned()
                .collect();
            let audio_count = list.iter().filter(|asset| asset.kind == "audio").count();
            if images.is_empty() {
                rsx! {
                    div { class: "flex flex-col gap-2",
                        p { class: "muted text-sm", "Aucune image. Générez les vignettes dans le storyboard." }
                        if audio_count > 0 { p { class: "muted text-xs", "{audio_count} audio(s) dans la bibliothèque." } }
                    }
                }
            } else {
                rsx! {
                    div { class: "flex flex-col gap-2",
                        div { class: "media-grid",
                            for image in images.iter() {
                                {
                                    let fav_id = image.id.clone();
                                    let fav_value = !image.favorite;
                                    let del_target = image.clone();
                                    rsx! {
                                        div { key: "{image.id}", class: "media-tile",
                                            MediaThumb { asset_id: image.id.clone(), class: "media-img".to_string(), alt: "Image de la bibliothèque" }
                                            div { class: "media-actions",
                                                Button {
                                                    variant: "ghost".to_string(),
                                                    small: true,
                                                    icon: Some("star".to_string()),
                                                    aria_label: Some(if image.favorite { "Retirer des favoris" } else { "Ajouter aux favoris" }.to_string()),
                                                    onclick: move |_| {
                                                        let id = fav_id.clone();
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::media_set_favorite(id, fav_value).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                                Button {
                                                    variant: "ghost".to_string(),
                                                    small: true,
                                                    icon: Some("trash".to_string()),
                                                    aria_label: Some("Supprimer l'image".to_string()),
                                                    onclick: move |_| to_delete.set(Some(del_target.clone())),
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        p { class: "muted text-xs", "{images.len()} image(s) · {audio_count} audio(s) · {id_hint(&images)}" }
                    }
                }
            }
        }
    };
    let delete_target = to_delete();
    rsx! {
        div { class: "panel",
            div { class: "mb-3 flex items-center justify-between gap-2",
                h2 { class: "flex items-center gap-2",
                    span { class: "text-accent", Icon { name: "image", size: "16px".to_string() } }
                    "Bibliothèque"
                }
                Chip { {match media.read().as_ref() { Some(Ok(list)) => format!("{} média(s)", list.len()), _ => "…".to_string() }} }
            }
            {content}
            div { class: "mt-3",
                Button {
                    small: true,
                    icon: Some("upload".to_string()),
                    onclick: move |_| {
                        let pid = pid_for_import.clone();
                        let mut refresh = refresh;
                        spawn(async move {
                            let picked = match api_client::dialog_pick_file("image".to_string()).await {
                                Ok(path) => Ok(path),
                                Err(error) if error.code == "DESKTOP_ONLY" => {
                                    crate::utils::stage_browser_file("image/*").await
                                }
                                Err(error) => Err(error.message),
                            };
                            match picked {
                                Ok(Some(path)) => {
                                    let input = ImportMediaInput {
                                        project_id: pid,
                                        source_path: path.clone(),
                                        kind: Some("image".to_string()),
                                        episode_id: None,
                                    };
                                    match api_client::media_import_file(input).await {
                                        Ok(asset) => {
                                            notify(ui, ToastKind::Success, format!("Image importée : {}", asset.relative_path));
                                            refresh.set(refresh() + 1);
                                        }
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                    if path.contains("/uploads/") {
                                        crate::utils::discard_staged_file(path).await;
                                    }
                                }
                                Ok(None) => {}
                                Err(message) => notify(ui, ToastKind::Error, message),
                            }
                        });
                    },
                    "Importer une image"
                }
            }
        }
        ConfirmDialog {
            open: delete_target.is_some(),
            title: "Supprimer cette image ?".to_string(),
            description: Some("L'image sera retirée de la bibliothèque et des plans qui l'utilisent.".to_string()),
            confirm_label: "Supprimer".to_string(),
            danger: true,
            on_cancel: move |_| to_delete.set(None),
            on_confirm: move |_| {
                let Some(image) = to_delete() else { return; };
                let id = image.id.clone();
                let mut refresh = refresh;
                spawn(async move {
                    match api_client::media_delete(id).await {
                        Ok(()) => {
                            notify(ui, ToastKind::Info, "Image supprimée");
                            to_delete.set(None);
                            refresh.set(refresh() + 1);
                        }
                        Err(error) => notify(ui, ToastKind::Error, error.message),
                    }
                });
            },
        }
    }
}

fn id_hint(images: &[MediaAsset]) -> String {
    images
        .first()
        .map(|image| format!("dernière ajoutée le {}", format_date(&image.created_at)))
        .unwrap_or_default()
}

#[component]
fn StoryboardPanel(
    project_id: String,
    episode_id: Option<String>,
    refresh: Signal<u32>,
) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let mut tick = use_signal(|| 0u32);
    let busy = use_signal(|| false);
    let mut image_confirm = use_signal(|| None::<String>);

    let episode_for_data = episode_id.clone();
    let project_for_data = project_id.clone();
    let data = use_resource(move || {
        let _ = tick();
        let _ = refresh();
        let ep = episode_for_data.clone();
        let pid = project_for_data.clone();
        async move {
            let ep = ep?;
            let storyboard = match api_client::storyboard_get(ep).await {
                Ok(storyboard) => storyboard,
                Err(error) => return Some(Err(error)),
            };
            let ids = storyboard
                .shots
                .iter()
                .filter_map(|shot| shot.image_asset_id.clone())
                .collect::<Vec<_>>();
            let urls = load_image_urls(ids).await;
            let animation = api_client::project_animation_get(pid).await.ok();
            let template = animation
                .and_then(|value| value.preset)
                .map(|preset| preset.subtitle_template)
                .unwrap_or_else(|| "base".to_string());
            Some(Ok((storyboard, urls, template)))
        }
    });
    let project_for_media = project_id.clone();
    let media = use_resource(move || {
        let _ = refresh();
        let pid = project_for_media.clone();
        async move { api_client::media_list(pid, Some("image"), None).await }
    });

    let snapshot = data.read().clone();
    let library_images: Vec<MediaAsset> = match &*media.read() {
        Some(Ok(list)) => list
            .iter()
            .filter(|asset| asset.kind == "image")
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let (shots, urls, template, error) = match snapshot {
        None => (Vec::new(), HashMap::new(), "base".to_string(), None),
        Some(None) => (Vec::new(), HashMap::new(), "base".to_string(), None),
        Some(Some(Err(error))) => (
            Vec::new(),
            HashMap::new(),
            "base".to_string(),
            Some(error.message),
        ),
        Some(Some(Ok((storyboard, urls, template)))) => (storyboard.shots, urls, template, None),
    };
    let plans: Vec<PreviewPlan> = build_preview_plans(&shots, &urls);
    let ep_for_generate = episode_id.clone();
    let ep_for_images = episode_id.clone();
    let image_confirm_value = image_confirm();

    rsx! {
        div { class: "panel",
            div { class: "mb-3 flex flex-wrap items-center justify-between gap-2",
                h2 { class: "flex items-center gap-2",
                    span { class: "text-accent", Icon { name: "grid", size: "16px".to_string() } }
                    "Storyboard"
                }
                span { class: "muted text-xs", "{shots.len()} plan(s)" }
            }
            if episode_id.is_none() {
                p { class: "muted text-sm", "Aucun épisode sélectionné." }
            } else {
                div { class: "flex flex-wrap gap-2 mb-3",
                    Button {
                        small: true,
                        icon: Some("grid".to_string()),
                        loading: busy(),
                        disabled: ep_for_generate.is_none(),
                        onclick: move |_| {
                            let Some(ep) = ep_for_generate.clone() else { return; };
                            let mut busy = busy;
                            let mut tick = tick;
                            let mut refresh = refresh;
                            busy.set(true);
                            spawn(async move {
                                match api_client::storyboard_generate(ep).await {
                                    Ok(result) => {
                                        notify(ui, ToastKind::Success, format!("{} plan(s) généré(s)", result.shots.len()));
                                        tick.set(tick() + 1);
                                        refresh.set(refresh() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                                busy.set(false);
                            });
                        },
                        if shots.is_empty() { "Générer le storyboard" } else { "Recalculer le storyboard" }
                    }
                    Button {
                        small: true,
                        variant: "primary".to_string(),
                        icon: Some("image".to_string()),
                        loading: busy(),
                        disabled: shots.is_empty(),
                        onclick: move |_| {
                            let Some(ep) = ep_for_images.clone() else { return; };
                            let mut busy = busy;
                            let mut tick = tick;
                            let mut refresh = refresh;
                            busy.set(true);
                            spawn(async move {
                                match api_client::storyboard_generate_episode_images(ep, EpisodeImageRequest::default()).await {
                                    Ok(result) => {
                                        let message = format!(
                                            "{} image(s) générée(s), {} en cache, {} en échec",
                                            result.generated, result.cached, result.failed
                                        );
                                        if result.failed > 0 && result.generated == 0 && result.cached == 0 {
                                            notify(ui, ToastKind::Error, message);
                                        } else {
                                            notify(ui, ToastKind::Success, message);
                                        }
                                        tick.set(tick() + 1);
                                        refresh.set(refresh() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                                busy.set(false);
                            });
                        },
                        "Générer les vignettes"
                    }
                }
                if let Some(message) = error {
                    div { class: "error-banner", role: "alert", "{message}" }
                }
                div { class: "storyboard-layout",
                    StoryboardEditor {
                        shots: shots.clone(),
                        image_urls: urls.clone(),
                        library_images: library_images,
                        on_refresh: move |_| {
                            tick.set(tick() + 1);
                        },
                        on_error: move |message: String| notify(ui, ToastKind::Error, message),
                        on_success: move |message: String| notify(ui, ToastKind::Success, message),
                        on_regenerate_image: move |shot_id: String| image_confirm.set(Some(shot_id)),
                    }
                    div {
                        VideoPreview916 { plans: plans, template: template, show_safe_zone: true }
                    }
                }
            }
        }
        ConfirmDialog {
            open: image_confirm_value.is_some(),
            title: "Régénérer cette image ?".to_string(),
            description: Some("Le prompt du plan sera envoyé au fournisseur d'images configuré ; l'image précédente reste en bibliothèque.".to_string()),
            confirm_label: "Régénérer".to_string(),
            on_cancel: move |_| image_confirm.set(None),
            on_confirm: move |_| {
                let Some(shot_id) = image_confirm() else { return; };
                let mut busy = busy;
                let mut tick = tick;
                let mut refresh = refresh;
                busy.set(true);
                spawn(async move {
                    match api_client::storyboard_regenerate_image(shot_id, RegenerateShotImageInput::default()).await {
                        Ok(_) => {
                            notify(ui, ToastKind::Success, "Image du plan régénérée");
                            tick.set(tick() + 1);
                            refresh.set(refresh() + 1);
                        }
                        Err(error) => notify(ui, ToastKind::Error, error.message),
                    }
                    busy.set(false);
                });
            },
        }
    }
}

#[component]
fn AudioLinesPanel(episode_id: Option<String>, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let busy = use_signal(|| false);
    let episode_for_data = episode_id.clone();
    let data = use_resource(move || {
        let _ = refresh();
        let ep = episode_for_data.clone();
        async move {
            let ep = ep?;
            let timings = match api_client::voice_get_timings(ep).await {
                Ok(timings) => timings,
                Err(error) => return Some(Err(error)),
            };
            let ids = timings
                .lines
                .iter()
                .filter_map(|line| line.audio_asset_id.clone())
                .collect::<Vec<_>>();
            let urls = load_image_urls(ids).await;
            Some(Ok((timings, urls)))
        }
    });
    let snapshot = data.read().clone();
    let (timings, urls, error) = match snapshot {
        None => {
            return rsx! { div { class: "panel", h2 { "Lignes audio" }, div { class: "loading-box", "Chargement…" } } }
        }
        Some(None) => {
            return rsx! { div { class: "panel", h2 { "Lignes audio" }, p { class: "muted text-sm", "Aucun épisode sélectionné." } } }
        }
        Some(Some(Err(error))) => {
            return rsx! { div { class: "panel", h2 { "Lignes audio" }, p { class: "error-text", "{error.message}" } } }
        }
        Some(Some(Ok((timings, urls)))) => (timings, urls, None::<String>),
    };
    let _ = error;
    let ep = episode_id.clone();

    rsx! {
        div { class: "panel",
            div { class: "mb-3 flex flex-wrap items-center justify-between gap-2",
                h2 { class: "flex items-center gap-2",
                    span { class: "text-accent", Icon { name: "wave", size: "16px".to_string() } }
                    "Lignes audio"
                }
                span { class: "muted text-xs", "{timings.lines.len()} ligne(s) · {format_duration(timings.total_duration_ms)}" }
            }
            if timings.lines.is_empty() {
                p { class: "muted text-sm", "Lancez la production pour générer la narration." }
            }
            div { class: "audio-lines",
                for line in timings.lines.iter() {
                    {
                        let line_id = line.line_id.clone();
                        let url = line.audio_asset_id.as_ref().and_then(|id| urls.get(id)).cloned();
                        let seed = line.text.clone();
                        let episode_for_line = ep.clone();
                        let duration = line.duration_ms;
                        rsx! {
                            Waveform {
                                key: "{line.line_id}",
                                url: url,
                                duration_ms: duration,
                                seed: seed,
                                busy: busy(),
                                on_regenerate: move |_| {
                                    let Some(ep) = episode_for_line.clone() else { return; };
                                    let id = line_id.clone();
                                    let mut busy = busy;
                                    let mut refresh = refresh;
                                    busy.set(true);
                                    spawn(async move {
                                        match api_client::voice_regenerate_line(ep, id, VoiceGenerateInput::default()).await {
                                            Ok(result) => {
                                                if result.failed > 0 && result.generated == 0 {
                                                    let detail = result.items.iter().find_map(|item| item.error.clone()).unwrap_or_default();
                                                    notify(ui, ToastKind::Error, format!("Régénération en échec : {detail}"));
                                                } else {
                                                    notify(ui, ToastKind::Success, "Ligne audio régénérée");
                                                }
                                                refresh.set(refresh() + 1);
                                            }
                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                        }
                                        busy.set(false);
                                    });
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ToolsPanel(
    project_id: String,
    episode_id: Option<String>,
    episode_title: String,
    episode: Option<ScriptEpisode>,
    platform_id: String,
    refresh: Signal<u32>,
) -> Element {
    let mut tab = use_signal(|| "jobs".to_string());
    let tabs = [
        ("jobs", "Jobs", "clock"),
        ("narration", "Narration", "mic"),
        ("lexique", "Lexique", "file"),
        ("audio", "Audio", "music"),
        ("qa", "QA", "shield"),
    ];
    rsx! {
        div { class: "panel",
            div { class: "tabs", role: "tablist", aria_label: "Outils de production",
                for (id, label, icon) in tabs {
                    button {
                        key: "{id}",
                        r#type: "button",
                        role: "tab",
                        aria_selected: if tab() == id { "true" } else { "false" },
                        class: if tab() == id { "tab tab-active" } else { "tab" },
                        onclick: move |_| tab.set(id.to_string()),
                        Icon { name: icon, size: "15px".to_string() }
                        " {label}"
                    }
                }
            }
            div { class: "tab-panel", role: "tabpanel",
                match tab().as_str() {
                    "jobs" => rsx! { JobsTab { project_id: project_id, episode_id: episode_id, episode_title: episode_title, platform_id: platform_id } },
                    "narration" => rsx! { NarrationTab { episode_id: episode_id, episode: episode, refresh: refresh } },
                    "lexique" => rsx! { LexiconTab { project_id: project_id, refresh: refresh } },
                    "audio" => rsx! { AudioTab { project_id: project_id, episode_id: episode_id, refresh: refresh } },
                    _ => rsx! { QaTab { episode_id: episode_id, platform_id: platform_id } },
                }
            }
        }
    }
}

#[component]
fn JobsTab(
    project_id: String,
    episode_id: Option<String>,
    episode_title: String,
    platform_id: String,
) -> Element {
    let ui = use_context::<AppUi>();
    let busy = use_signal(|| false);
    let progress = use_signal(String::new);
    let mut confirm = use_signal(|| false);

    rsx! {
        div { class: "flex flex-col gap-3",
            Button {
                variant: "primary".to_string(),
                icon: Some("play".to_string()),
                disabled: episode_id.is_none(),
                loading: busy(),
                onclick: move |_| confirm.set(true),
                "Lancer la production"
            }
            if !progress().is_empty() {
                div { class: "panel-flat", role: "status", aria_live: "polite",
                    span { class: "section-title", "Avancement" }
                    p { class: "text-sm", "{progress}" }
                }
            }
            JobQueue { project_id: Some(project_id.clone()) }
        }
        ConfirmDialog {
            open: confirm(),
            title: "Lancer la production ?".to_string(),
            description: Some("Narration Kokoro, storyboard, vignettes, bande son puis job de rendu pour la plateforme choisie.".to_string()),
            confirm_label: "Lancer".to_string(),
            on_cancel: move |_| confirm.set(false),
            on_confirm: move |_| {
                let Some(ep) = episode_id.clone() else { return; };
                let platforms = vec![platform_id.clone()];
                let mut busy = busy;
                let mut progress = progress;
                confirm.set(false);
                busy.set(true);
                spawn(async move {
                    match run_production(ui, ep, platforms, "synth".to_string(), progress).await {
                        Ok(_) => {}
                        Err(message) => {
                            progress.set(format!("Erreur : {message}"));
                            notify(ui, ToastKind::Error, message);
                        }
                    }
                    busy.set(false);
                });
            },
            p { class: "text-sm", "Épisode : " strong { "{episode_title}" } }
        }
    }
}

#[component]
fn NarrationTab(
    episode_id: Option<String>,
    episode: Option<ScriptEpisode>,
    refresh: Signal<u32>,
) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let busy_line = use_signal(|| None::<String>);
    let generating = use_signal(|| false);
    let episode_for_generate = episode_id.clone();

    let content = match episode {
        None => rsx! { p { class: "muted text-sm", "Aucun épisode sélectionné." } },
        Some(episode) => {
            let lines_count: usize = episode.scenes.iter().map(|scene| scene.lines.len()).sum();
            rsx! {
                div { class: "flex flex-col gap-3",
                    Button {
                        small: true,
                        variant: "primary".to_string(),
                        icon: Some("mic".to_string()),
                        loading: generating(),
                        disabled: episode_for_generate.is_none(),
                        onclick: move |_| {
                            let Some(ep) = episode_for_generate.clone() else { return; };
                            let mut generating = generating;
                            let mut refresh = refresh;
                            generating.set(true);
                            spawn(async move {
                                match api_client::voice_generate_episode(ep, VoiceGenerateInput::default()).await {
                                    Ok(result) => {
                                        if result.failed > 0 && result.generated == 0 {
                                            let detail = result.items.iter().find_map(|item| item.error.clone()).unwrap_or_default();
                                            notify(ui, ToastKind::Error, format!("Narration en échec : {detail}"));
                                        } else {
                                            notify(ui, ToastKind::Success, format!("{} ligne(s) générée(s), {} ignorée(s)", result.generated, result.skipped));
                                        }
                                        refresh.set(refresh() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                                generating.set(false);
                            });
                        },
                        "Générer la narration ({lines_count} ligne(s))"
                    }
                    for scene in episode.scenes.iter() {
                        for line in scene.lines.iter() {
                            {
                                let line_id = line.id.clone();
                                let line_text = line.text.clone();
                                let ready = line.audio_path.is_some();
                                let is_busy = busy_line() == Some(line.id.clone());
                                let ep_for_line = episode_id.clone();
                                rsx! {
                                    div { key: "{line.id}", class: "panel-flat",
                                        div { class: "flex items-center justify-between gap-2",
                                            span { class: "text-xs font-bold", "Plan {scene.position} · ligne {line.position}" }
                                            Chip { tone: if ready { "ok".to_string() } else { "warn".to_string() },
                                                if ready { "Prêt" } else { "À générer" }
                                            }
                                        }
                                        p { class: "mt-1 text-sm", "{line_text}" }
                                        Button {
                                            class: "mt-2".to_string(),
                                            small: true,
                                            variant: "ghost".to_string(),
                                            icon: Some("refresh".to_string()),
                                            loading: is_busy,
                                            disabled: generating() || busy_line().is_some(),
                                            onclick: move |_| {
                                                let Some(ep) = ep_for_line.clone() else { return; };
                                                let id = line_id.clone();
                                                let mut busy_line = busy_line;
                                                let mut refresh = refresh;
                                                busy_line.set(Some(id.clone()));
                                                spawn(async move {
                                                    match api_client::voice_regenerate_line(ep, id, VoiceGenerateInput::default()).await {
                                                        Ok(result) => {
                                                            if result.failed > 0 && result.generated == 0 {
                                                                let detail = result.items.iter().find_map(|item| item.error.clone()).unwrap_or_default();
                                                                notify(ui, ToastKind::Error, format!("Régénération en échec : {detail}"));
                                                            } else {
                                                                notify(ui, ToastKind::Success, "Ligne audio régénérée");
                                                            }
                                                            refresh.set(refresh() + 1);
                                                        }
                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                    }
                                                    busy_line.set(None);
                                                });
                                            },
                                            "Régénérer cette ligne"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    rsx! { {content} }
}

#[component]
fn LexiconTab(project_id: String, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let mut source = use_signal(String::new);
    let mut replacement = use_signal(String::new);
    let mut mode = use_signal(|| "orthographic".to_string());
    let mut preview_text = use_signal(String::new);
    let mut preview = use_signal(|| None::<PronunciationPreview>);
    let mut synth_url = use_signal(|| None::<String>);
    let preview_busy = use_signal(|| false);
    let synth_busy = use_signal(|| false);

    let pid_for_rules = project_id.clone();
    let rules = use_resource(move || {
        let _ = refresh();
        let pid = pid_for_rules.clone();
        async move { api_client::pronunciation_rules_list(pid).await }
    });
    let snapshot = rules.read().clone();
    let rules_error = match &snapshot {
        Some(Err(error)) => Some(error.message.clone()),
        _ => None,
    };
    let rule_list = match snapshot {
        Some(Ok(list)) => list,
        _ => Vec::new(),
    };

    let pid_add = project_id.clone();
    let pid_seed = project_id.clone();
    let pid_import = project_id.clone();
    let pid_export = project_id.clone();
    let pid_preview = project_id.clone();
    let pid_synth = project_id.clone();

    rsx! {
        div { class: "flex flex-col gap-3",
            p { class: "muted text-xs", "Réécriture orthographique et règles IPA (converties en phonèmes Kokoro pour la synthèse audio seulement)." }
            div { class: "lex-form",
                input {
                    class: "input",
                    placeholder: "corbeau",
                    aria_label: "Texte source",
                    value: "{source}",
                    oninput: move |event| source.set(event.value()),
                }
                input {
                    class: "input",
                    placeholder: "cor-beau",
                    aria_label: "Récriture",
                    value: "{replacement}",
                    oninput: move |event| replacement.set(event.value()),
                }
                select {
                    class: "select",
                    aria_label: "Mode",
                    value: "{mode}",
                    onchange: move |event| mode.set(event.value()),
                    option { value: "orthographic", "Orthographique" }
                    option { value: "ipa", "IPA (audio Kokoro)" }
                }
                Button {
                    small: true,
                    variant: "primary".to_string(),
                    icon: Some("plus".to_string()),
                    aria_label: Some("Ajouter au lexique".to_string()),
                    disabled: source().trim().is_empty() || replacement().trim().is_empty(),
                    onclick: move |_| {
                        let input = PronunciationRuleInput {
                            id: None,
                            source: source().trim().to_string(),
                            replacement: replacement().trim().to_string(),
                            mode: Some(mode()),
                        };
                        let pid = pid_add.clone();
                        let mut refresh = refresh;
                        spawn(async move {
                            match api_client::pronunciation_rule_save(pid, input).await {
                                Ok(_) => {
                                    source.set(String::new());
                                    replacement.set(String::new());
                                    refresh.set(refresh() + 1);
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                        });
                    },
                }
            }
            if let Some(error) = rules_error {
                p { class: "error-text", "{error}" }
            }
            ul { class: "flex flex-col gap-1", style: "list-style: none; padding: 0; margin: 0;",
                for rule in rule_list.iter() {
                    {
                        let del_id = rule.id.clone();
                        let pid_del = project_id.clone();
                        rsx! {
                            li { key: "{rule.id}", class: "lex-row",
                                span { class: "grow", "{rule.source} → {rule.replacement}" }
                                Chip { tone: if rule.mode == "ipa" { "accent".to_string() } else { "neutral".to_string() }, "{rule.mode}" }
                                Button {
                                    small: true,
                                    variant: "ghost".to_string(),
                                    icon: Some("x".to_string()),
                                    aria_label: Some("Supprimer l'entrée".to_string()),
                                    onclick: move |_| {
                                        let id = del_id.clone();
                                        let pid = pid_del.clone();
                                        let mut refresh = refresh;
                                        spawn(async move {
                                            match api_client::pronunciation_rule_delete(pid, id).await {
                                                Ok(_) => refresh.set(refresh() + 1),
                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                            }
                                        });
                                    },
                                }
                            }
                        }
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                Button {
                    small: true,
                    icon: Some("refresh".to_string()),
                    onclick: move |_| {
                        let pid = pid_seed.clone();
                        let mut refresh = refresh;
                        spawn(async move {
                            match api_client::pronunciation_rules_seed(pid).await {
                                Ok(_) => {
                                    notify(ui, ToastKind::Success, "Lexique initialisé avec les noms du conte");
                                    refresh.set(refresh() + 1);
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                        });
                    },
                    "Lexique par défaut"
                }
                Button {
                    small: true,
                    icon: Some("upload".to_string()),
                    onclick: move |_| {
                        let pid = pid_import.clone();
                        let mut refresh = refresh;
                        spawn(async move {
                            match crate::utils::pick_lexicon_file().await {
                                Ok(Some(text)) => {
                                    match api_client::pronunciation_lexicon_import(pid, text).await {
                                        Ok(_) => {
                                            notify(ui, ToastKind::Success, "Lexique importé");
                                            refresh.set(refresh() + 1);
                                        }
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                }
                                Ok(None) => {}
                                Err(message) => notify(ui, ToastKind::Error, message),
                            }
                        });
                    },
                    "Importer"
                }
                Button {
                    small: true,
                    icon: Some("download".to_string()),
                    onclick: move |_| {
                        let pid = pid_export.clone();
                        spawn(async move {
                            match api_client::pronunciation_lexicon_export(pid.clone()).await {
                                Ok(json) => download_text(&format!("{pid}-lexique.json"), &json, "application/json"),
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                        });
                    },
                    "Exporter"
                }
            }
            Field { label: "Aperçu", html_for: "lex-preview",
                textarea {
                    id: "lex-preview",
                    class: "textarea",
                    style: "min-height: 64px;",
                    placeholder: "Texte à tester avec le lexique…",
                    value: "{preview_text}",
                    oninput: move |event| preview_text.set(event.value()),
                }
            }
            div { class: "flex flex-wrap gap-2",
                Button {
                    small: true,
                    icon: Some("eye".to_string()),
                    loading: preview_busy(),
                    disabled: preview_text().trim().is_empty(),
                    onclick: move |_| {
                        let pid = pid_preview.clone();
                        let text = preview_text();
                        let mut preview_busy = preview_busy;
                        preview_busy.set(true);
                        spawn(async move {
                            match api_client::pronunciation_preview(pid, text).await {
                                Ok(result) => preview.set(Some(result)),
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            preview_busy.set(false);
                        });
                    },
                    "Aperçu du lexique"
                }
                Button {
                    small: true,
                    variant: "primary".to_string(),
                    icon: Some("play".to_string()),
                    loading: synth_busy(),
                    disabled: preview_text().trim().is_empty(),
                    onclick: move |_| {
                        let pid = pid_synth.clone();
                        let text = preview_text();
                        let mut synth_busy = synth_busy;
                        synth_busy.set(true);
                        spawn(async move {
                            let input = TtsSynthesizeInput {
                                project_id: Some(pid.clone()),
                                text,
                                ..Default::default()
                            };
                            match api_client::pronunciation_synthesize_preview(pid, input).await {
                                Ok(result) => {
                                    synth_url.set(Some(result.data_url));
                                    notify(ui, ToastKind::Success, "Aperçu audio Kokoro prêt");
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            synth_busy.set(false);
                        });
                    },
                    "Écouter (Kokoro)"
                }
            }
            if let Some(result) = preview() {
                div { class: "lex-preview",
                    p { class: "muted text-xs", "Original" }
                    p { "{result.original}" }
                    p { class: "muted text-xs mt-2", "Transformé" }
                    p { class: "font-semibold", "{result.transformed}" }
                    if !result.applied_rules.is_empty() {
                        p { class: "muted text-xs mt-2",
                            "Règles appliquées : "
                            {result.applied_rules.iter().map(|rule| format!("{} → {} ({})", rule.source, rule.replacement, rule.mode)).collect::<Vec<_>>().join(", ")}
                        }
                    }
                }
            }
            if let Some(url) = synth_url() {
                audio { controls: true, src: "{url}", style: "width: 100%;" }
            }
        }
    }
}

#[component]
fn AudioTab(project_id: String, episode_id: Option<String>, refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let mut preview_url = use_signal(|| None::<String>);
    let mut note = use_signal(|| None::<String>);
    let preview_busy = use_signal(|| false);
    let mix_busy = use_signal(|| false);

    let episode_for_soundtrack = episode_id.clone();
    let project_for_assets = project_id.clone();
    let soundtrack = use_resource(move || {
        let _ = refresh();
        let _ = ui.current_episode_id();
        let ep = episode_for_soundtrack.clone();
        async move {
            match ep {
                Some(ep) => Some(api_client::soundtrack_get(ep).await),
                None => None,
            }
        }
    });
    let audio_assets = use_resource(move || {
        let _ = refresh();
        let pid = project_for_assets.clone();
        async move { api_client::media_list(pid, Some("audio"), None).await }
    });
    let snapshot = soundtrack.read().clone();
    let assets_snapshot = audio_assets.read().clone();
    let asset_list: Vec<MediaAsset> = match assets_snapshot {
        Some(Ok(list)) => list
            .into_iter()
            .filter(|asset| asset.kind == "audio")
            .collect(),
        _ => Vec::new(),
    };
    let settings: Option<SoundtrackSettings> = match &snapshot {
        Some(Some(Ok(settings))) => Some(settings.clone()),
        _ => None,
    };
    let error_message = match &snapshot {
        Some(Some(Err(error))) => Some(error.message.clone()),
        _ => None,
    };
    if episode_id.is_none() {
        return rsx! { p { class: "muted text-sm", "Aucun épisode sélectionné." } };
    }
    let Some(settings) = settings else {
        return rsx! {
            if let Some(message) = error_message {
                p { class: "error-text", "{message}" }
            } else {
                div { class: "loading-box", "Chargement de la bande son…" }
            }
        };
    };
    let ep = episode_id.clone().unwrap_or_default();
    let ep_mode = ep.clone();
    let ep_asset = ep.clone();
    let ep_ducking = ep.clone();
    let ep_voice = ep.clone();
    let ep_music = ep.clone();
    let ep_fade_in = ep.clone();
    let ep_fade_out = ep.clone();
    let ep_preview = ep.clone();
    let ep_mix = ep.clone();
    let ep_import = ep.clone();
    let mode_for_select = settings.mode.clone();
    let asset_for_select = settings.asset_id.clone().unwrap_or_default();

    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "panel-flat",
                span { class: "section-title", "Normalisation" }
                p { class: "text-sm", "Loudnorm cible : " strong { "-16 LUFS" } " · true peak -1,5 dBTP" }
            }
            Field { label: "Mode de bande son", html_for: "audio-mode",
                select {
                    id: "audio-mode",
                    class: "select",
                    value: "{mode_for_select}",
                    onchange: move |event| save_soundtrack(ui, ep_mode.clone(), refresh, UpdateSoundtrackInput { mode: Some(event.value()), ..Default::default() }),
                    option { value: "none", selected: mode_for_select == "none", "Voix seule (sans musique)" }
                    option { value: "synth", selected: mode_for_select == "synth", "Nappe synthétique" }
                    if !asset_list.is_empty() {
                        option { value: "music", selected: mode_for_select == "music", "Musique importée" }
                    }
                }
            }
            if settings.mode == "music" || !asset_list.is_empty() {
                Field { label: "Piste musique", html_for: "audio-asset",
                    select {
                        id: "audio-asset",
                        class: "select",
                        value: "{asset_for_select}",
                        onchange: move |event| {
                            let value = event.value();
                            save_soundtrack(ui, ep_asset.clone(), refresh, UpdateSoundtrackInput {
                                mode: Some("music".to_string()),
                                asset_id: Some(value),
                                ..Default::default()
                            });
                        },
                        option { value: "", selected: asset_for_select.is_empty(), "Aucune piste" }
                        for asset in asset_list.iter() {
                            {
                                let label = asset.relative_path.rsplit('/').next().unwrap_or("audio").to_string();
                                rsx! {
                                    option {
                                        key: "{asset.id}",
                                        value: "{asset.id}",
                                        selected: asset.id == asset_for_select,
                                        "{label}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
            label { class: "inline-check",
                input {
                    r#type: "checkbox",
                    checked: settings.ducking,
                    onchange: move |event| save_soundtrack(ui, ep_ducking.clone(), refresh, UpdateSoundtrackInput { ducking: Some(event.checked()), ..Default::default() }),
                }
                "Ducking de la musique sous la voix"
            }
            Field { label: format!("Volume voix ({} dB)", settings.voice_volume_db), html_for: "audio-voice-vol",
                input {
                    id: "audio-voice-vol",
                    style: "width: 100%;",
                    r#type: "range",
                    min: "-30",
                    max: "6",
                    step: "0.5",
                    value: "{settings.voice_volume_db}",
                    onchange: move |event| {
                        if let Ok(value) = event.value().parse::<f64>() {
                            save_soundtrack(ui, ep_voice.clone(), refresh, UpdateSoundtrackInput { voice_volume_db: Some(value), ..Default::default() });
                        }
                    },
                }
            }
            Field { label: format!("Volume musique ({} dB)", settings.music_volume_db), html_for: "audio-music-vol",
                input {
                    id: "audio-music-vol",
                    style: "width: 100%;",
                    r#type: "range",
                    min: "-40",
                    max: "0",
                    step: "0.5",
                    value: "{settings.music_volume_db}",
                    onchange: move |event| {
                        if let Ok(value) = event.value().parse::<f64>() {
                            save_soundtrack(ui, ep_music.clone(), refresh, UpdateSoundtrackInput { music_volume_db: Some(value), ..Default::default() });
                        }
                    },
                }
            }
            div { class: "grid-two",
                Field { label: "Fondu entrant (ms)", html_for: "audio-fade-in",
                    input {
                        id: "audio-fade-in",
                        class: "input",
                        r#type: "number",
                        min: "0",
                        value: "{settings.fade_in_ms}",
                        onchange: move |event| {
                            if let Ok(value) = event.value().parse::<i64>() {
                                save_soundtrack(ui, ep_fade_in.clone(), refresh, UpdateSoundtrackInput { fade_in_ms: Some(value), ..Default::default() });
                            }
                        },
                    }
                }
                Field { label: "Fondu sortant (ms)", html_for: "audio-fade-out",
                    input {
                        id: "audio-fade-out",
                        class: "input",
                        r#type: "number",
                        min: "0",
                        value: "{settings.fade_out_ms}",
                        onchange: move |event| {
                            if let Ok(value) = event.value().parse::<i64>() {
                                save_soundtrack(ui, ep_fade_out.clone(), refresh, UpdateSoundtrackInput { fade_out_ms: Some(value), ..Default::default() });
                            }
                        },
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                Button {
                    small: true,
                    icon: Some("play".to_string()),
                    loading: preview_busy(),
                    onclick: move |_| {
                        let ep = ep_preview.clone();
                        let mut preview_busy = preview_busy;
                        preview_busy.set(true);
                        spawn(async move {
                            match api_client::soundtrack_preview(ep).await {
                                Ok(result) => preview_url.set(Some(result.data_url)),
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            preview_busy.set(false);
                        });
                    },
                    "Aperçu 15 s"
                }
                Button {
                    small: true,
                    variant: "primary".to_string(),
                    icon: Some("wave".to_string()),
                    loading: mix_busy(),
                    onclick: move |_| {
                        let ep = ep_mix.clone();
                        let mut mix_busy = mix_busy;
                        mix_busy.set(true);
                        spawn(async move {
                            match api_client::soundtrack_mix(ep).await {
                                Ok(result) => {
                                    let lufs = result.integrated_lufs.map(|v| format!(" · {v:.1} LUFS")).unwrap_or_default();
                                    let message = format!("Mix généré : {}{} ({})", result.relative_path, lufs, format_duration(result.duration_ms));
                                    note.set(Some(message.clone()));
                                    notify(ui, ToastKind::Success, "Bande son mixée");
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            mix_busy.set(false);
                        });
                    },
                    "Mixer la bande son"
                }
            }
            if let Some(message) = note() {
                p { class: "hint break-anywhere", "{message}" }
            }
            Button {
                small: true,
                icon: Some("upload".to_string()),
                onclick: move |_| {
                    let episode = ep_import.clone();
                    let mut refresh = refresh;
                    spawn(async move {
                        let picked = match api_client::dialog_pick_file("audio".to_string()).await {
                            Ok(path) => Ok(path),
                            Err(error) if error.code == "DESKTOP_ONLY" => {
                                crate::utils::stage_browser_file("audio/*").await
                            }
                            Err(error) => Err(error.message),
                        };
                        match picked {
                            Ok(Some(path)) => {
                                match api_client::soundtrack_import_music(episode, path.clone(), Some(true)).await {
                                    Ok(_) => {
                                        notify(ui, ToastKind::Success, "Musique importée dans la bande son");
                                        refresh.set(refresh() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                                if path.contains("/uploads/") {
                                    crate::utils::discard_staged_file(path).await;
                                }
                            }
                            Ok(None) => {}
                            Err(message) => notify(ui, ToastKind::Error, message),
                        }
                    });
                },
                "Importer une musique"
            }
            if let Some(url) = preview_url() {
                audio { controls: true, src: "{url}", style: "width: 100%;" }
            }
            p { class: "hint", "Dialogue natif en desktop, sélection de fichier dans le navigateur en web." }
        }
    }
}

fn save_soundtrack(
    ui: AppUi,
    episode_id: String,
    mut refresh: Signal<u32>,
    input: UpdateSoundtrackInput,
) {
    spawn(async move {
        match api_client::soundtrack_update(episode_id, input).await {
            Ok(_) => refresh.set(refresh() + 1),
            Err(error) => notify(ui, ToastKind::Error, error.message),
        }
    });
}

#[component]
fn QaTab(episode_id: Option<String>, platform_id: String) -> Element {
    let ui = use_context::<AppUi>();
    let mut report = use_signal(|| None::<RenderQaReport>);
    let loading = use_signal(|| false);
    let message = use_signal(|| None::<String>);
    let subtitle_note = use_signal(|| None::<String>);
    let ep_validate = episode_id.clone();
    let ep_subtitles = episode_id.clone();
    let platform_validate = platform_id.clone();
    let platform_subtitles = platform_id.clone();

    rsx! {
        div { class: "flex flex-col gap-3",
            div { class: "flex flex-wrap gap-2",
                Button {
                    small: true,
                    icon: Some("shield".to_string()),
                    loading: loading(),
                    disabled: ep_validate.is_none(),
                    onclick: move |_| {
                        let Some(ep) = ep_validate.clone() else { return; };
                        let platform = platform_validate.clone();
                        let mut loading = loading;
                        let mut message = message;
                        loading.set(true);
                        message.set(None);
                        spawn(async move {
                            match api_client::render_validate(ep, platform).await {
                                Ok(result) => report.set(Some(result)),
                                Err(error) => {
                                    message.set(Some(error.message.clone()));
                                    notify(ui, ToastKind::Error, error.message);
                                }
                            }
                            loading.set(false);
                        });
                    },
                    "Valider le rendu"
                }
                Button {
                    small: true,
                    icon: Some("file".to_string()),
                    disabled: ep_subtitles.is_none(),
                    onclick: move |_| {
                        let Some(ep) = ep_subtitles.clone() else { return; };
                        let platform = platform_subtitles.clone();
                        let mut subtitle_note = subtitle_note;
                        spawn(async move {
                            match api_client::subtitles_generate(ep, Some(platform)).await {
                                Ok(result) => {
                                    let text = format!("{} événement(s) · {}", result.events.len(), result.relative_path);
                                    subtitle_note.set(Some(text));
                                    notify(ui, ToastKind::Success, "Sous-titres générés");
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                        });
                    },
                    "Générer les sous-titres"
                }
            }
            if let Some(note) = subtitle_note() {
                p { class: "hint break-anywhere", "{note}" }
            }
            QaPanel { report: report(), loading: loading(), message: message() }
        }
    }
}

fn output_mime(file_name: &str) -> &'static str {
    match file_name.rsplit_once('.').map(|(_, extension)| extension) {
        Some("mp4") => "video/mp4",
        Some("wav") => "audio/wav",
        Some("ass") => "text/plain;charset=utf-8",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

#[component]
fn RenderDialog(project_id: String, episode_id: Option<String>, platform_id: String) -> Element {
    let ui = use_context::<AppUi>();
    let mut preview = use_signal(|| None::<Result<RenderPreview, String>>);
    let preview_busy = use_signal(|| false);
    let mut qa = use_signal(|| None::<RenderQaReport>);
    let qa_loading = use_signal(|| false);
    let qa_message = use_signal(|| None::<String>);
    let render_busy = use_signal(|| false);
    let mut tick = use_signal(|| 0u32);
    let mut files_tick = use_signal(|| 0u32);

    let episode_for_files = episode_id.clone();
    let files = use_resource(move || {
        let _ = files_tick();
        let episode = episode_for_files.clone();
        async move {
            match episode {
                Some(episode) => api_client::render_outputs_list(episode).await,
                None => Ok(Vec::new()),
            }
        }
    });
    let files_snapshot = files.read().clone();
    let episode_for_download = episode_id.clone().unwrap_or_default();

    let episode_for_data = episode_id.clone();
    let project_for_data = project_id.clone();
    let data = use_resource(move || {
        let _ = tick();
        let _ = ui.current_episode_id();
        let ep = episode_for_data.clone();
        let pid = project_for_data.clone();
        async move {
            let ep = ep?;
            let storyboard = match api_client::storyboard_get(ep).await {
                Ok(storyboard) => storyboard,
                Err(error) => return Some(Err(error)),
            };
            let ids = storyboard
                .shots
                .iter()
                .filter_map(|shot| shot.image_asset_id.clone())
                .collect::<Vec<_>>();
            let urls = load_image_urls(ids).await;
            let animation = api_client::project_animation_get(pid).await.ok();
            let template = animation
                .and_then(|value| value.preset)
                .map(|preset| preset.subtitle_template)
                .unwrap_or_else(|| "base".to_string());
            Some(Ok((storyboard, urls, template)))
        }
    });
    let snapshot = data.read().clone();
    let (plans, template) = match snapshot {
        Some(Some(Ok((storyboard, urls, template)))) => {
            (build_preview_plans(&storyboard.shots, &urls), template)
        }
        _ => (Vec::new(), "base".to_string()),
    };
    let preview_snapshot = preview().clone();
    let ep_render = episode_id.clone();
    let ep_preview = episode_id.clone();
    let ep_qa = episode_id.clone();
    let platform_render = platform_id.clone();
    let platform_preview = platform_id.clone();
    let platform_qa = platform_id.clone();
    let project_for_queue = project_id.clone();

    rsx! {
        div { class: "render-modal-grid",
            VideoPreview916 { plans: plans, template: template, show_safe_zone: true }
            div { class: "flex flex-col gap-3",
                p { class: "muted text-sm", "1080×1920 · 30 fps · H.264/AAC · faststart" }
                div { class: "button-row",
                    Button {
                        variant: "primary".to_string(),
                        icon: Some("film".to_string()),
                        loading: render_busy(),
                        disabled: ep_render.is_none(),
                        onclick: move |_| {
                            let Some(episode) = ep_render.clone() else { return; };
                            let platform = platform_render.clone();
                            let mut render_busy = render_busy;
                            render_busy.set(true);
                            spawn(async move {
                                match api_client::render_start(RenderInput {
                                    episode_id: episode,
                                    platform_preset_ids: Some(vec![platform]),
                                    include_subtitles: Some(true),
                                }).await {
                                    Ok(job) => {
                                        notify(ui, ToastKind::Success, format!("Rendu lancé (job {})", job.id.chars().take(8).collect::<String>()));
                                        tick.set(tick() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                                render_busy.set(false);
                            });
                        },
                        "Lancer le rendu"
                    }
                    Button {
                        small: true,
                        icon: Some("eye".to_string()),
                        loading: preview_busy(),
                        disabled: ep_preview.is_none(),
                        onclick: move |_| {
                            let Some(episode) = ep_preview.clone() else { return; };
                            let platform = platform_preview.clone();
                            let mut preview_busy = preview_busy;
                            preview_busy.set(true);
                            spawn(async move {
                                let result = api_client::render_preview(episode, platform).await.map_err(|error| error.message);
                                preview.set(Some(result));
                                preview_busy.set(false);
                            });
                        },
                        "Aperçu 15 s"
                    }
                    Button {
                        small: true,
                        icon: Some("shield".to_string()),
                        loading: qa_loading(),
                        disabled: ep_qa.is_none(),
                        onclick: move |_| {
                            let Some(episode) = ep_qa.clone() else { return; };
                            let platform = platform_qa.clone();
                            let mut qa_loading = qa_loading;
                            let mut qa_message = qa_message;
                            qa_loading.set(true);
                            qa_message.set(None);
                            spawn(async move {
                                match api_client::render_validate(episode, platform).await {
                                    Ok(result) => qa.set(Some(result)),
                                    Err(error) => {
                                        qa_message.set(Some(error.message.clone()));
                                        notify(ui, ToastKind::Error, error.message);
                                    }
                                }
                                qa_loading.set(false);
                            });
                        },
                        "Valider QA"
                    }
                }
                if let Some(result) = preview_snapshot {
                    match result {
                        Ok(result) => rsx! {
                            video { controls: true, src: "{result.data_url}", class: "video-preview", aria_label: "Aperçu vidéo 15 secondes" }
                        },
                        Err(message) => rsx! {
                            p { class: "hint", "Aperçu indisponible : {message}" }
                        },
                    }
                }
                QaPanel { report: qa(), loading: qa_loading(), message: qa_message() }
                div { class: "panel-flat",
                    div { class: "mb-2 flex items-center justify-between gap-2",
                        span { class: "section-title", "Fichiers générés" }
                        Button {
                            small: true,
                            variant: "ghost".to_string(),
                            icon: Some("refresh".to_string()),
                            onclick: move |_| files_tick.set(files_tick() + 1),
                            "Actualiser"
                        }
                    }
                    match files_snapshot {
                        None => rsx! { p { class: "muted text-sm", "Chargement des fichiers…" } },
                        Some(Err(error)) => rsx! { p { class: "error-text", "{error.message}" } },
                        Some(Ok(list)) if list.is_empty() => rsx! {
                            p { class: "muted text-sm", "Aucun fichier rendu pour cet épisode. Lancez le rendu puis actualisez." }
                        },
                        Some(Ok(list)) => rsx! {
                            div { class: "flex flex-col gap-2",
                                for file in list.iter() {
                                    {
                                        let file_name = file.file_name.clone();
                                        let mime = output_mime(&file.file_name);
                                        let episode = episode_for_download.clone();
                                        rsx! {
                                            div { key: "{file.file_name}", class: "flex flex-wrap items-center gap-2 text-sm",
                                                span { class: "font-semibold break-anywhere", "{file.file_name}" }
                                                Chip { {file.kind.clone()} }
                                                if let Some(slug) = file.platform_slug.clone() {
                                                    Chip { {slug} }
                                                }
                                                span { class: "muted text-xs ml-auto", {format_bytes(file.bytes)} }
                                                Button {
                                                    small: true,
                                                    variant: "ghost".to_string(),
                                                    icon: Some("download".to_string()),
                                                    disabled: episode.is_empty(),
                                                    onclick: move |_| {
                                                        let file_name = file_name.clone();
                                                        let episode = episode.clone();
                                                        spawn(async move {
                                                            match api_client::render_output_transfer(episode, file_name).await {
                                                                Ok(transfer) => {
                                                                    download_base64(&transfer.file_name, &transfer.data_base64, mime);
                                                                    notify(ui, ToastKind::Success, "Téléchargement préparé");
                                                                }
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                    "Télécharger"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        },
                    }
                }
                JobQueue { project_id: Some(project_for_queue.clone()), compact: true }
            }
        }
    }
}
