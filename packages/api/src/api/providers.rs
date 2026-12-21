use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    CreateProviderInput, ProviderConfig, ProviderConnectionTest, ProviderTextRequest,
    ProviderTextResponse, UpdateProviderInput,
};

#[post("/api/providers_list")]
pub async fn providers_list() -> ApiResult<Vec<ProviderConfig>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::list_providers(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_get")]
pub async fn provider_get(id: String) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::get_provider(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_create")]
pub async fn provider_create(input: CreateProviderInput) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::create_provider(&connection, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_update")]
pub async fn provider_update(id: String, input: UpdateProviderInput) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::update_provider(&connection, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_delete")]
pub async fn provider_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::delete_provider(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_set_default")]
pub async fn provider_set_default(id: String) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::set_default_provider(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_set_api_key")]
pub async fn provider_set_api_key(
    provider_id: String,
    api_key: String,
) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::get_provider(&connection, &provider_id)?;
        crate::secrets::store_api_key(&provider_id, &api_key)?;
        crate::providers::get_provider(&connection, &provider_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (provider_id, api_key);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_delete_api_key")]
pub async fn provider_delete_api_key(provider_id: String) -> ApiResult<ProviderConfig> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::get_provider(&connection, &provider_id)?;
        crate::secrets::delete_api_key(&provider_id)?;
        crate::providers::get_provider(&connection, &provider_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = provider_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_test_connection")]
pub async fn provider_test_connection(id: String) -> ApiResult<ProviderConnectionTest> {
    #[cfg(feature = "server")]
    {
        let provider = {
            let state = crate::state::state()?;
            let connection = state.lock_db()?;
            crate::providers::get_provider(&connection, &id)?
        };
        let state = crate::state::state()?;
        Ok(crate::providers::test_provider_connection(&state.http, &provider).await)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_list_models")]
pub async fn provider_list_models(id: String) -> ApiResult<Vec<String>> {
    #[cfg(feature = "server")]
    {
        let provider = {
            let state = crate::state::state()?;
            let connection = state.lock_db()?;
            crate::providers::get_provider(&connection, &id)?
        };
        let api_key = crate::secrets::require_api_key(&provider.id)?;
        let state = crate::state::state()?;
        crate::providers::fetch_provider_models(
            &state.http,
            &provider,
            &api_key,
            crate::ai_http::DEFAULT_RETRY_BASE_MS,
        )
        .await
        .map_err(|error| error.to_api_error())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_reset_defaults")]
pub async fn provider_reset_defaults() -> ApiResult<Vec<ProviderConfig>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::providers::reset_default_providers(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/provider_generate_text")]
pub async fn provider_generate_text(
    request: ProviderTextRequest,
) -> ApiResult<ProviderTextResponse> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        crate::providers::generate_text(db, request).await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = request;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
