use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{SubtitleResult, SubtitleStyle, UpdateSubtitleStyleInput};

#[post("/api/subtitle_style_get")]
pub async fn subtitle_style_get(project_id: String) -> ApiResult<SubtitleStyle> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::subtitles::get_subtitle_style(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/subtitle_style_update")]
pub async fn subtitle_style_update(
    project_id: String,
    input: UpdateSubtitleStyleInput,
) -> ApiResult<SubtitleStyle> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::subtitles::update_subtitle_style(&connection, &state.paths, &project_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/subtitle_fonts_list")]
pub async fn subtitle_fonts_list() -> ApiResult<Vec<String>> {
    #[cfg(feature = "server")]
    {
        Ok(crate::subtitles::list_fonts())
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/subtitles_generate")]
pub async fn subtitles_generate(
    episode_id: String,
    platform_preset_id: Option<String>,
) -> ApiResult<SubtitleResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        if let Some(platform) = platform_preset_id.as_deref() {
            if !platform.trim().is_empty() {
                crate::security::validate_id_component(platform)?;
            }
        }
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::subtitles::generate_subtitles(
            &connection,
            &state.paths,
            &episode_id,
            platform_preset_id.as_deref(),
        )
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, platform_preset_id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
