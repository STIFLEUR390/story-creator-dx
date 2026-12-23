use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    FileTransfer, Job, RenderInput, RenderOutputFile, RenderPreview, RenderQaReport,
};

#[post("/api/render_start")]
pub async fn render_start(input: RenderInput) -> ApiResult<Job> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.episode_id)?;
        let state = crate::state::state()?;
        let project_id = {
            let connection = state.lock_db()?;
            crate::render::episode_project_id(&connection, &input.episode_id)?
        };
        crate::render::render_start(&state.jobs, project_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/render_preview")]
pub async fn render_preview(
    episode_id: String,
    platform_preset_id: String,
) -> ApiResult<RenderPreview> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        crate::security::validate_id_component(&platform_preset_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::render::render_preview(&connection, &state.paths, &episode_id, &platform_preset_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, platform_preset_id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/render_validate")]
pub async fn render_validate(
    episode_id: String,
    platform_preset_id: String,
) -> ApiResult<RenderQaReport> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        crate::security::validate_id_component(&platform_preset_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let (project_id, episode_number): (String, i64) = connection
            .query_row(
                "SELECT project_id, number FROM episodes WHERE id = ?1",
                rusqlite::params![episode_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| crate::error::ApiError::not_found("Épisode introuvable"))?;
        let platform = crate::platform::get_platform(&connection, &platform_preset_id)?;
        let relative = format!("out/{episode_number:02}-{}.mp4", platform.slug);
        let video_path = crate::security::resolve_inside_project(
            &state.paths,
            &project_id,
            &relative,
            &["out"],
        )?;
        if !video_path.is_file() {
            return Err(crate::error::ApiError::not_found(format!(
                "Rendu introuvable: {relative}"
            )));
        }
        let subtitle = crate::subtitles::generate_subtitles(
            &connection,
            &state.paths,
            &episode_id,
            Some(&platform_preset_id),
        )
        .ok();
        crate::storage::get_project(&connection, &project_id)?;
        crate::qa::validate_render(
            &connection,
            &state.paths,
            &episode_id,
            &platform_preset_id,
            &video_path,
            subtitle.as_ref(),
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

#[post("/api/render_outputs_list")]
pub async fn render_outputs_list(episode_id: String) -> ApiResult<Vec<RenderOutputFile>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::transfer::list_render_outputs(&connection, &state.paths, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/render_output_transfer")]
pub async fn render_output_transfer(
    episode_id: String,
    file_name: String,
) -> ApiResult<FileTransfer> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::transfer::transfer_render_output(&connection, &state.paths, &episode_id, &file_name)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, file_name);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
