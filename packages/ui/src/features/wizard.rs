use dioxus::prelude::*;

use api::models::{
    CreateLineInput, CreateProjectInput, CreateSceneInput, EpisodeImageRequest, RenderInput,
    RenderPreview, RenderQaReport, ScriptEpisode, ScriptSplitInput, UpdateEpisodeInput,
    UpdateLineInput, UpdateProjectAnimationInput, UpdateProjectInput, UpdateStylePresetInput,
};

use crate::api_client;
use crate::components::{
    Button, Chip, ConfirmDialog, EmptyState, Field, JobQueue, MediaThumb, QaPanel, Stepper,
    VideoPreview916,
};
use crate::features::common::{
    build_preview_plans, load_image_urls, resolve_episode_id, run_production,
};
use crate::state::{notify, set_current_episode, set_current_project, AppUi, ToastKind};
use crate::utils::{format_duration, pick_text_file};
use crate::Route;

const STEPS: [&str; 6] = [
    "Cadrage",
    "Source",
    "Scénario",
    "Storyboard",
    "Production",
    "Rendu",
];

#[component]
pub fn WizardPage() -> Element {
    let ui = use_context::<AppUi>();
    let navigator = use_navigator();

    let mut step = use_signal(|| 0usize);
    let project_id = use_signal(|| None::<String>);
    let mut title = use_signal(String::new);
    let mut source = use_signal(String::new);
    let mut platforms = use_signal(|| vec!["platform-tiktok".to_string()]);
    let mut style_id = use_signal(String::new);
    let mut style_prompt = use_signal(String::new);
    let mut voice_id = use_signal(String::new);
    let mut animation_id = use_signal(String::new);
    let mut music_mode = use_signal(|| "synth".to_string());
    let mut duration_target = use_signal(|| 30i64);
    let mut selected_episode = use_signal(|| 0usize);
    let refresh = use_signal(|| 0u32);
    let busy = use_signal(|| false);
    let mut error_msg = use_signal(|| None::<String>);
    let mut confirm = use_signal(|| None::<String>);

    let styles = use_resource(|| async { api_client::style_presets_list().await });
    let platform_presets = use_resource(|| async { api_client::platform_presets_list().await });
    let animations = use_resource(|| async { api_client::animation_presets_list().await });
    let voices = use_resource(|| async { api_client::voice_profiles_list(None).await });

    let script = use_resource(move || {
        let _ = refresh();
        let pid = project_id();
        async move {
            match pid {
                Some(id) => Some(api_client::script_get(id).await),
                None => None,
            }
        }
    });

    let styles_list = match &*styles.read() {
        Some(Ok(list)) => list.clone(),
        _ => Vec::new(),
    };
    let platform_list = match &*platform_presets.read() {
        Some(Ok(list)) => list.clone(),
        _ => Vec::new(),
    };
    let animations_list = match &*animations.read() {
        Some(Ok(list)) => list.clone(),
        _ => Vec::new(),
    };
    let voices_list = match &*voices.read() {
        Some(Ok(list)) => list.clone(),
        _ => Vec::new(),
    };

    let effective_style_id = if style_id().is_empty() {
        styles_list
            .first()
            .map(|style| style.id.clone())
            .unwrap_or_default()
    } else {
        style_id()
    };
    let effective_voice_id = if voice_id().is_empty() {
        voices_list
            .first()
            .map(|voice| voice.id.clone())
            .unwrap_or_default()
    } else {
        voice_id()
    };
    let effective_animation_id = if animation_id().is_empty() {
        animations_list
            .first()
            .map(|animation| animation.id.clone())
            .unwrap_or_default()
    } else {
        animation_id()
    };
    let subtitle_template = animations_list
        .iter()
        .find(|preset| preset.id == effective_animation_id)
        .map(|preset| preset.subtitle_template.clone())
        .unwrap_or_else(|| "base".to_string());

    let script_snapshot = script.read().clone();
    let mut episodes: Vec<ScriptEpisode> = Vec::new();
    let mut script_error: Option<String> = None;
    let mut script_loading = false;
    match script_snapshot {
        None => script_loading = project_id().is_some(),
        Some(Some(Err(error))) => script_error = Some(error.message),
        Some(Some(Ok(manifest))) => episodes = manifest.episodes,
        _ => {}
    }
    let selected = selected_episode().min(episodes.len().saturating_sub(1));
    let active_episode_id = resolve_episode_id(
        &episodes,
        episodes.get(selected).map(|episode| episode.id.as_str()),
    );
    let active_episode_title = episodes
        .get(selected)
        .map(|episode| episode.title.clone())
        .unwrap_or_default();

    let source_len = source().chars().count();
    let can_advance = match step() {
        0 => !title().trim().is_empty(),
        1 => source_len >= 20,
        2 => !episodes.is_empty(),
        3 => active_episode_id.is_some(),
        _ => true,
    };

    let selected_platforms: Vec<(String, String)> = platforms()
        .iter()
        .map(|id| {
            let name = platform_list
                .iter()
                .find(|preset| &preset.id == id)
                .map(|preset| preset.name.clone())
                .unwrap_or_else(|| id.clone());
            (id.clone(), name)
        })
        .collect();

    let style_id_for_project = effective_style_id.clone();
    let voice_id_for_project = effective_voice_id.clone();
    let animation_id_for_project = effective_animation_id.clone();
    let style_prompt_default = styles_list
        .iter()
        .find(|style| style.id == style_id_for_project)
        .map(|style| style.prompt_prefix.clone())
        .unwrap_or_default();
    let style_prompt_original = style_prompt_default.clone();
    let mut create_or_update_project = move || {
        if busy() {
            return;
        }
        let name = title().trim().to_string();
        if name.is_empty() {
            error_msg.set(Some("Le titre du projet est requis.".to_string()));
            return;
        }
        let mut error_msg = error_msg;
        let mut busy = busy;
        let mut project_id = project_id;
        let mut step = step;
        let mut refresh = refresh;
        let style_id_value = style_id_for_project.clone();
        let style_prompt_value = {
            let current = style_prompt();
            if current.trim().is_empty() {
                style_prompt_default.clone()
            } else {
                current
            }
        };
        let voice_value = voice_id_for_project.clone();
        let animation_value = animation_id_for_project.clone();
        let platform_ids = platforms();
        let first_platform = platform_ids.first().cloned();
        let existing_id = project_id();
        let original_style_prompt = style_prompt_original.clone();
        busy.set(true);
        error_msg.set(None);
        spawn(async move {
            let result: Result<(), api::error::ApiError> = async {
                if !style_id_value.is_empty()
                    && !style_prompt_value.trim().is_empty()
                    && style_prompt_value.trim() != original_style_prompt.trim()
                {
                    api_client::style_preset_update(
                        style_id_value.clone(),
                        UpdateStylePresetInput {
                            prompt_prefix: Some(style_prompt_value.trim().to_string()),
                            ..Default::default()
                        },
                    )
                    .await?;
                }
                let id = match existing_id {
                    Some(id) => id,
                    None => {
                        let created = api_client::project_create(CreateProjectInput {
                            name: name.clone(),
                            description: Some("Créé avec l'assistant".to_string()),
                            language: Some("fr".to_string()),
                            source_text: None,
                        })
                        .await?;
                        let id = created.id;
                        project_id.set(Some(id.clone()));
                        set_current_project(ui, Some(id.clone()));
                        id
                    }
                };
                api_client::project_update(
                    id.clone(),
                    UpdateProjectInput {
                        name: Some(name.clone()),
                        style_preset_id: if style_id_value.is_empty() {
                            None
                        } else {
                            Some(style_id_value.clone())
                        },
                        platform_preset_id: first_platform.clone(),
                        voice_profile_id: if voice_value.is_empty() {
                            None
                        } else {
                            Some(voice_value.clone())
                        },
                        ..Default::default()
                    },
                )
                .await?;
                if !animation_value.is_empty() {
                    api_client::project_animation_update(
                        id.clone(),
                        UpdateProjectAnimationInput {
                            animation_preset_id: Some(animation_value.clone()),
                            scenes: None,
                        },
                    )
                    .await?;
                }
                Ok(())
            }
            .await;
            busy.set(false);
            match result {
                Ok(()) => {
                    error_msg.set(None);
                    refresh.set(refresh() + 1);
                    step.set(1);
                    notify(
                        ui,
                        ToastKind::Success,
                        format!("Cadrage enregistré pour « {name} »"),
                    );
                }
                Err(error) => {
                    error_msg.set(Some(error.message.clone()));
                    notify(ui, ToastKind::Error, error.message);
                }
            }
        });
    };

    let mut save_source = move || {
        if source().chars().count() < 20 {
            error_msg.set(Some(
                "Ajoutez au moins 20 caractères de texte source.".to_string(),
            ));
            return;
        }
        let Some(id) = project_id() else {
            error_msg.set(Some("Créez d'abord le cadrage du projet.".to_string()));
            return;
        };
        let text = source();
        let mut error_msg = error_msg;
        let mut busy = busy;
        let mut step = step;
        let mut refresh = refresh;
        busy.set(true);
        spawn(async move {
            match api_client::project_update(
                id,
                UpdateProjectInput {
                    source_text: Some(text),
                    ..Default::default()
                },
            )
            .await
            {
                Ok(_) => {
                    error_msg.set(None);
                    refresh.set(refresh() + 1);
                    step.set(2);
                }
                Err(error) => {
                    error_msg.set(Some(error.message.clone()));
                    notify(ui, ToastKind::Error, error.message);
                }
            }
            busy.set(false);
        });
    };

    let mut next = move || {
        if !can_advance {
            error_msg.set(Some(
                "Complétez cette étape avant de continuer.".to_string(),
            ));
            return;
        }
        match step() {
            0 => create_or_update_project(),
            1 => save_source(),
            2 => {
                error_msg.set(None);
                step.set(3);
            }
            3 => {
                error_msg.set(None);
                step.set(4);
            }
            4 => {
                error_msg.set(None);
                step.set(5);
            }
            _ => {}
        }
    };

    let studio_episode_id = active_episode_id.clone();
    let open_studio = move |_| {
        if let Some(id) = project_id() {
            set_current_project(ui, Some(id));
            set_current_episode(ui, studio_episode_id.clone());
            navigator.push(Route::Studio {});
        }
    };

    let confirm_kind = confirm();
    let current_step = step();
    let episode_key = active_episode_id.clone().unwrap_or_default();
    let busy_value = busy();
    let error_value = error_msg();
    let styles_for_select = styles_list.clone();
    let words = source().split_whitespace().count();
    let speech_sec = ((words as f64) / 2.5).round() as i64;

    rsx! {
        div { class: "page-narrow",
            div { class: "wizard-head",
                div {
                    h1 { "Assistant de création" }
                    p { class: "subtitle", "Du récit à l'épisode vertical, sans quitter cet appareil." }
                }
                div { class: "button-row",
                    Button {
                        variant: "ghost".to_string(),
                        icon: Some("grid".to_string()),
                        onclick: move |_| {
                            navigator.push(Route::Dashboard {});
                        },
                        "Tableau de bord"
                    }
                    Button {
                        variant: "primary".to_string(),
                        icon: Some("film".to_string()),
                        disabled: project_id().is_none(),
                        onclick: open_studio,
                        "Enregistrer dans l'atelier"
                    }
                }
            }

            div { class: "panel wizard-steps",
                Stepper {
                    steps: STEPS.iter().map(|label| label.to_string()).collect(),
                    current: current_step,
                    on_select: move |index: usize| {
                        if index <= step() || can_advance {
                            error_msg.set(None);
                            step.set(index);
                        }
                    },
                }
            }

            if let Some(message) = error_value {
                p { class: "error-banner", role: "alert", "{message}" }
            }

            div { class: "card wizard-card",
                if current_step == 0 {
                    div { class: "animate-in",
                        h2 { class: "mb-1", "1. Cadrage" }
                        p { class: "muted text-sm mb-5", "Définissez le format, le style et les options de production." }
                        div { class: "wizard-grid",
                            div { class: "wizard-col",
                                Field { label: "Titre du projet", html_for: "wiz-title",
                                    input {
                                        id: "wiz-title",
                                        class: "input",
                                        placeholder: "Ex. Le Corbeau et le Renard",
                                        value: "{title}",
                                        oninput: move |event| title.set(event.value()),
                                    }
                                }
                                fieldset {
                                    legend { class: "label", "Plateformes (plusieurs possibles)" }
                                    div { class: "platform-options",
                                        for preset in platform_list.iter() {
                                            {
                                                let preset_id = preset.id.clone();
                                                let checked = platforms().contains(&preset_id);
                                                let preset_id_toggle = preset_id.clone();
                                                let name = preset.name.clone();
                                                rsx! {
                                                    label {
                                                        key: "{preset.id}",
                                                        class: if checked { "platform-option platform-option-selected" } else { "platform-option" },
                                                        input {
                                                            r#type: "checkbox",
                                                            checked: checked,
                                                            onchange: move |event| {
                                                                let id = preset_id_toggle.clone();
                                                                let mut current = platforms();
                                                                if event.checked() {
                                                                    if !current.contains(&id) {
                                                                        current.push(id);
                                                                    }
                                                                } else {
                                                                    current.retain(|item| item != &id);
                                                                }
                                                                platforms.set(current);
                                                            },
                                                        }
                                                        "{name}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Field { label: "Durée cible par épisode (indicatif)", html_for: "wiz-duration",
                                    hint: Some("Le découpage réel suit les durées de narration ; la cible reste une indication d’assistant.".to_string()),
                                    div { class: "button-row", id: "wiz-duration",
                                        for d in [15i64, 30, 60, 90] {
                                            Button {
                                                key: "{d}",
                                                small: true,
                                                variant: if duration_target() == d { "primary".to_string() } else { "default".to_string() },
                                                onclick: move |_| duration_target.set(d),
                                                "{d} s"
                                            }
                                        }
                                    }
                                }
                                Field { label: "Style visuel", html_for: "wiz-style",
                                    select {
                                        id: "wiz-style",
                                        class: "select",
                                        value: "{effective_style_id}",
                                        onchange: move |event| {
                                            let value = event.value();
                                            let prompt = styles_for_select
                                                .iter()
                                                .find(|style| style.id == value)
                                                .map(|style| style.prompt_prefix.clone())
                                                .unwrap_or_default();
                                            style_id.set(value);
                                            style_prompt.set(prompt);
                                        },
                                        for style in styles_list.iter() {
                                            option {
                                                key: "{style.id}",
                                                value: "{style.id}",
                                                selected: style.id == effective_style_id,
                                                "{style.name}"
                                            }
                                        }
                                    }
                                }
                                Field { label: "Phrase de style (éditable)", html_for: "wiz-style-prompt",
                                    input {
                                        id: "wiz-style-prompt",
                                        class: "input",
                                        value: "{style_prompt}",
                                        placeholder: styles_list.iter().find(|style| style.id == effective_style_id).map(|style| style.prompt_prefix.clone()).unwrap_or_default(),
                                        oninput: move |event| style_prompt.set(event.value()),
                                    }
                                }
                            }
                            div { class: "wizard-col",
                                Field { label: "Animation", html_for: "wiz-animation",
                                    select {
                                        id: "wiz-animation",
                                        class: "select",
                                        value: "{effective_animation_id}",
                                        onchange: move |event| animation_id.set(event.value()),
                                        for preset in animations_list.iter() {
                                            option {
                                                key: "{preset.id}",
                                                value: "{preset.id}",
                                                selected: preset.id == effective_animation_id,
                                                "{preset.name}"
                                            }
                                        }
                                    }
                                    if let Some(preset) = animations_list.iter().find(|preset| preset.id == effective_animation_id) {
                                        span { class: "hint", "{preset.description}" }
                                    }
                                }
                                Field { label: "Voix", html_for: "wiz-voice",
                                    select {
                                        id: "wiz-voice",
                                        class: "select",
                                        value: "{effective_voice_id}",
                                        onchange: move |event| voice_id.set(event.value()),
                                        for profile in voices_list.iter() {
                                            option {
                                                key: "{profile.id}",
                                                value: "{profile.id}",
                                                selected: profile.id == effective_voice_id,
                                                "{profile.name}"
                                            }
                                        }
                                    }
                                    if let Some(profile) = voices_list.iter().find(|profile| profile.id == effective_voice_id) {
                                        span { class: "hint",
                                            if profile.provider_id.as_deref() == Some("local-kokoro") {
                                                "Kokoro local hors ligne — 0 €"
                                            } else {
                                                "Fournisseur cloud — coût selon votre provider"
                                            }
                                        }
                                    }
                                }
                                Field { label: "Musique", html_for: "wiz-music",
                                    select {
                                        id: "wiz-music",
                                        class: "select",
                                        value: "{music_mode}",
                                        onchange: move |event| music_mode.set(event.value()),
                                        option { value: "synth", "Nappe synthétique douce" }
                                        option { value: "none", "Sans musique" }
                                    }
                                }
                                div { class: "estimate",
                                    span { class: "section-title", "Estimation" }
                                    div { class: "estimate-grid",
                                        span { class: "muted", "Voix" }
                                        span { "~{speech_sec} s de lecture" }
                                        span { class: "muted", "Texte source" }
                                        span { "{words} mots" }
                                        span { class: "muted", "Cible par épisode" }
                                        span { "{duration_target} s (indicatif)" }
                                        span { class: "muted", "Rendu" }
                                        span { "1080×1920 · 30 fps · H.264/AAC" }
                                    }
                                    p { class: "hint", "Les durées réelles dépendent de la synthèse et des fournisseurs configurés." }
                                }
                            }
                        }
                    }
                } else if current_step == 1 {
                    div { class: "animate-in",
                        h2 { class: "mb-1", "2. Source du récit" }
                        p { class: "muted text-sm mb-5", "Collez votre conte ou importez un fichier .txt / .md." }
                        Field { label: "Texte source", html_for: "wiz-source",
                            hint: Some("Minimum 20 caractères. Le découpage est délégué au fournisseur texte configuré (fallback multi-parties).".to_string()),
                            textarea {
                                id: "wiz-source",
                                class: "textarea source-text",
                                placeholder: "Il était une fois…",
                                value: "{source}",
                                oninput: move |event| source.set(event.value()),
                            }
                        }
                        div { class: "mt-4 flex flex-wrap items-center gap-3",
                            Button {
                                icon: Some("upload".to_string()),
                                onclick: move |_| {
                                    spawn(async move {
                                        if let Some(text) = pick_text_file().await {
                                            let trimmed = text.trim();
                                            if trimmed.is_empty() {
                                                notify(ui, ToastKind::Error, "Fichier vide");
                                            } else {
                                                source.set(text);
                                                notify(ui, ToastKind::Success, "Texte chargé");
                                            }
                                        }
                                    });
                                },
                                "Importer un fichier"
                            }
                            div { class: "source-stats ml-auto",
                                span { strong { "{source_len}" } " " span { class: "muted", "caractères" } }
                                span { strong { "{words}" } " " span { class: "muted", "mots" } }
                                span { strong { "~{speech_sec} s" } " " span { class: "muted", "de lecture" } }
                            }
                        }
                    }
                } else if current_step == 2 {
                    div { class: "animate-in",
                        div { class: "flex flex-wrap items-center justify-between gap-3 mb-4",
                            div {
                                h2 { "3. Scénario" }
                                p { class: "muted text-sm", "Épisodes, scènes et lignes générés par le LLM, entièrement éditables." }
                            }
                            Button {
                                variant: "primary".to_string(),
                                icon: Some("sparkles".to_string()),
                                loading: busy_value,
                                onclick: move |_| confirm.set(Some("script".to_string())),
                                if episodes.is_empty() { "Générer le scénario" } else { "Régénérer" }
                            }
                        }
                        if script_loading {
                            div { class: "loading-box", "Chargement du scénario…" }
                        } else if let Some(message) = script_error.clone() {
                            div { class: "error-banner", role: "alert", "Impossible de charger le scénario : {message}" }
                        } else if episodes.is_empty() {
                            EmptyState {
                                icon: "sparkles".to_string(),
                                title: "Aucun scénario".to_string(),
                                description: "Générez un scénario à partir du texte source. Un conte long sera découpé en plusieurs épisodes pour couvrir toute l’histoire.".to_string(),
                                action: rsx! {
                                    Button {
                                        variant: "primary".to_string(),
                                        icon: Some("sparkles".to_string()),
                                        onclick: move |_| confirm.set(Some("script".to_string())),
                                        "Générer le scénario"
                                    }
                                },
                            }
                        } else {
                            div { class: "flex flex-col gap-4",
                                div { class: "flex flex-wrap items-center gap-2",
                                    Chip { tone: "accent".to_string(), "{episodes.len()} épisode(s)" }
                                    Chip { tone: "neutral".to_string(), "{episodes.iter().map(|ep| ep.scenes.len()).sum::<usize>()} scène(s)" }
                                    Chip { tone: "neutral".to_string(), "{episodes.iter().flat_map(|ep| ep.scenes.iter()).map(|scene| scene.lines.len()).sum::<usize>()} ligne(s)" }
                                }
                                for (ep_index, episode) in episodes.iter().enumerate() {
                                    {
                                        let episode_id = episode.id.clone();
                                        let title_value = episode.title.clone();
                                        let ep_summary = episode.summary.clone().unwrap_or_default();
                                        let scenes = episode.scenes.clone();
                                        let episode_id_add_line = episode.id.clone();
                                        let episode_id_add_scene = episode.id.clone();
                                        rsx! {
                                            section { key: "{episode.id}", class: "episode-card",
                                                div { class: "episode-head",
                                                    Chip { tone: "accent".to_string(), "Épisode {ep_index + 1}" }
                                                    input {
                                                        class: "input",
                                                        style: "max-width: 420px;",
                                                        value: "{title_value}",
                                                        aria_label: "Titre de l'épisode",
                                                        onchange: move |event| {
                                                            let id = episode_id.clone();
                                                            let value = event.value();
                                                            let mut refresh = refresh;
                                                            spawn(async move {
                                                                match api_client::episode_update(id, UpdateEpisodeInput { title: Some(value), ..Default::default() }).await {
                                                                    Ok(_) => refresh.set(refresh() + 1),
                                                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                }
                                                            });
                                                        },
                                                    }
                                                    span { class: "muted text-xs ml-auto", "{scenes.len()} scènes · {format_duration(episode.estimated_duration_ms)}" }
                                                }
                                                if !ep_summary.is_empty() {
                                                    p { class: "muted text-xs mb-2", "{ep_summary}" }
                                                }
                                                ol { class: "episode-lines",
                                                    for scene in scenes.iter() {
                                                        {
                                                            let scene_id = scene.id.clone();
                                                            let scene_id_for_line = scene.id.clone();
                                                            let episode_id_add_line = episode_id_add_line.clone();
                                                            let scene_title = scene.title.clone();
                                                            let scene_desc = scene.description.clone().unwrap_or_default();
                                                            let lines = scene.lines.clone();
                                                            rsx! {
                                                                li { key: "{scene.id}", class: "panel-flat",
                                                                    div { class: "flex flex-wrap items-center gap-2 mb-2",
                                                                        span { class: "line-index", "{scene.position}" }
                                                                        input {
                                                                            class: "input",
                                                                            style: "max-width: 260px;",
                                                                            value: "{scene_title}",
                                                                            aria_label: "Titre de la scène",
                                                                            onchange: move |event| {
                                                                                let id = scene_id.clone();
                                                                                let value = event.value();
                                                                                let mut refresh = refresh;
                                                                                spawn(async move {
                                                                                    match api_client::scene_update(id, api::models::UpdateSceneInput { title: Some(value), ..Default::default() }).await {
                                                                                        Ok(_) => refresh.set(refresh() + 1),
                                                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                                    }
                                                                                });
                                                                            },
                                                                        }
                                                                        span { class: "muted text-xs truncate", "{scene_desc}" }
                                                                    }
                                                                    ol { class: "episode-lines",
                                                                        for line in lines.iter() {
                                                                            {
                                                                                let line_id_update = line.id.clone();
                                                                                let line_id_delete = line.id.clone();
                                                                                let text = line.text.clone();
                                                                                rsx! {
                                                                                    li { key: "{line.id}", class: "line-row",
                                                                                        span { class: "line-index", "{line.position}" }
                                                                                        textarea {
                                                                                            class: "textarea line-textarea",
                                                                                            value: "{text}",
                                                                                            aria_label: format!("Texte de la ligne {}", line.position),
                                                                                            onchange: move |event| {
                                                                                                let id = line_id_update.clone();
                                                                                                let value = event.value();
                                                                                                let mut refresh = refresh;
                                                                                                spawn(async move {
                                                                                                    match api_client::line_update(id, UpdateLineInput { text: Some(value), ..Default::default() }).await {
                                                                                                        Ok(_) => refresh.set(refresh() + 1),
                                                                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                                                    }
                                                                                                });
                                                                                            },
                                                                                        }
                                                                                        span { class: "muted text-xs", "{format_duration(line.duration_ms)}" }
                                                                                        Button {
                                                                                            variant: "ghost".to_string(),
                                                                                            small: true,
                                                                                            icon: Some("trash".to_string()),
                                                                                            aria_label: Some("Supprimer la ligne".to_string()),
                                                                                            onclick: move |_| {
                                                                                                let id = line_id_delete.clone();
                                                                                                let mut refresh = refresh;
                                                                                                spawn(async move {
                                                                                                    match api_client::line_delete(id).await {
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
                                                                    Button {
                                                                        class: "mt-2".to_string(),
                                                                        small: true,
                                                                        variant: "ghost".to_string(),
                                                                        icon: Some("plus".to_string()),
                                                                        onclick: move |_| {
                                                                            let episode_id = episode_id_add_line.clone();
                                                                            let scene_id = scene_id_for_line.clone();
                                                                            let mut refresh = refresh;
                                                                            spawn(async move {
                                                                                match api_client::line_create(CreateLineInput {
                                                                                    episode_id,
                                                                                    scene_id: Some(scene_id),
                                                                                    text: "Nouvelle ligne de narration".to_string(),
                                                                                    speaker_character_id: None,
                                                                                }).await {
                                                                                    Ok(_) => refresh.set(refresh() + 1),
                                                                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                                }
                                                                            });
                                                                        },
                                                                        "Ajouter une ligne"
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                Button {
                                                    class: "mt-3".to_string(),
                                                    small: true,
                                                    variant: "ghost".to_string(),
                                                    icon: Some("plus".to_string()),
                                                    onclick: move |_| {
                                                        let episode_id = episode_id_add_scene.clone();
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::scene_create(CreateSceneInput {
                                                                episode_id,
                                                                title: "Nouvelle scène".to_string(),
                                                                description: Some("Description de la scène".to_string()),
                                                            }).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                    "Ajouter une scène"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if current_step == 3 {
                    div { class: "animate-in",
                        h2 { class: "mb-1", "4. Storyboard" }
                        p { class: "muted text-sm mb-4", "Plans calculés selon la durée audio : un plan toutes les 3,6 s." }
                        div { class: "flex flex-wrap gap-2 mb-4",
                            for (index, episode) in episodes.iter().enumerate() {
                                Button {
                                    key: "{episode.id}",
                                    small: true,
                                    variant: if index == selected { "primary".to_string() } else { "default".to_string() },
                                    onclick: move |_| selected_episode.set(index),
                                    "{index + 1}. {episode.title}"
                                }
                            }
                        }
                        if let Some(episode_id) = active_episode_id.clone() {
                            StoryboardStep { key: "{episode_id}", episode_id: episode_id }
                        } else {
                            p { class: "muted text-sm", "Générez d'abord un scénario." }
                        }
                    }
                } else if current_step == 4 {
                    div { class: "animate-in",
                        h2 { class: "mb-1", "5. Production" }
                        p { class: "muted text-sm mb-4", "Narration Kokoro → storyboard → vignettes (lots de 3) → bande son -16 LUFS → job de rendu ffmpeg." }
                        ProductionStep {
                            project_id: project_id(),
                            episode_id: active_episode_id.clone(),
                            episode_title: active_episode_title.clone(),
                            platform_ids: platforms(),
                            music_mode: music_mode(),
                        }
                    }
                } else {
                    div { class: "animate-in",
                        h2 { class: "mb-1", "6. Rendu & QA" }
                        p { class: "muted text-sm mb-4", "Aperçu 9:16, sous-titres ASS, rendu 1080×1920 et validation QA réelle." }
                        div { class: "flex flex-wrap gap-2 mb-4",
                            for (index, episode) in episodes.iter().enumerate() {
                                Button {
                                    key: "{episode.id}",
                                    small: true,
                                    variant: if index == selected { "primary".to_string() } else { "default".to_string() },
                                    onclick: move |_| selected_episode.set(index),
                                    "{index + 1}. {episode.title}"
                                }
                            }
                        }
                        RenderStep {
                            key: "{episode_key}",
                            project_id: project_id(),
                            episode_id: active_episode_id.clone(),
                            platform_id: platforms().first().cloned().unwrap_or_else(|| "platform-tiktok".to_string()),
                            platform_ids: platforms(),
                            platform_names: selected_platforms.iter().map(|(_, name)| name.clone()).collect(),
                            subtitle_template: subtitle_template.clone(),
                        }
                    }
                }
            }

            div { class: "wizard-nav",
                Button {
                    icon: Some("left".to_string()),
                    disabled: current_step == 0 || busy_value,
                    onclick: move |_| {
                        error_msg.set(None);
                        step.set(step().saturating_sub(1));
                    },
                    "Précédent"
                }
                span { class: "muted text-xs", "Étape {current_step + 1} sur {STEPS.len()}" }
                Button {
                    variant: "primary".to_string(),
                    icon: Some("right".to_string()),
                    disabled: current_step == STEPS.len() - 1 || !can_advance || busy_value,
                    loading: busy_value,
                    onclick: move |_| next(),
                    "Suivant"
                }
            }

            ConfirmDialog {
                open: confirm_kind.is_some(),
                title: if confirm_kind.as_deref() == Some("pipeline") { "Lancer la production ?".to_string() } else { "Générer le scénario ?".to_string() },
                description: Some(if confirm_kind.as_deref() == Some("pipeline") {
                    "La narration, le storyboard, les images, la bande son et le rendu seront exécutés dans l'ordre. Les erreurs éventuelles s'affichent sans masquer les étapes réussies.".to_string()
                } else {
                    "Le découpage actuel sera remplacé par une génération LLM à partir du texte source. Les scènes et lignes existantes seront supprimées.".to_string()
                }),
                confirm_label: if confirm_kind.as_deref() == Some("pipeline") { "Lancer".to_string() } else { "Générer".to_string() },
                on_cancel: move |_| confirm.set(None),
                on_confirm: move |_| {
                    let kind = confirm().unwrap_or_default();
                    confirm.set(None);
                    if kind == "script" {
                        let Some(id) = project_id() else { return; };
                        let mut busy = busy;
                        let mut refresh = refresh;
                        let mut error_msg = error_msg;
                        let mut selected_episode = selected_episode;
                        let text = source();
                        busy.set(true);
                        error_msg.set(None);
                        spawn(async move {
                            match api_client::script_split_text(ScriptSplitInput {
                                project_id: id.clone(),
                                text: Some(text),
                                provider_id: None,
                                model: None,
                            })
                            .await
                            {
                                Ok(manifest) => {
                                    let count = manifest.episodes.len();
                                    selected_episode.set(0);
                                    refresh.set(refresh() + 1);
                                    notify(ui, ToastKind::Success, format!("{count} épisode(s) généré(s)"));
                                }
                                Err(error) => {
                                    let message = format!("{} — configurez un fournisseur texte dans Réglages → Fournisseurs IA.", error.message);
                                    error_msg.set(Some(message.clone()));
                                    notify(ui, ToastKind::Error, message);
                                }
                            }
                            busy.set(false);
                        });
                    }
                },
                if confirm_kind.as_deref() == Some("pipeline") {
                    p { class: "text-sm",
                        "Épisode : " strong { "{active_episode_title}" }
                    }
                } else {
                    p { class: "text-sm", "Les épisodes existants seront remplacés." }
                }
            }
        }
    }
}

#[component]
fn StoryboardStep(episode_id: String) -> Element {
    let ui = use_context::<AppUi>();
    let tick = use_signal(|| 0u32);
    let busy = use_signal(|| false);
    let episode_for_data = episode_id.clone();
    let storyboard = use_resource(move || {
        let _ = tick();
        let id = episode_for_data.clone();
        async move { api_client::storyboard_get(id).await }
    });
    let snapshot = storyboard.read().clone();
    let episode_for_generate = episode_id.clone();
    let episode_for_images = episode_id.clone();
    let (shots, error) = match snapshot {
        None => {
            return rsx! { div { class: "loading-box", "Chargement du storyboard…" } };
        }
        Some(Err(err)) => (Vec::new(), Some(err.message)),
        Some(Ok(result)) => (result.shots, None),
    };

    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "flex flex-wrap items-center gap-2",
                Button {
                    icon: Some("grid".to_string()),
                    loading: busy(),
                    onclick: move |_| {
                        let id = episode_for_generate.clone();
                        let mut busy = busy;
                        let mut tick = tick;
                        busy.set(true);
                        spawn(async move {
                            match api_client::storyboard_generate(id).await {
                                Ok(result) => {
                                    notify(ui, ToastKind::Success, format!("{} plan(s) généré(s)", result.shots.len()));
                                    tick.set(tick() + 1);
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            busy.set(false);
                        });
                    },
                    if shots.is_empty() { "Générer le storyboard" } else { "Recalculer le storyboard" }
                }
                Button {
                    variant: "primary".to_string(),
                    icon: Some("image".to_string()),
                    disabled: shots.is_empty(),
                    loading: busy(),
                    onclick: move |_| {
                        let id = episode_for_images.clone();
                        let mut busy = busy;
                        let mut tick = tick;
                        busy.set(true);
                        spawn(async move {
                            match api_client::storyboard_generate_episode_images(id, EpisodeImageRequest::default()).await {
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
                                }
                                Err(error) => notify(ui, ToastKind::Error, error.message),
                            }
                            busy.set(false);
                        });
                    },
                    "Générer les vignettes"
                }
                span { class: "muted text-xs ml-auto", "{shots.len()} plan(s)" }
            }
            if let Some(message) = error {
                div { class: "error-banner", role: "alert", "{message}" }
            }
            if shots.is_empty() {
                EmptyState {
                    icon: "image".to_string(),
                    title: "Storyboard vide".to_string(),
                    description: "Calculez les plans à partir des lignes et de leurs durées, puis générez les vignettes par lots de 3.".to_string(),
                }
            } else {
                div { class: "shot-grid",
                    for shot in shots.iter() {
                        {
                            let image_asset = shot.image_asset_id.clone();
                            let duration = shot.duration_ms as f64 / 1000.0;
                            rsx! {
                                div { key: "{shot.id}", class: "shot-card",
                                    if let Some(asset_id) = image_asset {
                                        MediaThumb { asset_id: asset_id, class: "storyboard-thumb".to_string(), alt: format!("Plan {}", shot.position) }
                                    } else {
                                        div { class: "shot-thumb-empty", "À générer" }
                                    }
                                    div { class: "shot-meta",
                                        span { class: "font-semibold", "Plan {shot.position}" }
                                        span { class: "muted", "{duration:.1} s" }
                                    }
                                    p { class: "muted text-xs mt-1", "{shot.description}" }
                                    if shot.needs_regeneration {
                                        div { class: "mt-1", Chip { tone: "warn".to_string(), "À régénérer" } }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ProductionStep(
    project_id: Option<String>,
    episode_id: Option<String>,
    episode_title: String,
    platform_ids: Vec<String>,
    music_mode: String,
) -> Element {
    let ui = use_context::<AppUi>();
    let busy = use_signal(|| false);
    let progress = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    let episode_for_confirm = episode_id.clone();
    let episode_missing = episode_id.is_none();
    let project_for_queue = project_id.clone();

    rsx! {
        div { class: "flex flex-col gap-4",
            div { class: "flex flex-wrap items-center gap-3",
                Button {
                    variant: "primary".to_string(),
                    icon: Some("play".to_string()),
                    disabled: episode_missing,
                    loading: busy(),
                    onclick: move |_| confirm.set(true),
                    "Lancer la production"
                }
                span { class: "muted text-xs", "Annulation du rendu possible dans la file de jobs." }
            }
            if !progress().is_empty() {
                div { class: "panel-flat", role: "status", aria_live: "polite",
                    span { class: "section-title", "Avancement" }
                    p { class: "text-sm", "{progress}" }
                }
            }
            JobQueue { project_id: project_for_queue }
        }
        ConfirmDialog {
            open: confirm(),
            title: "Lancer la production ?".to_string(),
            description: Some("Narration Kokoro, storyboard, vignettes, bande son puis job de rendu : chaque étape peut échouer sans perdre les précédentes.".to_string()),
            confirm_label: "Lancer".to_string(),
            on_cancel: move |_| confirm.set(false),
            on_confirm: move |_| {
                confirm.set(false);
                if busy() {
                    return;
                }
                let Some(ep) = episode_for_confirm.clone() else { return; };
                let platforms = platform_ids.clone();
                let music = music_mode.clone();
                let mut busy = busy;
                let mut progress = progress;
                busy.set(true);
                spawn(async move {
                    match run_production(ui, ep, platforms, music, progress).await {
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
fn RenderStep(
    project_id: Option<String>,
    episode_id: Option<String>,
    platform_id: String,
    platform_ids: Vec<String>,
    platform_names: Vec<String>,
    subtitle_template: String,
) -> Element {
    let ui = use_context::<AppUi>();
    let mut tick = use_signal(|| 0u32);
    let mut preview = use_signal(|| None::<Result<RenderPreview, String>>);
    let preview_busy = use_signal(|| false);
    let qa = use_signal(|| None::<RenderQaReport>);
    let qa_loading = use_signal(|| false);
    let qa_message = use_signal(|| None::<String>);
    let subtitle_note = use_signal(|| None::<String>);
    let render_busy = use_signal(|| false);

    let episode_for_data = episode_id.clone();
    let data = use_resource(move || {
        let _ = tick();
        let ep = episode_for_data.clone();
        async move {
            let ep_id = ep?;
            match api_client::storyboard_get(ep_id).await {
                Ok(storyboard) => {
                    let ids = storyboard
                        .shots
                        .iter()
                        .filter_map(|shot| shot.image_asset_id.clone())
                        .collect::<Vec<_>>();
                    let urls = load_image_urls(ids).await;
                    Some(Ok::<_, api::error::ApiError>((storyboard, urls)))
                }
                Err(error) => Some(Err(error)),
            }
        }
    });
    let snapshot = data.read().clone();
    let (plans, storyboard_error) = match snapshot {
        None => (Vec::new(), None),
        Some(None) => (Vec::new(), Some("Aucun épisode sélectionné".to_string())),
        Some(Some(Err(error))) => (Vec::new(), Some(error.message)),
        Some(Some(Ok((storyboard, urls)))) => (build_preview_plans(&storyboard.shots, &urls), None),
    };

    let preview_snapshot = preview().clone();
    let qa_snapshot = qa();
    let episode_missing = episode_id.is_none();
    let ep_render = episode_id.clone();
    let ep_preview = episode_id.clone();
    let ep_subs = episode_id.clone();
    let ep_qa = episode_id.clone();
    let platform_preview = platform_id.clone();
    let platform_subs = platform_id.clone();
    let platform_qa = platform_id.clone();
    let qa_loading_value = qa_loading();
    let preview_busy_value = preview_busy();
    let render_busy_value = render_busy();

    rsx! {
        div { class: "flex flex-col gap-4",
            if let Some(message) = storyboard_error {
                div { class: "error-banner", role: "alert", "{message}" }
            }
            div { class: "wizard-grid wizard-grid-3",
                VideoPreview916 {
                    plans: plans,
                    template: subtitle_template,
                    show_safe_zone: true,
                }
                div { class: "flex flex-col gap-4",
                    div { class: "panel-flat",
                        span { class: "section-title", "Variantes de plateforme" }
                        ul { class: "variant-list",
                            for name in platform_names.iter() {
                                li { key: "{name}",
                                    span { "{name}" }
                                    Chip { tone: "ok".to_string(), "1080×1920 · 30 fps · H.264/AAC" }
                                }
                            }
                        }
                    }
                    div { class: "button-row",
                        Button {
                            variant: "primary".to_string(),
                            icon: Some("film".to_string()),
                            loading: render_busy_value,
                            disabled: episode_missing,
                            onclick: move |_| {
                                let Some(ep) = ep_render.clone() else { return; };
                                let platforms = if platform_ids.is_empty() { None } else { Some(platform_ids.clone()) };
                                let mut render_busy = render_busy;
                                render_busy.set(true);
                                spawn(async move {
                                    match api_client::render_start(RenderInput {
                                        episode_id: ep,
                                        platform_preset_ids: platforms,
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
                            icon: Some("eye".to_string()),
                            loading: preview_busy_value,
                            disabled: episode_missing,
                            onclick: move |_| {
                                let Some(ep) = ep_preview.clone() else { return; };
                                let platform = platform_preview.clone();
                                let mut preview_busy = preview_busy;
                                preview_busy.set(true);
                                spawn(async move {
                                    let result = api_client::render_preview(ep, platform).await
                                        .map_err(|error| error.message);
                                    preview.set(Some(result));
                                    preview_busy.set(false);
                                });
                            },
                            "Aperçu 15 s"
                        }
                        Button {
                            icon: Some("file".to_string()),
                            disabled: episode_missing,
                            onclick: move |_| {
                                let Some(ep) = ep_subs.clone() else { return; };
                                let platform = platform_subs.clone();
                                let mut subtitle_note = subtitle_note;
                                spawn(async move {
                                    match api_client::subtitles_generate(ep, Some(platform)).await {
                                        Ok(result) => {
                                            let message = format!("{} événement(s) · {}", result.events.len(), result.relative_path);
                                            subtitle_note.set(Some(message.clone()));
                                            notify(ui, ToastKind::Success, format!("Sous-titres générés : {message}"));
                                        }
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                });
                            },
                            "Générer les sous-titres"
                        }
                    }
                    if let Some(note) = subtitle_note() {
                        p { class: "hint", "{note}" }
                    }
                    if let Some(result) = preview_snapshot {
                        match result {
                            Ok(result) => rsx! {
                                video {
                                    controls: true,
                                    src: "{result.data_url}",
                                    class: "video-preview",
                                    aria_label: "Aperçu vidéo 15 secondes",
                                }
                            },
                            Err(message) => rsx! {
                                p { class: "hint", "Aperçu indisponible : {message}. Lancez d'abord un rendu." }
                            },
                        }
                    }
                }
            }
            div { class: "panel",
                div { class: "flex flex-wrap items-center justify-between gap-2 mb-3",
                    h3 { "Contrôle QA du rendu" }
                    Button {
                        small: true,
                        icon: Some("shield".to_string()),
                        loading: qa_loading_value,
                        disabled: episode_missing,
                        onclick: move |_| {
                            let Some(ep) = ep_qa.clone() else { return; };
                            let platform = platform_qa.clone();
                            let mut qa_loading = qa_loading;
                            let mut qa = qa;
                            let mut qa_message = qa_message;
                            qa_loading.set(true);
                            qa_message.set(None);
                            spawn(async move {
                                match api_client::render_validate(ep, platform).await {
                                    Ok(report) => qa.set(Some(report)),
                                    Err(error) => {
                                        qa_message.set(Some(error.message.clone()));
                                        notify(ui, ToastKind::Error, error.message);
                                    }
                                }
                                qa_loading.set(false);
                            });
                        },
                        "Valider le rendu"
                    }
                }
                QaPanel { report: qa_snapshot, loading: qa_loading(), message: qa_message() }
            }
            JobQueue { project_id: project_id, compact: true }
        }
    }
}
