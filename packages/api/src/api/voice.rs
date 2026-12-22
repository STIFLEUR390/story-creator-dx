use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{EpisodeTimings, VoiceGenerateInput, VoiceGenerationResult};

#[post("/api/voice_get_timings")]
pub async fn voice_get_timings(episode_id: String) -> ApiResult<EpisodeTimings> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::voice::get_episode_timings(&connection, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/voice_generate_episode")]
pub async fn voice_generate_episode(
    episode_id: String,
    input: VoiceGenerateInput,
) -> ApiResult<VoiceGenerationResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        crate::voice::generate_episode_voice(db, &paths, &client, &episode_id, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/voice_regenerate_line")]
pub async fn voice_regenerate_line(
    episode_id: String,
    line_id: String,
    input: VoiceGenerateInput,
) -> ApiResult<VoiceGenerationResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        crate::security::validate_id_component(&line_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        let mut request = input;
        request.line_ids = Some(vec![line_id]);
        request.force = Some(true);
        crate::voice::generate_episode_voice(db, &paths, &client, &episode_id, request).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, line_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
