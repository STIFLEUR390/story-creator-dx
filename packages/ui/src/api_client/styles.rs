use serde_json::json;

use api::error::ApiResult;
use api::models::{
    AnimationPreset, CreateStylePresetInput, PlatformPreset, ProjectAnimation, StylePreset,
    UpdateProjectAnimationInput, UpdateStylePresetInput,
};

use super::tracked;

pub async fn style_presets_list() -> ApiResult<Vec<StylePreset>> {
    tracked("style_presets_list", json!({}), ::api::style_presets_list()).await
}

pub async fn style_preset_create(input: CreateStylePresetInput) -> ApiResult<StylePreset> {
    let args = json!({ "input": &input });
    tracked(
        "style_preset_create",
        args,
        ::api::style_preset_create(input),
    )
    .await
}

pub async fn style_preset_update(
    id: String,
    input: UpdateStylePresetInput,
) -> ApiResult<StylePreset> {
    let args = json!({ "id": &id, "input": &input });
    tracked(
        "style_preset_update",
        args,
        ::api::style_preset_update(id, input),
    )
    .await
}

pub async fn style_preset_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("style_preset_delete", args, ::api::style_preset_delete(id)).await
}

pub async fn platform_presets_list() -> ApiResult<Vec<PlatformPreset>> {
    tracked(
        "platform_presets_list",
        json!({}),
        ::api::platform_presets_list(),
    )
    .await
}

pub async fn animation_presets_list() -> ApiResult<Vec<AnimationPreset>> {
    tracked(
        "animation_presets_list",
        json!({}),
        ::api::animation_presets_list(),
    )
    .await
}

pub async fn project_animation_get(project_id: String) -> ApiResult<ProjectAnimation> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "project_animation_get",
        args,
        ::api::project_animation_get(project_id),
    )
    .await
}

pub async fn project_animation_update(
    project_id: String,
    input: UpdateProjectAnimationInput,
) -> ApiResult<ProjectAnimation> {
    let args = json!({ "projectId": &project_id, "input": &input });
    tracked(
        "project_animation_update",
        args,
        ::api::project_animation_update(project_id, input),
    )
    .await
}
