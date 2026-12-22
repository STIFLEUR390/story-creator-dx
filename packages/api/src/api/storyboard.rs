use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{RegenerateShotImageInput, StoryboardResult, UpdateShotInput};

#[post("/api/storyboard_get")]
pub async fn storyboard_get(episode_id: String) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storyboard::get_storyboard(&connection, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/storyboard_generate")]
pub async fn storyboard_generate(episode_id: String) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storyboard::generate_storyboard(&connection, &state.paths, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/storyboard_update_shot")]
pub async fn storyboard_update_shot(
    shot_id: String,
    input: UpdateShotInput,
) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&shot_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storyboard::update_shot(&connection, &state.paths, &shot_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (shot_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/storyboard_regenerate_prompt")]
pub async fn storyboard_regenerate_prompt(shot_id: String) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&shot_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storyboard::regenerate_shot_prompt(&connection, &state.paths, &shot_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = shot_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/storyboard_regenerate_image")]
pub async fn storyboard_regenerate_image(
    shot_id: String,
    input: RegenerateShotImageInput,
) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&shot_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        crate::storyboard::regenerate_shot_image(db, &paths, &client, &shot_id, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (shot_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
