use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{EpisodeImageRequest, EpisodeImagesResult};

#[post("/api/storyboard_generate_episode_images")]
pub async fn storyboard_generate_episode_images(
    episode_id: String,
    input: EpisodeImageRequest,
) -> ApiResult<EpisodeImagesResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&episode_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let paths = state.paths.clone();
        let client = state.http.clone();
        crate::production::generate_episode_images_default(db, &paths, &client, &episode_id, input)
            .await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (episode_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
