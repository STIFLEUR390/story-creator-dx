use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    AnimationPreset, PlatformPreset, ProjectAnimation, UpdateProjectAnimationInput,
};

#[post("/api/platform_presets_list")]
pub async fn platform_presets_list() -> ApiResult<Vec<PlatformPreset>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::platform::list_platforms(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/platform_preset_get")]
pub async fn platform_preset_get(id: String) -> ApiResult<PlatformPreset> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::platform::get_platform(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/animation_presets_list")]
pub async fn animation_presets_list() -> ApiResult<Vec<AnimationPreset>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::platform::list_animation_presets(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_animation_get")]
pub async fn project_animation_get(project_id: String) -> ApiResult<ProjectAnimation> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::platform::get_project_animation(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_animation_update")]
pub async fn project_animation_update(
    project_id: String,
    input: UpdateProjectAnimationInput,
) -> ApiResult<ProjectAnimation> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::platform::update_project_animation(&connection, &state.paths, &project_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
