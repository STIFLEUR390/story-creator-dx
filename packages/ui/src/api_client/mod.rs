//! Typed client for every server function used by the UI, one module per domain.
//! Components never call `api::*` directly: all calls go through this layer and
//! are recorded (with redaction) in the development DebugPanel.

use serde::Serialize;
use serde_json::Value;

use api::error::ApiResult;

mod desktop;
mod jobs;
mod local_tts;
mod media;
mod projects;
mod pronunciation;
mod providers;
mod render;
mod script;
mod settings;
mod styles;
mod transfer;

pub use desktop::*;
pub use jobs::*;
pub use local_tts::*;
pub use media::*;
pub use projects::*;
pub use pronunciation::*;
pub use providers::*;
pub use render::*;
pub use script::*;
pub use settings::*;
pub use styles::*;
pub use transfer::*;

pub(crate) async fn tracked<T: Serialize>(
    name: &'static str,
    args: Value,
    future: impl std::future::Future<Output = ApiResult<T>>,
) -> ApiResult<T> {
    let result = future.await;
    #[cfg(debug_assertions)]
    crate::debug::record_api(name, args, &result);
    #[cfg(not(debug_assertions))]
    {
        let _ = (name, args);
    }
    result
}

/// Convert a transport/server-function error into the same user-facingApiError shape.
pub fn normalize_error(error: impl std::fmt::Display) -> api::error::ApiError {
    api::error::ApiError::internal(error.to_string())
}
