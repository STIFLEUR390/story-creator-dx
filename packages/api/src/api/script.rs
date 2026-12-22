use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    CreateLineInput, CreateSceneInput, RegenerateLineInput, ScriptManifest, ScriptSplitInput,
    UpdateEpisodeInput, UpdateLineInput, UpdateSceneInput,
};

#[cfg(feature = "server")]
fn validate_ids(ids: &[String]) -> ApiResult<()> {
    for id in ids {
        crate::security::validate_id_component(id)?;
    }
    Ok(())
}

#[post("/api/script_get")]
pub async fn script_get(project_id: String) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::script_get(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/script_split_text")]
pub async fn script_split_text(input: ScriptSplitInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.project_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        crate::script::split_text(db, &paths, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/episode_update")]
pub async fn episode_update(id: String, input: UpdateEpisodeInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::update_episode(&connection, &state.paths, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/episodes_reorder")]
pub async fn episodes_reorder(
    project_id: String,
    ordered_ids: Vec<String>,
) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        validate_ids(&ordered_ids)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::reorder_episodes(&connection, &state.paths, &project_id, &ordered_ids)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, ordered_ids);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/scene_create")]
pub async fn scene_create(input: CreateSceneInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::create_scene(&connection, &state.paths, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/scene_update")]
pub async fn scene_update(id: String, input: UpdateSceneInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::update_scene(&connection, &state.paths, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/scene_delete")]
pub async fn scene_delete(id: String) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::delete_scene(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/scenes_reorder")]
pub async fn scenes_reorder(
    episode_id: String,
    ordered_ids: Vec<String>,
) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        validate_ids(&ordered_ids)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::reorder_scenes(&connection, &state.paths, &episode_id, &ordered_ids)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, ordered_ids);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/line_create")]
pub async fn line_create(input: CreateLineInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::create_line(&connection, &state.paths, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/line_update")]
pub async fn line_update(id: String, input: UpdateLineInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::update_line(&connection, &state.paths, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/line_delete")]
pub async fn line_delete(id: String) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::delete_line(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/lines_reorder")]
pub async fn lines_reorder(
    episode_id: String,
    ordered_ids: Vec<String>,
) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        validate_ids(&ordered_ids)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::script::reorder_lines(&connection, &state.paths, &episode_id, &ordered_ids)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, ordered_ids);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/line_regenerate")]
pub async fn line_regenerate(id: String, input: RegenerateLineInput) -> ApiResult<ScriptManifest> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        crate::script::regenerate_line(db, &paths, &id, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
