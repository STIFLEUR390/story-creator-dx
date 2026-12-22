//! Shared UI for Story Creator DX (Dioxus 0.7 fullstack).

pub mod api_client;
mod app;
mod components;
mod debug;
mod features;
pub mod redaction;
mod state;
pub mod utils;

pub use app::{App, Route};
