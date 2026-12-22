use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    SoundtrackMixResult, SoundtrackPreviewResult, SoundtrackSettings, UpdateSoundtrackInput,
};

#[post("/api/soundtrack_get")]
pub async fn soundtrack_get(episode_id: String) -> ApiResult<SoundtrackSettings> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::soundtrack::get_soundtrack(&connection, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/soundtrack_update")]
pub async fn soundtrack_update(
    episode_id: String,
    input: UpdateSoundtrackInput,
) -> ApiResult<SoundtrackSettings> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::soundtrack::update_soundtrack(&connection, &state.paths, &episode_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/soundtrack_import_music")]
pub async fn soundtrack_import_music(
    episode_id: String,
    source_path: String,
    loop_music: Option<bool>,
) -> ApiResult<SoundtrackSettings> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::soundtrack::import_music(
            &connection,
            &state.paths,
            &episode_id,
            &source_path,
            loop_music,
        )
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, source_path, loop_music);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/soundtrack_preview")]
pub async fn soundtrack_preview(episode_id: String) -> ApiResult<SoundtrackPreviewResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::soundtrack::preview_episode(&connection, &state.paths, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/soundtrack_mix")]
pub async fn soundtrack_mix(episode_id: String) -> ApiResult<SoundtrackMixResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::soundtrack::mix_episode(&connection, &state.paths, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
