use std::collections::HashMap;

use dioxus::prelude::*;

use api::models::{
    EpisodeImageRequest, RenderInput, SoundtrackMixResult, StoryboardShot, UpdateSoundtrackInput,
    VoiceGenerateInput,
};

use crate::api_client;
use crate::components::PreviewPlan;
use crate::state::{notify, AppUi, ToastKind};

/// Build preview plans from real storyboard shots and resolved image URLs.
pub fn build_preview_plans(
    shots: &[StoryboardShot],
    image_urls: &HashMap<String, String>,
) -> Vec<PreviewPlan> {
    shots
        .iter()
        .map(|shot| {
            let duration_sec = (shot.duration_ms as f64 / 1000.0).max(0.1);
            let image_url = shot
                .image_asset_id
                .as_ref()
                .and_then(|id| image_urls.get(id))
                .cloned()
                .unwrap_or_default();
            PreviewPlan {
                scene_id: shot.scene_id.clone().unwrap_or_else(|| shot.id.clone()),
                image_url,
                duration_sec,
                text: shot.description.clone(),
                label: format!("Plan {}", shot.position),
            }
        })
        .collect()
}

/// Resolve image previews for a list of asset ids into a map id → data URL.
pub async fn load_image_urls(asset_ids: Vec<String>) -> HashMap<String, String> {
    let mut unique: Vec<String> = asset_ids
        .into_iter()
        .filter(|id| !id.trim().is_empty())
        .collect();
    unique.sort();
    unique.dedup();
    let previews = api_client::media_previews(&unique).await;
    previews
        .into_iter()
        .map(|(id, preview)| (id, preview.data_url))
        .collect()
}

/// Shared production pipeline: voice → storyboard → images → soundtrack → render job.
pub async fn run_production(
    ui: AppUi,
    episode_id: String,
    platform_ids: Vec<String>,
    music_mode: String,
    mut progress: dioxus::prelude::Signal<String>,
) -> Result<String, String> {
    progress.set("1/5 · Narration locale (Kokoro)…".to_string());
    let voice =
        api_client::voice_generate_episode(episode_id.clone(), VoiceGenerateInput::default())
            .await
            .map_err(|error| error.message)?;
    if voice.failed > 0 && voice.generated == 0 {
        let detail = voice
            .items
            .iter()
            .find_map(|item| item.error.clone())
            .unwrap_or_else(|| "erreur de synthèse".to_string());
        let message = format!("Narration en échec : {detail}");
        notify(ui, ToastKind::Error, message.clone());
        return Err(message);
    }

    progress.set("2/5 · Calcul du storyboard…".to_string());
    api_client::storyboard_generate(episode_id.clone())
        .await
        .map_err(|error| error.message)?;

    progress.set("3/5 · Génération des vignettes (lots de 3)…".to_string());
    let images = api_client::storyboard_generate_episode_images(
        episode_id.clone(),
        EpisodeImageRequest::default(),
    )
    .await
    .map_err(|error| error.message)?;
    if images.failed > 0 && images.generated == 0 && images.cached == 0 {
        let detail = images
            .items
            .iter()
            .find_map(|item| item.error.clone())
            .unwrap_or_else(|| "erreur de génération d'image".to_string());
        let message = format!("Images en échec : {detail}");
        notify(ui, ToastKind::Error, message.clone());
        return Err(message);
    }

    progress.set("4/5 · Bande son (ducking + loudnorm -16 LUFS)…".to_string());
    api_client::soundtrack_update(
        episode_id.clone(),
        UpdateSoundtrackInput {
            mode: Some(if music_mode == "none" {
                "none".to_string()
            } else {
                "synth".to_string()
            }),
            ..Default::default()
        },
    )
    .await
    .map_err(|error| error.message)?;
    let mix: SoundtrackMixResult = api_client::soundtrack_mix(episode_id.clone())
        .await
        .map_err(|error| error.message)?;

    progress.set("5/5 · Lancement du rendu ffmpeg…".to_string());
    let platforms = if platform_ids.is_empty() {
        None
    } else {
        Some(platform_ids)
    };
    let job = api_client::render_start(RenderInput {
        episode_id,
        platform_preset_ids: platforms,
        include_subtitles: Some(true),
    })
    .await
    .map_err(|error| error.message)?;

    let lufs = mix
        .integrated_lufs
        .map(|value| format!(" · {value:.1} LUFS"))
        .unwrap_or_default();
    let message = format!(
        "Pipeline terminé : {} image(s) générée(s), {} en cache{} · rendu lancé (job {})",
        images.generated,
        images.cached,
        lufs,
        job.id.chars().take(8).collect::<String>()
    );
    progress.set(message.clone());
    notify(ui, ToastKind::Success, message.clone());
    Ok(message)
}

/// Active episode id derived from a script snapshot and a selected episode id.
pub fn resolve_episode_id(
    episodes: &[api::models::ScriptEpisode],
    selected: Option<&str>,
) -> Option<String> {
    if let Some(selected) = selected {
        if episodes.iter().any(|episode| episode.id == selected) {
            return Some(selected.to_string());
        }
    }
    episodes.first().map(|episode| episode.id.clone())
}
