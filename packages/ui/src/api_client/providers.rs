use serde_json::json;

use api::error::ApiResult;
use api::models::{
    CreateProviderInput, ProviderConfig, ProviderConnectionTest, ProviderTextRequest,
    ProviderTextResponse, UpdateProviderInput,
};

use super::tracked;

pub async fn providers_list() -> ApiResult<Vec<ProviderConfig>> {
    tracked("providers_list", json!({}), ::api::providers_list()).await
}

pub async fn provider_create(input: CreateProviderInput) -> ApiResult<ProviderConfig> {
    let args = json!({ "input": &input });
    tracked("provider_create", args, ::api::provider_create(input)).await
}

pub async fn provider_update(id: String, input: UpdateProviderInput) -> ApiResult<ProviderConfig> {
    let args = json!({ "id": &id, "input": &input });
    tracked("provider_update", args, ::api::provider_update(id, input)).await
}

pub async fn provider_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("provider_delete", args, ::api::provider_delete(id)).await
}

pub async fn provider_set_default(id: String) -> ApiResult<ProviderConfig> {
    let args = json!({ "id": &id });
    tracked(
        "provider_set_default",
        args,
        ::api::provider_set_default(id),
    )
    .await
}

pub async fn provider_set_api_key(
    provider_id: String,
    api_key: String,
) -> ApiResult<ProviderConfig> {
    // Never log the secret value, only which provider received a key.
    let args = json!({ "providerId": &provider_id, "apiKey": "[REDACTED]" });
    tracked(
        "provider_set_api_key",
        args,
        ::api::provider_set_api_key(provider_id, api_key),
    )
    .await
}

pub async fn provider_delete_api_key(provider_id: String) -> ApiResult<ProviderConfig> {
    let args = json!({ "providerId": &provider_id });
    tracked(
        "provider_delete_api_key",
        args,
        ::api::provider_delete_api_key(provider_id),
    )
    .await
}

pub async fn provider_test_connection(id: String) -> ApiResult<ProviderConnectionTest> {
    let args = json!({ "id": &id });
    tracked(
        "provider_test_connection",
        args,
        ::api::provider_test_connection(id),
    )
    .await
}

pub async fn provider_reset_defaults() -> ApiResult<Vec<ProviderConfig>> {
    tracked(
        "provider_reset_defaults",
        json!({}),
        ::api::provider_reset_defaults(),
    )
    .await
}

pub async fn provider_generate_text(
    request: ProviderTextRequest,
) -> ApiResult<ProviderTextResponse> {
    let args = json!({ "request": &request });
    tracked(
        "provider_generate_text",
        args,
        ::api::provider_generate_text(request),
    )
    .await
}
