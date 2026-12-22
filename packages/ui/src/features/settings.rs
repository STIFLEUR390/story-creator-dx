use std::collections::HashMap;

use dioxus::prelude::*;

use api::models::{
    BinariesDiagnostic, CreateProviderInput, CreateStylePresetInput, ProviderConfig,
    ProviderModels, SystemDiagnostic, UpdateProviderInput, UpdateStylePresetInput,
};

use crate::api_client;
use crate::components::{Button, Chip, ConfirmDialog, Field, Icon, Modal, ProgressBar};
use crate::state::{
    notify, set_animations_enabled, set_notifications_enabled, set_theme, AppUi, ToastKind,
};
use crate::utils::{apply_motion, apply_theme, format_bytes, truncate};

#[component]
pub fn SettingsPage() -> Element {
    let mut tab = use_signal(|| "providers".to_string());
    let refresh = use_signal(|| 0u32);
    let mut about_open = use_signal(|| false);

    let tabs = [
        ("providers", "Fournisseurs IA", "key"),
        ("styles", "Styles", "sparkles"),
        ("voices", "Voix", "mic"),
        ("platforms", "Plateformes", "monitor"),
        ("preferences", "Préférences", "sliders"),
        ("diagnostics", "Diagnostics", "shield"),
    ];

    rsx! {
        div { class: "page-narrow",
            div { class: "mb-6",
                h1 { "Réglages" }
                p { class: "subtitle", "Tout est stocké localement. Les clés restent dans le keyring système et ne quittent jamais l’appareil." }
            }
            div { class: "settings-grid",
                nav { class: "panel settings-nav", aria_label: "Catégories de réglages",
                    for (id, label, icon) in tabs {
                        button {
                            key: "{id}",
                            r#type: "button",
                            class: if tab() == id { "tab tab-active" } else { "tab" },
                            aria_current: if tab() == id { Some("page".to_string()) } else { None },
                            onclick: move |_| tab.set(id.to_string()),
                            Icon { name: icon, size: "16px".to_string() }
                            span { "{label}" }
                        }
                    }
                }
                div { class: "panel settings-panel",
                    match tab().as_str() {
                        "providers" => rsx! { ProvidersTab { refresh: refresh } },
                        "styles" => rsx! { StylesTab { refresh: refresh } },
                        "voices" => rsx! { VoicesTab { refresh: refresh } },
                        "platforms" => rsx! { PlatformsTab { refresh: refresh } },
                        "preferences" => rsx! { PreferencesTab {} },
                        _ => rsx! { DiagnosticsTab {} },
                    }
                }
            }
            div { class: "mt-5 flex justify-end",
                Button {
                    variant: "ghost".to_string(),
                    icon: Some("info".to_string()),
                    onclick: move |_| about_open.set(true),
                    "À propos et licences"
                }
            }
        }
        Modal {
            open: about_open(),
            title: "À propos".to_string(),
            on_close: move |()| about_open.set(false),
            p { class: "about-text",
                "Story Creator — application local-first de création d’épisodes vidéo verticaux 9:16 (Dioxus 0.7, Rust fullstack, SQLite, Kokoro local, ffmpeg)."
            }
            p { class: "muted text-xs mt-3",
                "Aucune donnée n’est envoyée sans action explicite. Les clés API sont stockées dans le keyring du système et exclues des exports, des manifests et des logs. Licences tierces : voir docs/LICENSES.md."
            }
        }
    }
}

#[component]
fn ProvidersTab(refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let keys = use_signal(HashMap::<String, String>::new);
    let tests = use_signal(HashMap::<String, String>::new);
    let mut confirm_delete = use_signal(|| None::<ProviderConfig>);
    let mut confirm_reset = use_signal(|| false);

    let providers = use_resource(move || {
        let _ = refresh();
        async move { api_client::providers_list().await }
    });
    let snapshot = providers.read().clone();

    let content = match snapshot {
        None => rsx! { div { class: "loading-box", "Chargement des fournisseurs…" } },
        Some(Err(error)) => rsx! {
            div { class: "error-banner", role: "alert", "Impossible de charger les fournisseurs : {error.message}" }
        },
        Some(Ok(list)) => {
            let next_priority = list.iter().map(|p| p.priority).max().unwrap_or(100) + 10;
            rsx! {
                div { class: "animate-in",
                    h2 { "Fournisseurs IA" }
                    p { class: "subtitle mb-5", "Profils OpenAI-like : URL, modèles texte/image/TTS, priorité et activation sont éditables. Aucune URL n’est figée." }
                    div { class: "provider-list",
                        for provider in list.iter() {
                            {
                                let id_name = provider.id.clone();
                                let id_base = provider.id.clone();
                                let id_priority = provider.id.clone();
                                let id_enabled = provider.id.clone();
                                let id_models_text = provider.id.clone();
                                let id_models_image = provider.id.clone();
                                let id_models_tts = provider.id.clone();
                                let id_key_save = provider.id.clone();
                                let id_key_delete = provider.id.clone();
                                let id_test = provider.id.clone();
                                let id_default = provider.id.clone();
                                let p_models_text = provider.clone();
                                let p_models_image = provider.clone();
                                let p_models_tts = provider.clone();
                                let p_key = provider.clone();
                                let p_delete = provider.clone();
                                let test_value = tests.read().get(&provider.id).cloned();
                                let key_value = keys.read().get(&provider.id).cloned().unwrap_or_default();
                                let is_local = provider.kind == "local-kokoro";
                                rsx! {
                                    div { key: "{provider.id}", class: "provider-card",
                                        div { class: "flex flex-wrap items-center gap-2",
                                            strong { "{provider.name}" }
                                            Chip { tone: if provider.enabled { "ok".to_string() } else { "neutral".to_string() },
                                                if provider.enabled { "Actif" } else { "Désactivé" }
                                            }
                                            Chip { tone: "accent".to_string(), "{provider.kind}" }
                                            if provider.is_default {
                                                Chip { tone: "ok".to_string(), "Défaut" }
                                            }
                                            if provider.has_api_key {
                                                Chip { tone: "ok".to_string(), "Clé configurée" }
                                            }
                                            span { class: "muted text-xs ml-auto", "Priorité {provider.priority}" }
                                        }
                                        div { class: "provider-fields",
                                            Field { label: format!("Nom ({})", provider.id), html_for: format!("prov-name-{}", provider.id),
                                                input {
                                                    id: "prov-name-{provider.id}",
                                                    class: "input",
                                                    value: "{provider.name}",
                                                    onchange: move |event| {
                                                        let value = event.value();
                                                        let id = id_name.clone();
                                                        let input = UpdateProviderInput { name: Some(value), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                            }
                                            Field { label: format!("URL de base ({})", provider.id), html_for: format!("prov-url-{}", provider.id),
                                                input {
                                                    id: "prov-url-{provider.id}",
                                                    class: "input",
                                                    disabled: is_local,
                                                    value: "{provider.base_url}",
                                                    onchange: move |event| {
                                                        let value = event.value();
                                                        let id = id_base.clone();
                                                        let input = UpdateProviderInput { base_url: Some(value), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                            }
                                        }
                                        div { class: "provider-models",
                                            Field { label: "Modèles texte (virgules)", html_for: format!("prov-mt-{}", provider.id),
                                                input {
                                                    id: "prov-mt-{provider.id}",
                                                    class: "input",
                                                    value: "{p_models_text.models.text.join(\", \")}",
                                                    onchange: move |event| {
                                                        let models = ProviderModels { text: split_list(&event.value()), ..p_models_text.models.clone() };
                                                        let id = id_models_text.clone();
                                                        let input = UpdateProviderInput { models: Some(models), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                            }
                                            Field { label: "Modèles image (virgules)", html_for: format!("prov-mi-{}", provider.id),
                                                input {
                                                    id: "prov-mi-{provider.id}",
                                                    class: "input",
                                                    value: "{p_models_image.models.image.join(\", \")}",
                                                    onchange: move |event| {
                                                        let models = ProviderModels { image: split_list(&event.value()), ..p_models_image.models.clone() };
                                                        let id = id_models_image.clone();
                                                        let input = UpdateProviderInput { models: Some(models), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                            }
                                            Field { label: "Modèles TTS (virgules)", html_for: format!("prov-tts-{}", provider.id),
                                                input {
                                                    id: "prov-tts-{provider.id}",
                                                    class: "input",
                                                    value: "{p_models_tts.models.tts.join(\", \")}",
                                                    onchange: move |event| {
                                                        let models = ProviderModels { tts: split_list(&event.value()), ..p_models_tts.models.clone() };
                                                        let id = id_models_tts.clone();
                                                        let input = UpdateProviderInput { models: Some(models), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                            }
                                        }
                                        div { class: "mt-2 flex flex-wrap items-center gap-4",
                                            label { class: "inline-check",
                                                input {
                                                    r#type: "checkbox",
                                                    checked: provider.enabled,
                                                    onchange: move |event| {
                                                        let enabled = event.checked();
                                                        let id = id_enabled.clone();
                                                        let input = UpdateProviderInput { enabled: Some(enabled), ..Default::default() };
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_update(id, input).await {
                                                                Ok(_) => refresh.set(refresh() + 1),
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                }
                                                "Activer ce profil"
                                            }
                                            label { class: "inline-check",
                                                "Priorité "
                                                input {
                                                    class: "input input-sm",
                                                    style: "width: 84px;",
                                                    r#type: "number",
                                                    min: "0",
                                                    max: "10000",
                                                    value: "{provider.priority}",
                                                    onchange: move |event| {
                                                        if let Ok(priority) = event.value().parse::<i64>() {
                                                            let id = id_priority.clone();
                                                            let input = UpdateProviderInput { priority: Some(priority), ..Default::default() };
                                                            let mut refresh = refresh;
                                                            spawn(async move {
                                                                match api_client::provider_update(id, input).await {
                                                                    Ok(_) => refresh.set(refresh() + 1),
                                                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                                                }
                                                            });
                                                        }
                                                    },
                                                }
                                            }
                                            if !provider.is_default {
                                                Button {
                                                    small: true,
                                                    icon: Some("check".to_string()),
                                                    onclick: move |_| {
                                                        let id = id_default.clone();
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_set_default(id).await {
                                                                Ok(_) => {
                                                                    notify(ui, ToastKind::Success, "Fournisseur défini par défaut");
                                                                    refresh.set(refresh() + 1);
                                                                }
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                    "Définir par défaut"
                                                }
                                            }
                                            Button {
                                                small: true,
                                                variant: "danger".to_string(),
                                                icon: Some("trash".to_string()),
                                                onclick: move |_| confirm_delete.set(Some(p_delete.clone())),
                                                "Supprimer"
                                            }
                                        }
                                        if !is_local {
                                            div { class: "provider-key-row",
                                                input {
                                                    class: "input",
                                                    r#type: "password",
                                                    autocomplete: "off",
                                                    placeholder: if provider.has_api_key { "Nouvelle clé API (jamais affichée)" } else { "Clé API (stockée dans le keyring)" },
                                                    value: "{key_value}",
                                                    oninput: move |event| {
                                                        let id = p_key.id.clone();
                                                        let value = event.value();
                                                        let mut keys = keys;
                                                        keys.write().insert(id, value);
                                                    },
                                                }
                                                Button {
                                                    small: true,
                                                    disabled: key_value.is_empty(),
                                                    onclick: move |_| {
                                                        let Some(value) = keys.read().get(&id_key_save).cloned() else { return; };
                                                        if value.trim().is_empty() {
                                                            return;
                                                        }
                                                        let id = id_key_save.clone();
                                                        let mut keys = keys;
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_set_api_key(id.clone(), value).await {
                                                                Ok(_) => {
                                                                    keys.write().remove(&id);
                                                                    notify(ui, ToastKind::Success, "Clé enregistrée dans le keyring (masquée)");
                                                                    refresh.set(refresh() + 1);
                                                                }
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                    "Enregistrer la clé"
                                                }
                                                Button {
                                                    small: true,
                                                    variant: "ghost".to_string(),
                                                    disabled: !provider.has_api_key,
                                                    icon: Some("trash".to_string()),
                                                    onclick: move |_| {
                                                        let id = id_key_delete.clone();
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            match api_client::provider_delete_api_key(id).await {
                                                                Ok(_) => {
                                                                    notify(ui, ToastKind::Info, "Clé supprimée");
                                                                    refresh.set(refresh() + 1);
                                                                }
                                                                Err(error) => notify(ui, ToastKind::Error, error.message),
                                                            }
                                                        });
                                                    },
                                                    "Supprimer la clé"
                                                }
                                            }
                                            div { class: "mt-2 flex flex-wrap items-center gap-2",
                                                Button {
                                                    small: true,
                                                    icon: Some("plug".to_string()),
                                                    onclick: move |_| {
                                                        let id = id_test.clone();
                                                        let key = id.clone();
                                                        let mut tests = tests;
                                                        let mut refresh = refresh;
                                                        spawn(async move {
                                                            let message = match api_client::provider_test_connection(id).await {
                                                                Ok(result) => format!(
                                                                    "{} · HTTP {:?} · {} modèles · {} ms — {}",
                                                                    if result.ok { "OK" } else { "Échec" },
                                                                    result.status,
                                                                    result.models_count,
                                                                    result.latency_ms,
                                                                    result.message
                                                                ),
                                                                Err(error) => format!("Erreur : {}", error.message),
                                                            };
                                                            if message.starts_with("OK") {
                                                                notify(ui, ToastKind::Success, format!("Connexion testée : {message}"));
                                                            } else {
                                                                notify(ui, ToastKind::Error, message.clone());
                                                            }
                                                            tests.write().insert(key, message);
                                                            refresh.set(refresh() + 1);
                                                        });
                                                    },
                                                    "Tester"
                                                }
                                                if let Some(source) = provider.api_key_source.clone() {
                                                    span { class: "hint", "Source de la clé : {source}" }
                                                } else if provider.has_api_key {
                                                    span { class: "hint", "Clé présente dans le keyring (valeur jamais affichée)." }
                                                }
                                            }
                                        }
                                        if let Some(message) = test_value {
                                            p { class: "hint break-anywhere", "{message}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "mt-4 flex flex-wrap gap-2",
                        Button {
                            icon: Some("plus".to_string()),
                            onclick: move |_| {
                                let input = CreateProviderInput {
                                    id: None,
                                    name: "Nouveau fournisseur".to_string(),
                                    base_url: "https://api.openai.com/v1".to_string(),
                                    kind: Some("openai-compatible".to_string()),
                                    models: Some(ProviderModels {
                                        text: vec!["auto".to_string()],
                                        image: vec!["auto".to_string()],
                                        tts: vec!["auto".to_string()],
                                    }),
                                    capabilities: None,
                                    priority: Some(next_priority),
                                    enabled: Some(false),
                                    is_default: None,
                                };
                                let mut refresh = refresh;
                                spawn(async move {
                                    match api_client::provider_create(input).await {
                                        Ok(_) => {
                                            notify(ui, ToastKind::Success, "Fournisseur ajouté");
                                            refresh.set(refresh() + 1);
                                        }
                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                    }
                                });
                            },
                            "Ajouter un fournisseur"
                        }
                        Button {
                            variant: "ghost".to_string(),
                            icon: Some("refresh".to_string()),
                            onclick: move |_| confirm_reset.set(true),
                            "Réinitialiser les défauts"
                        }
                    }
                }
            }
        }
    };

    let delete_target = confirm_delete();
    rsx! {
        {content}
        ConfirmDialog {
            open: delete_target.is_some(),
            title: "Supprimer ce fournisseur ?".to_string(),
            description: delete_target.as_ref().map(|provider| format!("« {} » sera supprimé ainsi que sa clé API du keyring.", provider.name)),
            confirm_label: "Supprimer".to_string(),
            danger: true,
            on_cancel: move |_| confirm_delete.set(None),
            on_confirm: move |_| {
                let Some(provider) = confirm_delete() else { return; };
                let id = provider.id.clone();
                let mut refresh = refresh;
                spawn(async move {
                    match api_client::provider_delete(id).await {
                        Ok(()) => {
                            notify(ui, ToastKind::Info, "Fournisseur supprimé");
                            confirm_delete.set(None);
                            refresh.set(refresh() + 1);
                        }
                        Err(error) => notify(ui, ToastKind::Error, error.message),
                    }
                });
            },
        }
        ConfirmDialog {
            open: confirm_reset(),
            title: "Réinitialiser les fournisseurs ?".to_string(),
            description: Some("Les URL et modèles par défaut seront restaurés ; les fournisseurs personnalisés seront retirés.".to_string()),
            confirm_label: "Réinitialiser".to_string(),
            danger: true,
            on_cancel: move |_| confirm_reset.set(false),
            on_confirm: move |_| {
                let mut refresh = refresh;
                spawn(async move {
                    match api_client::provider_reset_defaults().await {
                        Ok(_) => {
                            notify(ui, ToastKind::Success, "Fournisseurs réinitialisés");
                            confirm_reset.set(false);
                            refresh.set(refresh() + 1);
                        }
                        Err(error) => notify(ui, ToastKind::Error, error.message),
                    }
                });
            },
        }
    }
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

#[component]
fn StylesTab(refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let mut confirm_delete = use_signal(|| None::<api::models::StylePreset>);
    let styles = use_resource(move || {
        let _ = refresh();
        async move { api_client::style_presets_list().await }
    });
    let snapshot = styles.read().clone();
    let content = match snapshot {
        None => rsx! { div { class: "loading-box", "Chargement des styles…" } },
        Some(Err(error)) => {
            rsx! { div { class: "error-banner", role: "alert", "{error.message}" } }
        }
        Some(Ok(list)) => rsx! {
            div { class: "animate-in",
                h2 { "Presets de style" }
                p { class: "subtitle mb-5", "Phrase de style et suffixe anti-anachronisme utilisés dans les prompts d’images." }
                div { class: "flex flex-col gap-3",
                    for style in list.iter() {
                        {
                            let clone_name = style.clone();
                            let clone_prompt = style.clone();
                            let clone_suffix = style.clone();
                            let delete_style = style.clone();
                            rsx! {
                                div { key: "{style.id}", class: "panel-flat grid gap-2",
                                    div { style: "display:grid; gap:8px; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);",
                                        Field { label: "Nom", html_for: format!("style-name-{}", style.id),
                                            input {
                                                id: "style-name-{style.id}",
                                                class: "input",
                                                value: "{style.name}",
                                                onchange: move |event| {
                                                    let id = clone_name.id.clone();
                                                    let input = UpdateStylePresetInput { name: Some(event.value()), ..Default::default() };
                                                    let mut refresh = refresh;
                                                    spawn(async move {
                                                        match api_client::style_preset_update(id, input).await {
                                                            Ok(_) => refresh.set(refresh() + 1),
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                            }
                                        }
                                        Field { label: "Suffixe anti-anachronisme", html_for: format!("style-suffix-{}", style.id),
                                            input {
                                                id: "style-suffix-{style.id}",
                                                class: "input",
                                                value: "{style.prompt_suffix}",
                                                onchange: move |event| {
                                                    let id = clone_suffix.id.clone();
                                                    let input = UpdateStylePresetInput { prompt_suffix: Some(event.value()), ..Default::default() };
                                                    let mut refresh = refresh;
                                                    spawn(async move {
                                                        match api_client::style_preset_update(id, input).await {
                                                            Ok(_) => refresh.set(refresh() + 1),
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                            }
                                        }
                                    }
                                    Field { label: "Phrase de style (prompt prefix)", html_for: format!("style-prompt-{}", style.id),
                                        textarea {
                                            id: "style-prompt-{style.id}",
                                            class: "textarea",
                                            style: "min-height: 64px;",
                                            value: "{style.prompt_prefix}",
                                            onchange: move |event| {
                                                let id = clone_prompt.id.clone();
                                                let input = UpdateStylePresetInput { prompt_prefix: Some(event.value()), ..Default::default() };
                                                let mut refresh = refresh;
                                                spawn(async move {
                                                    match api_client::style_preset_update(id, input).await {
                                                        Ok(_) => refresh.set(refresh() + 1),
                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                    }
                                                });
                                            },
                                        }
                                    }
                                    div { class: "flex flex-wrap items-center gap-2",
                                        if style.is_builtin {
                                            Chip { tone: "neutral".to_string(), "Intégré" }
                                        }
                                        if !style.is_builtin {
                                            Button {
                                                small: true,
                                                variant: "danger".to_string(),
                                                icon: Some("trash".to_string()),
                                                onclick: move |_| confirm_delete.set(Some(delete_style.clone())),
                                                "Supprimer"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Button {
                        icon: Some("plus".to_string()),
                        onclick: move |_| {
                            let input = CreateStylePresetInput {
                                name: "Nouveau style".to_string(),
                                description: Some("Style personnalisé".to_string()),
                                prompt_prefix: "Style personnalisé, composition verticale cinématographique".to_string(),
                                prompt_suffix: "sans anachronisme, sans texte, sans filigrane".to_string(),
                            };
                            let mut refresh = refresh;
                            spawn(async move {
                                match api_client::style_preset_create(input).await {
                                    Ok(_) => {
                                        notify(ui, ToastKind::Success, "Style ajouté");
                                        refresh.set(refresh() + 1);
                                    }
                                    Err(error) => notify(ui, ToastKind::Error, error.message),
                                }
                            });
                        },
                        "Ajouter un preset"
                    }
                }
            }
        },
    };
    let delete_target = confirm_delete();
    rsx! {
        {content}
        ConfirmDialog {
            open: delete_target.is_some(),
            title: "Supprimer ce style ?".to_string(),
            description: delete_target.as_ref().map(|style| format!("« {} » sera retiré des styles disponibles.", style.name)),
            confirm_label: "Supprimer".to_string(),
            danger: true,
            on_cancel: move |_| confirm_delete.set(None),
            on_confirm: move |_| {
                let Some(style) = confirm_delete() else { return; };
                let id = style.id.clone();
                let mut refresh = refresh;
                spawn(async move {
                    match api_client::style_preset_delete(id).await {
                        Ok(()) => {
                            notify(ui, ToastKind::Info, "Style supprimé");
                            confirm_delete.set(None);
                            refresh.set(refresh() + 1);
                        }
                        Err(error) => notify(ui, ToastKind::Error, error.message),
                    }
                });
            },
        }
    }
}

#[component]
fn VoicesTab(refresh: Signal<u32>) -> Element {
    let ui = use_context::<AppUi>();
    let refresh = refresh;
    let downloading = use_signal(|| None::<String>);
    let voices = use_resource(move || {
        let _ = refresh();
        async move { api_client::local_tts_list_voices().await }
    });
    let profiles = use_resource(move || {
        let _ = refresh();
        async move { api_client::voice_profiles_list(None).await }
    });
    let snapshot = voices.read().clone();
    let profiles_snapshot = profiles.read().clone();
    let content = match snapshot {
        None => rsx! { div { class: "loading-box", "Chargement du catalogue Kokoro…" } },
        Some(Err(error)) => {
            rsx! { div { class: "error-banner", role: "alert", "{error.message}" } }
        }
        Some(Ok(list)) => rsx! {
            div { class: "animate-in",
                h2 { "Voix Kokoro locale" }
                p { class: "subtitle mb-5", "Modèle Kokoro-82M et voix vérifiés par SHA-256. Téléchargement reprenable et annulable." }
                div { class: "flex flex-col gap-3",
                    for voice in list.iter() {
                        {
                            let id_download = voice.id.clone();
                            let id_cancel = voice.id.clone();
                            let id_delete = voice.id.clone();
                            let percent = if voice.downloaded { 100.0 } else { 0.0 };
                            let is_downloading = downloading() == Some(voice.id.clone());
                            rsx! {
                                div { key: "{voice.id}", class: "voice-card",
                                    div { class: "flex flex-wrap items-center gap-2",
                                        strong { "{voice.label}" }
                                        Chip { tone: "accent".to_string(), "{voice.language}" }
                                        Chip { tone: if voice.downloaded { "ok".to_string() } else { "warn".to_string() },
                                            if voice.downloaded { "Téléchargé" } else { "Non téléchargé" }
                                        }
                                        span { class: "muted text-xs ml-auto", {format_bytes((voice.bytes + voice.config_bytes).max(0) as u64)} }
                                    }
                                    p { class: "muted text-xs mt-1", "Qualité : {voice.quality} · Licence : {voice.license}" }
                                    if let Some(attribution) = voice.attribution.clone() {
                                        p { class: "muted text-xs", "Attribution : {attribution}" }
                                    }
                                    p { class: "muted text-xs mono break-anywhere mt-1", "sha256:{truncate(&voice.sha256, 24)}…" }
                                    div { class: "mt-2",
                                        ProgressBar { value: percent, label: format!("Téléchargement {}", voice.label) }
                                    }
                                    div { class: "mt-2 flex flex-wrap items-center gap-2",
                                        Button {
                                            small: true,
                                            icon: Some("download".to_string()),
                                            loading: is_downloading,
                                            disabled: voice.downloaded || is_downloading,
                                            onclick: move |_| {
                                                let id = id_download.clone();
                                                let mut downloading = downloading;
                                                let mut refresh = refresh;
                                                spawn(async move {
                                                    downloading.set(Some(id.clone()));
                                                    match api_client::local_tts_download_voice(id).await {
                                                        Ok(voice) => {
                                                            notify(ui, ToastKind::Success, format!("Modèle prêt : {}", voice.label));
                                                            downloading.set(None);
                                                            refresh.set(refresh() + 1);
                                                        }
                                                        Err(error) => {
                                                            notify(ui, ToastKind::Error, error.message);
                                                            downloading.set(None);
                                                        }
                                                    }
                                                });
                                            },
                                            "Télécharger"
                                        }
                                        Button {
                                            small: true,
                                            variant: "danger".to_string(),
                                            icon: Some("stop".to_string()),
                                            disabled: !is_downloading,
                                            onclick: move |_| {
                                                let id = id_cancel.clone();
                                                spawn(async move {
                                                    match api_client::local_tts_cancel_download(id).await {
                                                        Ok(true) => notify(ui, ToastKind::Info, "Téléchargement annulé"),
                                                        Ok(false) => {}
                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                    }
                                                });
                                            },
                                            "Annuler"
                                        }
                                        Button {
                                            small: true,
                                            variant: "ghost".to_string(),
                                            icon: Some("trash".to_string()),
                                            disabled: !voice.downloaded,
                                            onclick: move |_| {
                                                let id = id_delete.clone();
                                                let mut refresh = refresh;
                                                spawn(async move {
                                                    match api_client::local_tts_delete_voice(id).await {
                                                        Ok(_) => {
                                                            notify(ui, ToastKind::Info, "Modèle local supprimé");
                                                            refresh.set(refresh() + 1);
                                                        }
                                                        Err(error) => notify(ui, ToastKind::Error, error.message),
                                                    }
                                                });
                                            },
                                            "Supprimer"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "mt-6",
                    h3 { class: "mb-3", "Profils de voix" }
                    match profiles_snapshot {
                        Some(Ok(list)) => rsx! {
                            div { class: "flex flex-col gap-2",
                                for profile in list.iter() {
                                    div { key: "{profile.id}", class: "panel-flat flex flex-wrap items-center gap-2 text-sm",
                                        strong { "{profile.name}" }
                                        Chip { tone: if profile.provider_id.as_deref() == Some("local-kokoro") { "accent".to_string() } else { "neutral".to_string() },
                                            {profile.provider_id.clone().unwrap_or_else(|| "cloud".to_string())}
                                        }
                                        span { class: "muted text-xs", "voix : {profile.voice.clone().unwrap_or_default().to_string()} · modèle : {profile.model.clone().unwrap_or_default().to_string()}" }
                                        span { class: "muted text-xs ml-auto", "{profile.language}" }
                                    }
                                }
                            }
                        },
                        _ => rsx! { p { class: "muted text-sm", "Profils indisponibles." } },
                    }
                }
            }
        },
    };
    rsx! { {content} }
}

#[component]
fn PlatformsTab(refresh: Signal<u32>) -> Element {
    let platforms = use_resource(move || {
        let _ = refresh();
        async move { api_client::platform_presets_list().await }
    });
    let animations = use_resource(move || {
        let _ = refresh();
        async move { api_client::animation_presets_list().await }
    });
    let platforms_snapshot = platforms.read().clone();
    let animations_snapshot = animations.read().clone();
    rsx! {
        div { class: "animate-in",
            h2 { "Presets de plateforme" }
            p { class: "subtitle mb-5", "Formats 9:16, cadence, codecs, durée maximale et zones de sécurité." }
            match platforms_snapshot {
                None => rsx! { div { class: "loading-box", "Chargement…" } },
                Some(Err(error)) => rsx! { div { class: "error-banner", role: "alert", "{error.message}" } },
                Some(Ok(list)) => rsx! {
                    div { class: "data-table-wrap",
                        table { class: "data-table",
                            thead {
                                tr {
                                    th { "Plateforme" }
                                    th { "Format" }
                                    th { "FPS" }
                                    th { "Vidéo" }
                                    th { "Audio" }
                                    th { "Débit" }
                                    th { "Durée max" }
                                    th { "Zone sûre" }
                                }
                            }
                            tbody {
                                for preset in list.iter() {
                                    tr { key: "{preset.id}",
                                        td { class: "font-semibold", "{preset.name}" }
                                        td { "{preset.width}×{preset.height}" }
                                        td { "{preset.fps}" }
                                        td { "{preset.video_codec}" }
                                        td { "{preset.audio_codec} · {preset.audio_sample_rate} Hz" }
                                        td { "{preset.bitrate_kbps} kb/s" }
                                        td { "{preset.max_duration_s} s" }
                                        td { "{preset.safe_zones}" }
                                    }
                                }
                            }
                        }
                    }
                },
            }
            div { class: "mt-6",
                h3 { class: "mb-3", "Presets d’animation" }
                match animations_snapshot {
                    None => rsx! { div { class: "loading-box", "Chargement…" } },
                    Some(Err(error)) => rsx! { div { class: "error-banner", role: "alert", "{error.message}" } },
                    Some(Ok(list)) => rsx! {
                        div { class: "diag-grid",
                            for preset in list.iter() {
                                div { key: "{preset.id}", class: "diag-card",
                                    div { class: "flex flex-wrap items-center gap-2",
                                        strong { "{preset.name}" }
                                        Chip { tone: "accent".to_string(), "{preset.motion_style}" }
                                        Chip { tone: "neutral".to_string(), "{preset.transition_style}" }
                                    }
                                    p { class: "muted", "{preset.description}" }
                                    p { class: "muted text-xs mt-1", "Sous-titres : {preset.subtitle_template} · Overlay : {preset.overlay_template}" }
                                }
                            }
                        }
                    },
                }
            }
            p { class: "hint mt-4", "Les presets intégrés sont en lecture seule dans l’interface ; les formats sont appliqués par le moteur de rendu." }
        }
    }
}

#[component]
fn PreferencesTab() -> Element {
    let ui = use_context::<AppUi>();
    let theme = ui.theme();
    let animations_enabled = ui.animations_enabled();
    let notifications_enabled = ui.notifications_enabled();
    rsx! {
        div { class: "animate-in",
            h2 { "Préférences" }
            div { class: "pref-grid",
                Field {
                    label: "Langue de l’interface",
                    html_for: "pref-lang",
                    hint: Some("Interface disponible en français uniquement (traduction anglaise prévue en DX-9).".to_string()),
                    select {
                        id: "pref-lang",
                        class: "select",
                        disabled: true,
                        aria_disabled: "true",
                        option { value: "fr", "Français (traduction EN à venir)" }
                    }
                }
                Field { label: "Thème", html_for: "pref-theme",
                    select {
                        id: "pref-theme",
                        class: "select",
                        value: "{theme}",
                        onchange: move |event| {
                            let value = event.value();
                            set_theme(ui, value.clone());
                            apply_theme(&value);
                        },
                        option { value: "dark", "Sombre" }
                        option { value: "light", "Clair" }
                        option { value: "system", "Système" }
                    }
                }
                label { class: "inline-check panel-flat",
                    input {
                        r#type: "checkbox",
                        checked: animations_enabled,
                        onchange: move |event| {
                            let enabled = event.checked();
                            set_animations_enabled(ui, enabled);
                            apply_motion(enabled);
                        },
                    }
                    "Animations discrètes"
                }
                p { class: "hint", "L’interface respecte également prefers-reduced-motion." }
                label { class: "inline-check panel-flat",
                    input {
                        r#type: "checkbox",
                        checked: notifications_enabled,
                        onchange: move |event| set_notifications_enabled(ui, event.checked()),
                    }
                    "Notifications système (préférence enregistrée ; envoi natif en DX-7)"
                }
            }
        }
    }
}

#[component]
fn DiagnosticsTab() -> Element {
    let ui = use_context::<AppUi>();
    let mut binaries = use_signal(|| None::<BinariesDiagnostic>);
    let mut system = use_signal(|| None::<SystemDiagnostic>);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let mut run = move || {
        if loading() {
            return;
        }
        loading.set(true);
        error.set(None);
        spawn(async move {
            let bin = api_client::settings_binaries_diagnostic().await;
            let sys = api_client::settings_system_diagnostic().await;
            match (bin, sys) {
                (Ok(bin), Ok(sys)) => {
                    binaries.set(Some(bin));
                    system.set(Some(sys));
                    notify(ui, ToastKind::Success, "Diagnostic terminé");
                }
                (Err(err), _) | (_, Err(err)) => {
                    error.set(Some(err.message.clone()));
                    notify(ui, ToastKind::Error, err.message);
                }
            }
            loading.set(false);
        });
    };

    let bin_value = binaries();
    let sys_value = system();
    let loading_value = loading();
    let error_value = error();
    rsx! {
        div { class: "animate-in",
            h2 { "Diagnostics" }
            p { class: "subtitle mb-5", "État réel des binaires ffmpeg/ffprobe et de l’espace disque du serveur local." }
            Button {
                variant: "primary".to_string(),
                icon: Some("shield".to_string()),
                loading: loading_value,
                onclick: move |_| run(),
                "Lancer le diagnostic"
            }
            if let Some(message) = error_value {
                div { class: "error-banner mt-4", role: "alert", "{message}" }
            }
            if let Some(diag) = bin_value {
                div { class: "diag-grid mt-4",
                    div { class: "diag-card",
                        span { class: "section-title", "ffmpeg" }
                        p { class: if diag.ffmpeg.available { "text-ok" } else { "text-danger" },
                            if diag.ffmpeg.available { "Disponible" } else { "Introuvable" }
                            if let Some(version) = diag.ffmpeg.version.clone() { " · {version}" }
                        }
                        if let Some(path) = diag.ffmpeg.path.clone() {
                            p { class: "muted text-xs mono break-anywhere", "{path}" }
                        }
                        if let Some(err) = diag.ffmpeg.error.clone() {
                            p { class: "error-text", "{err}" }
                        }
                    }
                    div { class: "diag-card",
                        span { class: "section-title", "ffprobe" }
                        p { class: if diag.ffprobe.available { "text-ok" } else { "text-danger" },
                            if diag.ffprobe.available { "Disponible" } else { "Introuvable" }
                            if let Some(version) = diag.ffprobe.version.clone() { " · {version}" }
                        }
                        if let Some(path) = diag.ffprobe.path.clone() {
                            p { class: "muted text-xs mono break-anywhere", "{path}" }
                        }
                    }
                    div { class: "diag-card",
                        span { class: "section-title", "Encodeurs H.264" }
                        p { {diag.h264_encoders.join(", ")} }
                        p { class: "muted text-xs mt-1",
                            "VAAPI : {diag.hardware_encoders.h264_vaapi} · NVENC : {diag.hardware_encoders.h264_nvenc} · QSV : {diag.hardware_encoders.h264_qsv}"
                        }
                    }
                    div { class: "diag-card",
                        span { class: "section-title", "Prêt pour le rendu" }
                        p { class: if diag.ready { "text-ok" } else { "text-danger" },
                            if diag.ready { "Oui" } else { "Non" }
                        }
                        if !diag.errors.is_empty() {
                            for item in diag.errors.iter() {
                                p { class: "error-text", "{item}" }
                            }
                        }
                    }
                }
            }
            if let Some(diag) = sys_value {
                div { class: "diag-grid mt-4",
                    div { class: "diag-card",
                        span { class: "section-title", "Espace disque" }
                        p { "{format_bytes(diag.available_bytes)} libres sur {format_bytes(diag.total_bytes)}" }
                        div { class: "mt-2",
                            ProgressBar {
                                value: if diag.total_bytes > 0 { (diag.available_bytes as f64 / diag.total_bytes as f64) * 100.0 } else { 0.0 },
                                label: "Espace disque disponible".to_string(),
                            }
                        }
                    }
                    div { class: "diag-card",
                        span { class: "section-title", "Dossier de données" }
                        p { class: "mono text-xs break-anywhere", "{diag.app_data_dir}" }
                        p { class: "muted text-xs", "Données inscriptibles : {diag.app_data_writable} · Cache : {diag.cache_writable} · Temporaire : {diag.temp_writable}" }
                    }
                    div { class: "diag-card",
                        span { class: "section-title", "Système" }
                        p { "{diag.platform} · {diag.arch}" }
                    }
                }
            }
        }
    }
}
