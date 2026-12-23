//! Shared fullstack server functions and backend for Story Creator DX.

#[cfg(feature = "server")]
mod bible;
pub mod error;
pub mod models;

#[cfg(feature = "server")]
mod ai_http;
#[cfg(feature = "server")]
mod binaries;
#[cfg(feature = "server")]
mod db;
#[cfg(feature = "server")]
mod desktop_bridge;
#[cfg(feature = "server")]
mod images;
#[cfg(feature = "server")]
mod jobs;
#[cfg(feature = "server")]
mod kokoro;
#[cfg(feature = "server")]
mod library;
#[cfg(feature = "server")]
mod local_tts;
#[cfg(feature = "server")]
pub mod observability;
#[cfg(feature = "server")]
mod onemin;
#[cfg(feature = "server")]
mod phonetic;
#[cfg(feature = "server")]
mod platform;
#[cfg(feature = "server")]
mod presets;
#[cfg(feature = "server")]
mod production;
#[cfg(feature = "server")]
mod prompts;
#[cfg(feature = "server")]
mod pronunciation;
#[cfg(feature = "server")]
mod providers;
#[cfg(feature = "server")]
mod qa;
#[cfg(feature = "server")]
mod render;
#[cfg(feature = "server")]
mod review;
#[cfg(feature = "server")]
mod script;
#[cfg(feature = "server")]
mod secrets;
#[cfg(feature = "server")]
mod security;
#[cfg(feature = "server")]
mod seed;
#[cfg(feature = "server")]
mod soundtrack;
#[cfg(feature = "server")]
mod state;
#[cfg(feature = "server")]
mod storage;
#[cfg(feature = "server")]
mod storyboard;
#[cfg(feature = "server")]
mod subtitles;
#[cfg(feature = "server")]
mod transfer;
#[cfg(feature = "server")]
mod tts;
#[cfg(feature = "server")]
mod voice;

mod api;
pub use api::*;
#[cfg(feature = "server")]
pub use desktop_bridge::{register_desktop_ops, BoxApiFuture, DesktopOps};

use dioxus::prelude::*;

/// Echo the user input on the server.
#[post("/api/echo")]
pub async fn echo(input: String) -> Result<String, ServerFnError> {
    Ok(input)
}
