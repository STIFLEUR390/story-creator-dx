use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{ImportMediaInput, MediaAsset, MediaPreview, StoryboardResult};

#[post("/api/media_list")]
pub async fn media_list(
    project_id: String,
    kind: Option<String>,
    favorites_only: Option<bool>,
) -> ApiResult<Vec<MediaAsset>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::list_media(
            &connection,
            &state.paths,
            &project_id,
            kind.as_deref().filter(|value| !value.trim().is_empty()),
            favorites_only.unwrap_or(false),
        )
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, kind, favorites_only);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_import_file")]
pub async fn media_import_file(input: ImportMediaInput) -> ApiResult<MediaAsset> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::import_media_file(&connection, &state.paths, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_delete")]
pub async fn media_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::delete_media(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_set_favorite")]
pub async fn media_set_favorite(id: String, favorite: bool) -> ApiResult<MediaAsset> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::set_favorite(&connection, &state.paths, &id, favorite)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, favorite);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_preview")]
pub async fn media_preview(id: String) -> ApiResult<MediaPreview> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::get_preview(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_replace_shot_image")]
pub async fn media_replace_shot_image(
    shot_id: String,
    asset_id: String,
) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&shot_id)?;
        crate::security::validate_id_component(&asset_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::replace_shot_image(&connection, &state.paths, &shot_id, &asset_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (shot_id, asset_id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_replace_scene_image")]
pub async fn media_replace_scene_image(
    scene_id: String,
    asset_id: String,
) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&scene_id)?;
        crate::security::validate_id_component(&asset_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::library::replace_scene_image(&connection, &state.paths, &scene_id, &asset_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (scene_id, asset_id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
