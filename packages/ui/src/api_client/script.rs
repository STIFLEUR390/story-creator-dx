use serde_json::json;

use api::error::ApiResult;
use api::models::{
    CreateLineInput, CreateSceneInput, RegenerateLineInput, ScriptManifest, ScriptSplitInput,
    UpdateEpisodeInput, UpdateLineInput, UpdateSceneInput,
};

use super::tracked;

pub async fn script_get(project_id: String) -> ApiResult<ScriptManifest> {
    let args = json!({ "projectId": &project_id });
    tracked("script_get", args, ::api::script_get(project_id)).await
}

pub async fn script_split_text(input: ScriptSplitInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "input": &input });
    tracked("script_split_text", args, ::api::script_split_text(input)).await
}

pub async fn episode_update(id: String, input: UpdateEpisodeInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id, "input": &input });
    tracked("episode_update", args, ::api::episode_update(id, input)).await
}

pub async fn scene_create(input: CreateSceneInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "input": &input });
    tracked("scene_create", args, ::api::scene_create(input)).await
}

pub async fn scene_update(id: String, input: UpdateSceneInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id, "input": &input });
    tracked("scene_update", args, ::api::scene_update(id, input)).await
}

pub async fn scene_delete(id: String) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id });
    tracked("scene_delete", args, ::api::scene_delete(id)).await
}

pub async fn line_create(input: CreateLineInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "input": &input });
    tracked("line_create", args, ::api::line_create(input)).await
}

pub async fn line_update(id: String, input: UpdateLineInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id, "input": &input });
    tracked("line_update", args, ::api::line_update(id, input)).await
}

pub async fn line_delete(id: String) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id });
    tracked("line_delete", args, ::api::line_delete(id)).await
}

pub async fn line_regenerate(id: String, input: RegenerateLineInput) -> ApiResult<ScriptManifest> {
    let args = json!({ "id": &id, "input": &input });
    tracked("line_regenerate", args, ::api::line_regenerate(id, input)).await
}
