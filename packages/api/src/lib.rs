//! Shared fullstack server functions and backend for Story Creator DX.

pub mod error;
pub mod models;

#[cfg(feature = "server")]
mod binaries;
#[cfg(feature = "server")]
mod db;
#[cfg(feature = "server")]
mod jobs;
#[cfg(feature = "server")]
mod security;
#[cfg(feature = "server")]
mod seed;
#[cfg(feature = "server")]
mod state;
#[cfg(feature = "server")]
mod storage;

mod api;
pub use api::*;

use dioxus::prelude::*;

/// Echo the user input on the server.
#[post("/api/echo")]
pub async fn echo(input: String) -> Result<String, ServerFnError> {
    Ok(input)
}
