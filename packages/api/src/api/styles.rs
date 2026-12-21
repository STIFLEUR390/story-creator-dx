use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    CreateLocationInput, CreateStylePresetInput, Location, PromptBuildInput, PromptBuildResult,
    StylePreset, UpdateLocationInput, UpdateStylePresetInput,
};

#[post("/api/style_presets_list")]
pub async fn style_presets_list() -> ApiResult<Vec<StylePreset>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::list_styles(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/style_preset_get")]
pub async fn style_preset_get(id: String) -> ApiResult<StylePreset> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::get_style(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/style_preset_create")]
pub async fn style_preset_create(input: CreateStylePresetInput) -> ApiResult<StylePreset> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::create_style(&connection, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/style_preset_update")]
pub async fn style_preset_update(
    id: String,
    input: UpdateStylePresetInput,
) -> ApiResult<StylePreset> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let style = crate::presets::update_style(&connection, &id, input)?;
        sync_all_manifests(&connection, state)?;
        Ok(style)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/style_preset_delete")]
pub async fn style_preset_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::delete_style(&connection, &id)?;
        sync_all_manifests(&connection, state)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/locations_list")]
pub async fn locations_list(project_id: Option<String>) -> ApiResult<Vec<Location>> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::list_locations(&connection, project_id.as_deref())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/location_create")]
pub async fn location_create(input: CreateLocationInput) -> ApiResult<Location> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let project_id = input.project_id.clone();
        let location = crate::presets::create_location(&connection, input)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &project_id)?;
        Ok(location)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/location_update")]
pub async fn location_update(id: String, input: UpdateLocationInput) -> ApiResult<Location> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let location = crate::presets::update_location(&connection, &id, input)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &location.project_id)?;
        Ok(location)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/location_delete")]
pub async fn location_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let location = crate::presets::get_location(&connection, &id)?;
        crate::presets::delete_location(&connection, &id)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &location.project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/prompt_build_image")]
pub async fn prompt_build_image(input: PromptBuildInput) -> ApiResult<PromptBuildResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::prompts::build_image_prompt(&connection, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[cfg(feature = "server")]
fn sync_all_manifests(
    connection: &rusqlite::Connection,
    state: &crate::state::AppState,
) -> ApiResult<()> {
    let mut statement = connection.prepare("SELECT id FROM projects")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut project_ids = Vec::new();
    for row in rows {
        project_ids.push(row?);
    }
    for project_id in project_ids {
        crate::storage::sync_project_manifest(connection, &state.paths, &project_id)?;
    }
    Ok(())
}
