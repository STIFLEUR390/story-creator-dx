use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    CreateVoiceProfileInput, ImageBatchInput, ImageBatchResult, TtsSynthesizeInput,
    TtsSynthesizeResult, TtsVoiceOption, UpdateVoiceProfileInput, VoiceProfile,
};

#[post("/api/voice_profiles_list")]
pub async fn voice_profiles_list(project_id: Option<String>) -> ApiResult<Vec<VoiceProfile>> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::presets::list_voice_profiles(&connection, project_id.as_deref())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/voice_profile_create")]
pub async fn voice_profile_create(input: CreateVoiceProfileInput) -> ApiResult<VoiceProfile> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = input.project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let profile = crate::presets::create_voice_profile(&connection, input)?;
        if let Some(project_id) = profile.project_id.as_deref() {
            crate::storage::sync_project_manifest(&connection, &state.paths, project_id)?;
        }
        Ok(profile)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/voice_profile_update")]
pub async fn voice_profile_update(
    id: String,
    input: UpdateVoiceProfileInput,
) -> ApiResult<VoiceProfile> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let profile = crate::presets::update_voice_profile(&connection, &id, input)?;
        if let Some(project_id) = profile.project_id.as_deref() {
            crate::storage::sync_project_manifest(&connection, &state.paths, project_id)?;
        }
        Ok(profile)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/voice_profile_delete")]
pub async fn voice_profile_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let project_id = crate::presets::get_voice_profile(&connection, &id)?.project_id;
        crate::presets::delete_voice_profile(&connection, &id)?;
        if let Some(project_id) = project_id.as_deref() {
            crate::storage::sync_project_manifest(&connection, &state.paths, project_id)?;
        }
        Ok(())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/tts_list_voices")]
pub async fn tts_list_voices() -> ApiResult<Vec<TtsVoiceOption>> {
    #[cfg(feature = "server")]
    {
        Ok(crate::presets::tts_voice_catalog())
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_synthesize_speech")]
pub async fn media_synthesize_speech(input: TtsSynthesizeInput) -> ApiResult<TtsSynthesizeResult> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = input.project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        crate::tts::synthesize_speech_default(db, &paths, &client, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/media_generate_images")]
pub async fn media_generate_images(input: ImageBatchInput) -> ApiResult<ImageBatchResult> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = input.project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        crate::images::generate_images_batch_default(db, &paths, &client, input).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
