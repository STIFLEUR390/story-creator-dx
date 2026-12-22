use std::collections::HashMap;

use dioxus::prelude::*;

use api::models::{MediaAsset, StoryboardShot, UpdateShotInput};

use crate::api_client;
use crate::components::{Button, Chip, Field, Icon};

#[component]
pub fn StoryboardEditor(
    shots: Vec<StoryboardShot>,
    image_urls: HashMap<String, String>,
    #[props(default)] library_images: Vec<MediaAsset>,
    on_refresh: EventHandler<()>,
    on_error: EventHandler<String>,
    on_success: EventHandler<String>,
    on_regenerate_image: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "flex flex-col gap-3",
            if shots.is_empty() {
                p { class: "muted text-sm", "Aucun plan pour cet épisode. Générez le storyboard pour créer les plans." }
            }
            for shot in shots.iter() {
                {
                    let image_url = shot.image_asset_id.as_ref().and_then(|id| image_urls.get(id)).cloned();
                    let id_description = shot.id.clone();
                    let id_prompt = shot.id.clone();
                    let id_prompt_regen = shot.id.clone();
                    let id_image_regen = shot.id.clone();
                    let id_select = shot.id.clone();
                    let id_fx = shot.id.clone();
                    let id_fy = shot.id.clone();
                    let current_asset = shot.image_asset_id.clone().unwrap_or_default();
                    let duration_s = shot.duration_ms as f64 / 1000.0;
                    rsx! {
                        article { key: "{shot.id}", class: "storyboard-shot",
                            div { class: "storyboard-shot-head",
                                span { class: "line-index", "{shot.position}" }
                                if let Some(title) = shot.scene_title.clone() {
                                    span { class: "muted text-xs truncate", "{title}" }
                                }
                                span { class: "muted text-xs", "{duration_s:.1} s" }
                                if shot.needs_regeneration {
                                    Chip { tone: "warn".to_string(), "À régénérer" }
                                }
                                if shot.review_status != "pending" {
                                    Chip { tone: "accent".to_string(), {shot.review_status.clone()} }
                                }
                            }
                            div { class: "storyboard-shot-body",
                                div { class: "storyboard-thumb-col",
                                    if let Some(url) = image_url {
                                        img { class: "storyboard-thumb", src: "{url}", alt: "Plan {shot.position}" }
                                    } else {
                                        div { class: "storyboard-thumb-empty", "Sans image" }
                                    }
                                    div { class: "mt-2 flex gap-1",
                                        Button {
                                            small: true,
                                            variant: "ghost".to_string(),
                                            icon: Some("image".to_string()),
                                            aria_label: Some("Régénérer l'image".to_string()),
                                            onclick: move |_| on_regenerate_image.call(id_image_regen.clone()),
                                        }
                                        Button {
                                            small: true,
                                            variant: "ghost".to_string(),
                                            icon: Some("refresh".to_string()),
                                            aria_label: Some("Régénérer le prompt".to_string()),
                                            onclick: move |_| {
                                                let id = id_prompt_regen.clone();
                                                spawn(async move {
                                                    match api_client::storyboard_regenerate_prompt(id).await {
                                                        Ok(_) => {
                                                            on_success.call("Prompt régénéré".to_string());
                                                            on_refresh.call(());
                                                        }
                                                        Err(error) => on_error.call(error.message),
                                                    }
                                                });
                                            },
                                        }
                                    }
                                }
                                div { class: "storyboard-fields",
                                    Field { label: format!("Description du plan {}", shot.position), html_for: format!("shot-desc-{}", shot.id),
                                        textarea {
                                            id: "shot-desc-{shot.id}",
                                            class: "textarea",
                                            style: "min-height: 64px;",
                                            value: "{shot.description}",
                                            onchange: move |event| {
                                                let id = id_description.clone();
                                                let value = event.value();
                                                spawn(async move {
                                                    let input = UpdateShotInput { description: Some(value), ..Default::default() };
                                                    match api_client::storyboard_update_shot(id, input).await {
                                                        Ok(_) => on_refresh.call(()),
                                                        Err(error) => on_error.call(error.message),
                                                    }
                                                });
                                            },
                                        }
                                    }
                                    Field { label: "Prompt d'image", html_for: format!("shot-prompt-{}", shot.id),
                                        textarea {
                                            id: "shot-prompt-{shot.id}",
                                            class: "textarea",
                                            style: "min-height: 72px;",
                                            value: "{shot.prompt}",
                                            onchange: move |event| {
                                                let id = id_prompt.clone();
                                                let value = event.value();
                                                spawn(async move {
                                                    let input = UpdateShotInput { prompt: Some(value), ..Default::default() };
                                                    match api_client::storyboard_update_shot(id, input).await {
                                                        Ok(_) => on_refresh.call(()),
                                                        Err(error) => on_error.call(error.message),
                                                    }
                                                });
                                            },
                                        }
                                    }
                                    div { class: "grid-two",
                                        Field { label: "Focus X (0–1)", html_for: format!("shot-fx-{}", shot.id),
                                            input {
                                                id: "shot-fx-{shot.id}",
                                                class: "input",
                                                r#type: "number",
                                                min: "0",
                                                max: "1",
                                                step: "0.05",
                                                value: "{shot.crop_focus_x}",
                                                onchange: move |event| {
                                                    if let Ok(value) = event.value().parse::<f64>() {
                                                        let id = id_fx.clone();
                                                        spawn(async move {
                                                            let input = UpdateShotInput { crop_focus_x: Some(value.clamp(0.0, 1.0)), ..Default::default() };
                                                            match api_client::storyboard_update_shot(id, input).await {
                                                                Ok(_) => on_refresh.call(()),
                                                                Err(error) => on_error.call(error.message),
                                                            }
                                                        });
                                                    }
                                                },
                                            }
                                        }
                                        Field { label: "Focus Y (0–1)", html_for: format!("shot-fy-{}", shot.id),
                                            input {
                                                id: "shot-fy-{shot.id}",
                                                class: "input",
                                                r#type: "number",
                                                min: "0",
                                                max: "1",
                                                step: "0.05",
                                                value: "{shot.crop_focus_y}",
                                                onchange: move |event| {
                                                    if let Ok(value) = event.value().parse::<f64>() {
                                                        let id = id_fy.clone();
                                                        spawn(async move {
                                                            let input = UpdateShotInput { crop_focus_y: Some(value.clamp(0.0, 1.0)), ..Default::default() };
                                                            match api_client::storyboard_update_shot(id, input).await {
                                                                Ok(_) => on_refresh.call(()),
                                                                Err(error) => on_error.call(error.message),
                                                            }
                                                        });
                                                    }
                                                },
                                            }
                                        }
                                    }
                                    if !library_images.is_empty() {
                                        Field { label: "Image du plan (bibliothèque)", html_for: format!("shot-lib-{}", shot.id),
                                            select {
                                                id: "shot-lib-{shot.id}",
                                                class: "select",
                                                value: "{current_asset}",
                                                onchange: move |event| {
                                                    let asset_id = event.value();
                                                    let shot_id = id_select.clone();
                                                    if asset_id.is_empty() {
                                                        return;
                                                    }
                                                    spawn(async move {
                                                        match api_client::media_replace_shot_image(shot_id, asset_id).await {
                                                            Ok(_) => {
                                                                on_success.call("Image du plan remplacée".to_string());
                                                                on_refresh.call(());
                                                            }
                                                            Err(error) => on_error.call(error.message),
                                                        }
                                                    });
                                                },
                                                option { value: "", selected: current_asset.is_empty(), "Conserver l'image actuelle" }
                                                for asset in library_images.iter() {
                                                    option {
                                                        key: "{asset.id}",
                                                        value: "{asset.id}",
                                                        selected: asset.id == current_asset,
                                                        "{asset_label(asset)}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    if let Some(error) = shot.review_flags.first() {
                                        p { class: "muted text-xs", "Revue : {error}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !shots.is_empty() {
                p { class: "muted text-xs",
                    Icon { name: "info", size: "13px".to_string() }
                    " Les modifications de texte sont enregistrées à la sortie du champ."
                }
            }
        }
    }
}

fn asset_label(asset: &MediaAsset) -> String {
    let name = asset.relative_path.rsplit('/').next().unwrap_or(&asset.id);
    if asset.favorite {
        format!("★ {name}")
    } else {
        name.to_string()
    }
}
