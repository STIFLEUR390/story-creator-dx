use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    Character, CreateCharacterInput, ProjectBible, UpdateCharacterInput, UpdateProjectBibleInput,
};

#[post("/api/project_bible_get")]
pub async fn project_bible_get(project_id: String) -> ApiResult<ProjectBible> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::get_project_bible(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_bible_update")]
pub async fn project_bible_update(
    project_id: String,
    input: UpdateProjectBibleInput,
) -> ApiResult<ProjectBible> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::update_project_bible(&connection, &state.paths, &project_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/characters_list")]
pub async fn characters_list(project_id: String) -> ApiResult<Vec<Character>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::list_characters(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/character_create")]
pub async fn character_create(input: CreateCharacterInput) -> ApiResult<Character> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&input.project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::create_character(&connection, &state.paths, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/character_update")]
pub async fn character_update(id: String, input: UpdateCharacterInput) -> ApiResult<Character> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::update_character(&connection, &state.paths, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/character_delete")]
pub async fn character_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::bible::delete_character(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
