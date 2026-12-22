use serde_json::json;

use api::error::ApiResult;
use api::models::{Job, RenderInput, RenderPreview, RenderQaReport, SubtitleResult};

use super::tracked;

pub async fn render_start(input: RenderInput) -> ApiResult<Job> {
    let args = json!({ "input": &input });
    tracked("render_start", args, ::api::render_start(input)).await
}

pub async fn render_preview(
    episode_id: String,
    platform_preset_id: String,
) -> ApiResult<RenderPreview> {
    let args = json!({ "episodeId": &episode_id, "platformPresetId": &platform_preset_id });
    tracked(
        "render_preview",
        args,
        ::api::render_preview(episode_id, platform_preset_id),
    )
    .await
}

pub async fn render_validate(
    episode_id: String,
    platform_preset_id: String,
) -> ApiResult<RenderQaReport> {
    let args = json!({ "episodeId": &episode_id, "platformPresetId": &platform_preset_id });
    tracked(
        "render_validate",
        args,
        ::api::render_validate(episode_id, platform_preset_id),
    )
    .await
}

pub async fn subtitles_generate(
    episode_id: String,
    platform_preset_id: Option<String>,
) -> ApiResult<SubtitleResult> {
    let args = json!({ "episodeId": &episode_id, "platformPresetId": &platform_preset_id });
    tracked(
        "subtitles_generate",
        args,
        ::api::subtitles_generate(episode_id, platform_preset_id),
    )
    .await
}
