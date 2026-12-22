use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{ContactSheetResult, StoryboardResult, UpdateReviewInput};

#[post("/api/review_update_shot")]
pub async fn review_update_shot(
    shot_id: String,
    input: UpdateReviewInput,
) -> ApiResult<StoryboardResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&shot_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::review::update_shot_review(&connection, &state.paths, &shot_id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (shot_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/review_generate_contact_sheet")]
pub async fn review_generate_contact_sheet(episode_id: String) -> ApiResult<ContactSheetResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::review::generate_contact_sheet(&connection, &state.paths, &episode_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = episode_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
