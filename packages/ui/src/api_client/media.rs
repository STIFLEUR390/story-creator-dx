use std::collections::HashMap;

use serde_json::json;

use api::error::ApiResult;
use api::models::{
    EpisodeImageRequest, EpisodeImagesResult, EpisodeTimings, ImportMediaInput, MediaAsset,
    MediaPreview, RegenerateShotImageInput, SoundtrackMixResult, SoundtrackPreviewResult,
    SoundtrackSettings, StoryboardResult, UpdateShotInput, UpdateSoundtrackInput,
    VoiceGenerateInput, VoiceGenerationResult, VoiceProfile,
};

use super::tracked;

pub async fn voice_profiles_list(project_id: Option<String>) -> ApiResult<Vec<VoiceProfile>> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "voice_profiles_list",
        args,
        ::api::voice_profiles_list(project_id),
    )
    .await
}

pub async fn media_list(
    project_id: String,
    kind: Option<&str>,
    favorites_only: Option<bool>,
) -> ApiResult<Vec<MediaAsset>> {
    let args = json!({ "projectId": &project_id, "kind": kind, "favoritesOnly": favorites_only });
    tracked(
        "media_list",
        args,
        ::api::media_list(project_id, kind.map(str::to_string), favorites_only),
    )
    .await
}

pub async fn media_import_file(input: ImportMediaInput) -> ApiResult<MediaAsset> {
    let args = json!({ "input": &input });
    tracked("media_import_file", args, ::api::media_import_file(input)).await
}

pub async fn media_preview(id: String) -> ApiResult<MediaPreview> {
    let args = json!({ "id": &id });
    tracked("media_preview", args, ::api::media_preview(id)).await
}

pub async fn media_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("media_delete", args, ::api::media_delete(id)).await
}

pub async fn media_set_favorite(id: String, favorite: bool) -> ApiResult<MediaAsset> {
    let args = json!({ "id": &id, "favorite": favorite });
    tracked(
        "media_set_favorite",
        args,
        ::api::media_set_favorite(id, favorite),
    )
    .await
}

pub async fn media_replace_shot_image(
    shot_id: String,
    asset_id: String,
) -> ApiResult<StoryboardResult> {
    let args = json!({ "shotId": &shot_id, "assetId": &asset_id });
    tracked(
        "media_replace_shot_image",
        args,
        ::api::media_replace_shot_image(shot_id, asset_id),
    )
    .await
}

/// Fetch bounded previews for a list of asset ids (missing assets are skipped).
pub async fn media_previews(asset_ids: &[String]) -> HashMap<String, MediaPreview> {
    let mut previews = HashMap::new();
    for id in asset_ids {
        if previews.contains_key(id) {
            continue;
        }
        if let Ok(preview) = media_preview(id.clone()).await {
            previews.insert(id.clone(), preview);
        }
    }
    previews
}

pub async fn storyboard_get(episode_id: String) -> ApiResult<StoryboardResult> {
    let args = json!({ "episodeId": &episode_id });
    tracked("storyboard_get", args, ::api::storyboard_get(episode_id)).await
}

pub async fn storyboard_generate(episode_id: String) -> ApiResult<StoryboardResult> {
    let args = json!({ "episodeId": &episode_id });
    tracked(
        "storyboard_generate",
        args,
        ::api::storyboard_generate(episode_id),
    )
    .await
}

pub async fn storyboard_update_shot(
    shot_id: String,
    input: UpdateShotInput,
) -> ApiResult<StoryboardResult> {
    let args = json!({ "shotId": &shot_id, "input": &input });
    tracked(
        "storyboard_update_shot",
        args,
        ::api::storyboard_update_shot(shot_id, input),
    )
    .await
}

pub async fn storyboard_regenerate_prompt(shot_id: String) -> ApiResult<StoryboardResult> {
    let args = json!({ "shotId": &shot_id });
    tracked(
        "storyboard_regenerate_prompt",
        args,
        ::api::storyboard_regenerate_prompt(shot_id),
    )
    .await
}

pub async fn storyboard_regenerate_image(
    shot_id: String,
    input: RegenerateShotImageInput,
) -> ApiResult<StoryboardResult> {
    let args = json!({ "shotId": &shot_id, "input": &input });
    tracked(
        "storyboard_regenerate_image",
        args,
        ::api::storyboard_regenerate_image(shot_id, input),
    )
    .await
}

pub async fn storyboard_generate_episode_images(
    episode_id: String,
    input: EpisodeImageRequest,
) -> ApiResult<EpisodeImagesResult> {
    let args = json!({ "episodeId": &episode_id, "input": &input });
    tracked(
        "storyboard_generate_episode_images",
        args,
        ::api::storyboard_generate_episode_images(episode_id, input),
    )
    .await
}

pub async fn voice_generate_episode(
    episode_id: String,
    input: VoiceGenerateInput,
) -> ApiResult<VoiceGenerationResult> {
    let args = json!({ "episodeId": &episode_id, "input": &input });
    tracked(
        "voice_generate_episode",
        args,
        ::api::voice_generate_episode(episode_id, input),
    )
    .await
}

pub async fn voice_regenerate_line(
    episode_id: String,
    line_id: String,
    input: VoiceGenerateInput,
) -> ApiResult<VoiceGenerationResult> {
    let args = json!({ "episodeId": &episode_id, "lineId": &line_id, "input": &input });
    tracked(
        "voice_regenerate_line",
        args,
        ::api::voice_regenerate_line(episode_id, line_id, input),
    )
    .await
}

pub async fn voice_get_timings(episode_id: String) -> ApiResult<EpisodeTimings> {
    let args = json!({ "episodeId": &episode_id });
    tracked(
        "voice_get_timings",
        args,
        ::api::voice_get_timings(episode_id),
    )
    .await
}

pub async fn soundtrack_get(episode_id: String) -> ApiResult<SoundtrackSettings> {
    let args = json!({ "episodeId": &episode_id });
    tracked("soundtrack_get", args, ::api::soundtrack_get(episode_id)).await
}

pub async fn soundtrack_update(
    episode_id: String,
    input: UpdateSoundtrackInput,
) -> ApiResult<SoundtrackSettings> {
    let args = json!({ "episodeId": &episode_id, "input": &input });
    tracked(
        "soundtrack_update",
        args,
        ::api::soundtrack_update(episode_id, input),
    )
    .await
}

pub async fn soundtrack_import_music(
    episode_id: String,
    source_path: String,
    loop_music: Option<bool>,
) -> ApiResult<SoundtrackSettings> {
    let args =
        json!({ "episodeId": &episode_id, "sourcePath": &source_path, "loopMusic": loop_music });
    tracked(
        "soundtrack_import_music",
        args,
        ::api::soundtrack_import_music(episode_id, source_path, loop_music),
    )
    .await
}

pub async fn soundtrack_preview(episode_id: String) -> ApiResult<SoundtrackPreviewResult> {
    let args = json!({ "episodeId": &episode_id });
    tracked(
        "soundtrack_preview",
        args,
        ::api::soundtrack_preview(episode_id),
    )
    .await
}

pub async fn soundtrack_mix(episode_id: String) -> ApiResult<SoundtrackMixResult> {
    let args = json!({ "episodeId": &episode_id });
    tracked("soundtrack_mix", args, ::api::soundtrack_mix(episode_id)).await
}
