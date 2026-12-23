use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::Utc;
use genai::adapter::AdapterKind;
use genai::chat::{ChatOptions, ChatRequest, ChatResponseFormat, JsonSpec};
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::{Client, ModelIden, ServiceTarget};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use uuid::Uuid;

use crate::ai_http::{join_url, send_json_with_retry, AiRequestError, DEFAULT_RETRY_BASE_MS};
use crate::error::{ApiError, ApiResult};
use crate::models::{
    CreateProviderInput, ModelValidation, ProviderAttempt, ProviderCapabilities, ProviderConfig,
    ProviderConnectionTest, ProviderModelValidation, ProviderModels, ProviderTextRequest,
    ProviderTextResponse, UpdateProviderInput,
};
use crate::secrets;

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn bool_from_int(value: i64) -> bool {
    value != 0
}

fn provider_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProviderConfig> {
    let models_json: String = row.get(4)?;
    let capabilities_json: String = row.get(5)?;
    let models: ProviderModels = serde_json::from_str(&models_json).unwrap_or_default();
    let capabilities: ProviderCapabilities =
        serde_json::from_str(&capabilities_json).unwrap_or_default();
    let id: String = row.get(0)?;
    Ok(ProviderConfig {
        env_var: secrets::env_var_name(&id),
        id,
        name: row.get(1)?,
        base_url: row.get(2)?,
        kind: row.get(3)?,
        models,
        capabilities,
        is_default: bool_from_int(row.get(6)?),
        priority: row.get(7)?,
        enabled: bool_from_int(row.get(8)?),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        has_api_key: false,
        api_key_source: None,
        api_key_error: None,
    })
}

const PROVIDER_COLUMNS: &str = "id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at";

fn attach_key_status(mut provider: ProviderConfig) -> ProviderConfig {
    let status = secrets::api_key_status(&provider.id);
    provider.has_api_key = status.configured;
    provider.api_key_source = status.source;
    provider.api_key_error = status.error;
    provider
}

fn validate_provider_id(id: &str) -> ApiResult<String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(ApiError::validation(
            "L'identifiant du provider doit contenir 1 à 64 caractères",
        ));
    }
    if !trimmed.chars().all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || character == '-'
            || character == '_'
    }) {
        return Err(ApiError::validation(
            "L'identifiant du provider accepte uniquement a-z, 0-9, '-' et '_'",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_provider_name(name: &str) -> ApiResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 120 {
        return Err(ApiError::validation(
            "Le nom du provider doit contenir 1 à 120 caractères",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_base_url(value: &str) -> ApiResult<String> {
    crate::security::validate_provider_url(value)
}

fn validate_kind(value: Option<&str>) -> ApiResult<String> {
    let kind = value.unwrap_or("openai-compatible").trim().to_lowercase();
    if !matches!(
        kind.as_str(),
        "openai-compatible" | "openrouter" | "local-kokoro" | crate::onemin::KIND
    ) {
        return Err(ApiError::validation(
            "Type de provider inconnu (attendu: openai-compatible, openrouter, onemin-ai ou local-kokoro)",
        ));
    }
    Ok(kind)
}

fn validate_models(models: ProviderModels) -> ApiResult<ProviderModels> {
    fn clean(values: Vec<String>, label: &str) -> ApiResult<Vec<String>> {
        let mut cleaned = Vec::new();
        for value in values {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.len() > 200 {
                return Err(ApiError::validation(format!(
                    "Nom de modèle {label} trop long (max 200 caractères)"
                )));
            }
            if !cleaned.iter().any(|existing| existing == trimmed) {
                cleaned.push(trimmed.to_string());
            }
        }
        if cleaned.len() > 100 {
            return Err(ApiError::validation(format!(
                "Trop de modèles {label} (max 100)"
            )));
        }
        Ok(cleaned)
    }
    Ok(ProviderModels {
        text: clean(models.text, "texte")?,
        image: clean(models.image, "image")?,
        tts: clean(models.tts, "tts")?,
    })
}

fn validate_priority(priority: i64) -> ApiResult<i64> {
    if !(0..=10_000).contains(&priority) {
        return Err(ApiError::validation(
            "La priorité doit être entre 0 et 10000",
        ));
    }
    Ok(priority)
}

pub fn list_providers(connection: &Connection) -> ApiResult<Vec<ProviderConfig>> {
    let sql = format!(
        "SELECT {PROVIDER_COLUMNS} FROM provider_configs ORDER BY priority ASC, created_at ASC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], provider_from_row)?;
    let mut providers = Vec::new();
    for row in rows {
        providers.push(attach_key_status(row?));
    }
    Ok(providers)
}

pub fn get_provider(connection: &Connection, id: &str) -> ApiResult<ProviderConfig> {
    let sql = format!("SELECT {PROVIDER_COLUMNS} FROM provider_configs WHERE id = ?1");
    let provider = connection
        .query_row(&sql, params![id], provider_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Provider '{id}' not found")))?;
    Ok(attach_key_status(provider))
}

pub fn create_provider(
    connection: &Connection,
    input: CreateProviderInput,
) -> ApiResult<ProviderConfig> {
    let id = match input.id {
        Some(value) if !value.trim().is_empty() => validate_provider_id(&value)?,
        _ => Uuid::new_v4().to_string(),
    };
    let name = validate_provider_name(&input.name)?;
    let kind = validate_kind(input.kind.as_deref())?;
    let base_url = if kind == "local-kokoro" {
        "local://kokoro".to_string()
    } else {
        validate_base_url(&input.base_url)?
    };
    let models = validate_models(input.models.unwrap_or_default())?;
    let capabilities = input.capabilities.unwrap_or_default();
    let priority = validate_priority(input.priority.unwrap_or(100))?;
    let enabled = input.enabled.unwrap_or(true);
    let is_default = input.is_default.unwrap_or(false);

    let exists: Option<String> = connection
        .query_row(
            "SELECT id FROM provider_configs WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_some() {
        return Err(ApiError::conflict(format!(
            "Provider '{id}' already exists"
        )));
    }
    if is_default {
        connection.execute("UPDATE provider_configs SET is_default = 0", [])?;
    }
    let timestamp = now();
    connection.execute(
        "INSERT INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            name,
            base_url,
            kind,
            serde_json::to_string(&models)?,
            serde_json::to_string(&capabilities)?,
            i64::from(is_default),
            priority,
            i64::from(enabled),
            timestamp,
            timestamp
        ],
    )?;
    get_provider(connection, &id)
}

pub fn update_provider(
    connection: &Connection,
    id: &str,
    input: UpdateProviderInput,
) -> ApiResult<ProviderConfig> {
    let current = get_provider(connection, id)?;
    let name = match input.name {
        Some(value) => validate_provider_name(&value)?,
        None => current.name,
    };
    let kind = match input.kind {
        Some(value) => validate_kind(Some(&value))?,
        None => current.kind,
    };
    let base_url = if kind == "local-kokoro" {
        "local://kokoro".to_string()
    } else {
        match input.base_url {
            Some(value) => validate_base_url(&value)?,
            None => current.base_url,
        }
    };
    let models = validate_models(input.models.unwrap_or(current.models))?;
    let capabilities = input.capabilities.unwrap_or(current.capabilities);
    let priority = validate_priority(input.priority.unwrap_or(current.priority))?;
    let enabled = input.enabled.unwrap_or(current.enabled);
    let is_default = input.is_default.unwrap_or(current.is_default);
    if is_default {
        connection.execute(
            "UPDATE provider_configs SET is_default = 0 WHERE id != ?1",
            params![id],
        )?;
    }
    let timestamp = now();
    connection.execute(
        "UPDATE provider_configs SET name = ?1, base_url = ?2, kind = ?3, models_json = ?4, capabilities_json = ?5, is_default = ?6, priority = ?7, enabled = ?8, updated_at = ?9 WHERE id = ?10",
        params![
            name,
            base_url,
            kind,
            serde_json::to_string(&models)?,
            serde_json::to_string(&capabilities)?,
            i64::from(is_default),
            priority,
            i64::from(enabled),
            timestamp,
            id
        ],
    )?;
    get_provider(connection, id)
}

pub fn delete_provider(connection: &Connection, id: &str) -> ApiResult<()> {
    get_provider(connection, id)?;
    connection.execute("DELETE FROM provider_configs WHERE id = ?1", params![id])?;
    let _ = secrets::delete_api_key(id);
    Ok(())
}

pub fn set_default_provider(connection: &Connection, id: &str) -> ApiResult<ProviderConfig> {
    get_provider(connection, id)?;
    connection.execute("UPDATE provider_configs SET is_default = 0", [])?;
    connection.execute(
        "UPDATE provider_configs SET is_default = 1, updated_at = ?1 WHERE id = ?2",
        params![now(), id],
    )?;
    get_provider(connection, id)
}

pub fn reset_default_providers(connection: &Connection) -> ApiResult<Vec<ProviderConfig>> {
    let timestamp = now();
    connection.execute("UPDATE provider_configs SET is_default = 0", [])?;
    let defaults = [
        (
            "local-kokoro",
            "TTS local (Kokoro)",
            "local://kokoro",
            "local-kokoro",
            r#"{"text":[],"image":[],"tts":["kokoro-82m"]}"#,
            r#"{"text":false,"image":false,"tts":true,"vision":false}"#,
            0i64,
            0i64,
            1i64,
        ),
        (
            "freellmapi",
            "FreeLLMAPI (priorité)",
            "https://ia-freellmapi.applix.fr/v1",
            "openai-compatible",
            r#"{"text":["auto","auto:smart","auto:fast","auto:balanced"],"image":["auto"],"tts":["auto"]}"#,
            r#"{"text":true,"image":true,"tts":true,"vision":true}"#,
            1,
            10,
            1,
        ),
        (
            "openrouter",
            "OpenRouter (secours)",
            "https://openrouter.ai/api/v1",
            "openrouter",
            r#"{"text":["openrouter/auto"],"image":["google/gemini-2.5-flash-image"],"tts":["fish-audio/s3-pro:free"]}"#,
            r#"{"text":true,"image":true,"tts":true,"vision":true}"#,
            0,
            20,
            1,
        ),
    ];
    for (id, name, base_url, kind, models, capabilities, is_default, priority, enabled) in defaults
    {
        connection.execute(
            "INSERT INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10) ON CONFLICT(id) DO UPDATE SET name = excluded.name, base_url = excluded.base_url, kind = excluded.kind, models_json = excluded.models_json, capabilities_json = excluded.capabilities_json, is_default = excluded.is_default, priority = excluded.priority, enabled = excluded.enabled, updated_at = excluded.updated_at",
            params![
                id,
                name,
                base_url,
                kind,
                models,
                capabilities,
                is_default,
                priority,
                enabled,
                timestamp
            ],
        )?;
    }
    list_providers(connection)
}

pub fn candidate_providers(
    connection: &Connection,
    preferred_id: Option<&str>,
    capability: &str,
) -> ApiResult<Vec<ProviderConfig>> {
    let mut providers: Vec<ProviderConfig> = list_providers(connection)?
        .into_iter()
        .filter(|provider| {
            provider.enabled
                && match capability {
                    "text" => provider.capabilities.text,
                    "image" => provider.capabilities.image,
                    "tts" => provider.capabilities.tts,
                    _ => false,
                }
        })
        .collect();

    if let Some(preferred_id) = preferred_id {
        if let Some(index) = providers
            .iter()
            .position(|provider| provider.id == preferred_id)
        {
            let provider = providers.remove(index);
            providers.insert(0, provider);
        }
    }

    Ok(providers)
}

fn extract_model_ids(payload: &Value) -> Vec<String> {
    let mut models = Vec::new();
    if let Some(data) = payload.get("data").and_then(Value::as_array) {
        for entry in data {
            if let Some(id) = entry.get("id").and_then(Value::as_str) {
                models.push(id.to_string());
            } else if let Some(id) = entry.as_str() {
                models.push(id.to_string());
            }
        }
    } else if let Some(data) = payload.as_array() {
        for entry in data {
            if let Some(id) = entry.as_str() {
                models.push(id.to_string());
            } else if let Some(id) = entry.get("id").and_then(Value::as_str) {
                models.push(id.to_string());
            }
        }
    }
    models
}

pub async fn fetch_provider_models(
    client: &reqwest::Client,
    provider: &ProviderConfig,
    api_key: &str,
    retry_base_delay_ms: u64,
) -> Result<Vec<String>, AiRequestError> {
    let url = join_url(&provider.base_url, "models");
    let response = send_json_with_retry(
        client,
        &provider.id,
        reqwest::Method::GET,
        &url,
        Some(api_key),
        None,
        retry_base_delay_ms,
    )
    .await?;
    let payload: Value = response.json().await.map_err(|error| {
        AiRequestError::new(
            &provider.id,
            None,
            format!("Réponse /models illisible: {error}"),
        )
    })?;
    let mut models = extract_model_ids(&payload);
    if provider.kind == "openrouter" {
        // OpenRouter exposes image and speech models on dedicated catalogs.
        for suffix in ["images/models", "audio/speech/models"] {
            let extra_url = join_url(&provider.base_url, suffix);
            if let Ok(response) = send_json_with_retry(
                client,
                &provider.id,
                reqwest::Method::GET,
                &extra_url,
                Some(api_key),
                None,
                retry_base_delay_ms,
            )
            .await
            {
                if let Ok(extra) = response.json::<Value>().await {
                    for id in extract_model_ids(&extra) {
                        if !models.iter().any(|existing| existing == &id) {
                            models.push(id);
                        }
                    }
                }
            }
        }
    }
    if models.is_empty() {
        return Err(AiRequestError::new(
            &provider.id,
            None,
            "Le fournisseur n'a retourné aucun modèle",
        ));
    }
    Ok(models)
}

fn model_available(model: &str, catalog: &[String]) -> bool {
    if catalog.iter().any(|entry| entry == model) {
        return true;
    }
    if model == "auto" || model.starts_with("auto:") {
        return !catalog.is_empty();
    }
    false
}

fn validate_model_list(models: &[String], catalog: &[String]) -> Vec<ModelValidation> {
    models
        .iter()
        .map(|model| ModelValidation {
            model: model.clone(),
            available: model_available(model, catalog),
        })
        .collect()
}

pub async fn test_provider_connection(
    client: &reqwest::Client,
    provider: &ProviderConfig,
) -> ProviderConnectionTest {
    let started = Instant::now();
    let validation = ProviderModelValidation {
        text: validate_model_list(&provider.models.text, &[]),
        image: validate_model_list(&provider.models.image, &[]),
        tts: validate_model_list(&provider.models.tts, &[]),
    };

    if provider.kind == "local-kokoro" {
        let catalog = provider.models.tts.clone();
        let validation = ProviderModelValidation {
            text: validate_model_list(&provider.models.text, &catalog),
            image: validate_model_list(&provider.models.image, &catalog),
            tts: validate_model_list(&provider.models.tts, &catalog),
        };
        return ProviderConnectionTest {
            ok: true,
            provider_id: provider.id.clone(),
            status: None,
            latency_ms: started.elapsed().as_millis() as u64,
            message: "TTS local Kokoro (hors ligne, sans clé API)".to_string(),
            models_count: catalog.len(),
            available_models: catalog,
            validation,
        };
    }

    let api_key = match secrets::require_api_key(&provider.id) {
        Ok(key) => key,
        Err(error) => {
            return ProviderConnectionTest {
                ok: false,
                provider_id: provider.id.clone(),
                status: None,
                latency_ms: started.elapsed().as_millis() as u64,
                message: error.message,
                models_count: 0,
                available_models: Vec::new(),
                validation,
            };
        }
    };

    match fetch_provider_models(client, provider, &api_key, DEFAULT_RETRY_BASE_MS).await {
        Ok(catalog) => {
            let validation = ProviderModelValidation {
                text: validate_model_list(&provider.models.text, &catalog),
                image: validate_model_list(&provider.models.image, &catalog),
                tts: validate_model_list(&provider.models.tts, &catalog),
            };
            let missing: Vec<String> = validation
                .text
                .iter()
                .chain(validation.image.iter())
                .chain(validation.tts.iter())
                .filter(|entry| !entry.available)
                .map(|entry| entry.model.clone())
                .collect();
            let message = if missing.is_empty() {
                format!("Connexion OK — {} modèles disponibles", catalog.len())
            } else {
                format!(
                    "Connexion OK mais modèles configurés absents du catalogue: {}",
                    missing.join(", ")
                )
            };
            ProviderConnectionTest {
                ok: true,
                provider_id: provider.id.clone(),
                status: Some(200),
                latency_ms: started.elapsed().as_millis() as u64,
                message,
                models_count: catalog.len(),
                available_models: catalog,
                validation,
            }
        }
        Err(error) => ProviderConnectionTest {
            ok: false,
            provider_id: provider.id.clone(),
            status: error.status,
            latency_ms: started.elapsed().as_millis() as u64,
            message: error.message,
            models_count: 0,
            available_models: Vec::new(),
            validation,
        },
    }
}

pub async fn generate_text(
    db: Arc<Mutex<Connection>>,
    request: ProviderTextRequest,
) -> ApiResult<ProviderTextResponse> {
    let prompt = request.prompt.trim().to_string();
    if prompt.is_empty() {
        return Err(ApiError::validation("Le prompt ne peut pas être vide"));
    }
    if prompt.len() > 200_000 {
        return Err(ApiError::validation("Le prompt est trop long"));
    }
    if let Some(temperature) = request.temperature {
        if !(0.0..=2.0).contains(&temperature) {
            return Err(ApiError::validation(
                "La température doit être comprise entre 0 et 2",
            ));
        }
    }

    let (preferred_id, candidates) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        let explicit = request.provider_id.clone();
        if let Some(provider_id) = explicit.as_deref() {
            get_provider(&connection, provider_id)?;
        }
        let preferred = match explicit {
            Some(provider_id) => Some(provider_id),
            None => match request.project_id.as_deref() {
                Some(project_id) => {
                    let provider_id: Option<String> = connection
                        .query_row(
                            "SELECT provider_id FROM projects WHERE id = ?1",
                            params![project_id],
                            |row| row.get(0),
                        )
                        .optional()?
                        .ok_or_else(|| {
                            ApiError::not_found(format!("Project '{project_id}' not found"))
                        })?;
                    provider_id
                }
                None => None,
            },
        };
        let candidates = candidate_providers(&connection, preferred.as_deref(), "text")?;
        (preferred, candidates)
    };

    if candidates.is_empty() {
        return Err(ApiError::validation(
            "Aucun provider texte activé n'est configuré",
        ));
    }

    let mut attempts = Vec::new();
    let mut last_error: Option<ApiError> = None;

    for (index, provider) in candidates.iter().enumerate() {
        let is_preferred = Some(provider.id.as_str()) == preferred_id.as_deref()
            || (preferred_id.is_none() && index == 0);
        let model = if is_preferred {
            request
                .model
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned)
                .or_else(|| provider.models.text.first().cloned())
        } else {
            provider.models.text.first().cloned()
        };
        let Some(model) = model else {
            let message = format!(
                "Aucun modèle texte configuré pour le provider '{}'",
                provider.id
            );
            attempts.push(ProviderAttempt {
                provider_id: provider.id.clone(),
                model: String::new(),
                ok: false,
                error: Some(message.clone()),
            });
            last_error = Some(ApiError::validation(message));
            continue;
        };

        let api_key = match secrets::require_api_key(&provider.id) {
            Ok(key) => key,
            Err(error) => {
                attempts.push(ProviderAttempt {
                    provider_id: provider.id.clone(),
                    model: model.clone(),
                    ok: false,
                    error: Some(error.message.clone()),
                });
                last_error = Some(error);
                continue;
            }
        };

        match execute_genai_chat(provider, &api_key, &model, &request, &prompt).await {
            Ok((text, parsed_json)) => {
                attempts.push(ProviderAttempt {
                    provider_id: provider.id.clone(),
                    model: model.clone(),
                    ok: true,
                    error: None,
                });
                return Ok(ProviderTextResponse {
                    text,
                    json: parsed_json,
                    provider_id: provider.id.clone(),
                    model,
                    attempts,
                });
            }
            Err(error) => {
                attempts.push(ProviderAttempt {
                    provider_id: provider.id.clone(),
                    model: model.clone(),
                    ok: false,
                    error: Some(error.message.clone()),
                });
                last_error = Some(error.to_api_error());
            }
        }
    }

    let mut error = last_error.unwrap_or_else(|| {
        ApiError::new(
            "PROVIDER_ERROR",
            "Tous les providers texte ont échoué sans détail",
        )
    });
    error.message = format!(
        "{} (tentatives: {})",
        error.message,
        attempts
            .iter()
            .map(|attempt| format!(
                "{}:{}={}",
                attempt.provider_id,
                attempt.model,
                if attempt.ok {
                    "ok".to_string()
                } else {
                    attempt.error.clone().unwrap_or_default()
                }
            ))
            .collect::<Vec<_>>()
            .join("; ")
    );
    Err(error)
}

async fn execute_genai_chat(
    provider: &ProviderConfig,
    api_key: &str,
    model: &str,
    request: &ProviderTextRequest,
    prompt: &str,
) -> Result<(String, Option<Value>), AiRequestError> {
    let base_url = crate::security::validate_provider_url(&provider.base_url)
        .map_err(|error| AiRequestError::new(&provider.id, None, error.message))?;
    let parsed_url = reqwest::Url::parse(&base_url)
        .map_err(|error| AiRequestError::new(&provider.id, None, error.to_string()))?;
    crate::security::validate_url_resolution(&parsed_url, true)
        .await
        .map_err(|error| AiRequestError::new(&provider.id, None, error))?;
    let endpoint = Endpoint::from_owned(format!("{}/", base_url.trim_end_matches('/')));
    let auth = AuthData::from_single(api_key.to_string());
    let target_resolver = ServiceTargetResolver::from_resolver_fn(
        move |target: ServiceTarget| -> Result<ServiceTarget, genai::resolver::Error> {
            let model_name = target.model.model_name.clone();
            Ok(ServiceTarget {
                endpoint: endpoint.clone(),
                auth: auth.clone(),
                model: ModelIden::new(AdapterKind::OpenAI, model_name),
            })
        },
    );
    let http = crate::ai_http::ai_http_client().map_err(|error| {
        AiRequestError::new(
            &provider.id,
            None,
            format!("Impossible de créer le client HTTP: {error}"),
        )
    })?;
    let client = Client::builder()
        .with_reqwest(http)
        .with_service_target_resolver(target_resolver)
        .build()
        .map_err(|error| {
            AiRequestError::new(
                &provider.id,
                None,
                format!("Impossible de créer le client genai: {error}"),
            )
        })?;

    let mut chat_request = ChatRequest::from_user(prompt.to_string());
    if let Some(system) = request
        .system
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        chat_request = chat_request.with_system(system.to_string());
    }

    let mut options = ChatOptions::default();
    if let Some(temperature) = request.temperature {
        options = options.with_temperature(f64::from(temperature));
    }
    if let Some(max_tokens) = request.max_tokens {
        options = options.with_max_tokens(max_tokens);
    }
    if let Some(schema) = &request.json_schema {
        if schema.name.trim().is_empty() {
            return Err(AiRequestError::new(
                &provider.id,
                None,
                "Le nom du schéma JSON ne peut pas être vide",
            ));
        }
        let mut spec = JsonSpec::new(schema.name.clone(), schema.schema.clone());
        if let Some(description) = &schema.description {
            spec = spec.with_description(description.clone());
        }
        options = options.with_response_format(ChatResponseFormat::JsonSpec(spec));
    }

    let response = client
        .exec_chat(model, chat_request, Some(&options))
        .await
        .map_err(|error| {
            AiRequestError::new(
                &provider.id,
                None,
                format!("Échec de la génération texte: {error}"),
            )
        })?;

    let text = response
        .first_text()
        .map(ToOwned::to_owned)
        .ok_or_else(|| {
            AiRequestError::new(
                &provider.id,
                None,
                "Le provider n'a retourné aucun contenu texte",
            )
        })?;

    let parsed_json = match &request.json_schema {
        Some(_) => Some(serde_json::from_str::<Value>(&text).map_err(|error| {
            AiRequestError::new(
                &provider.id,
                None,
                format!("Sortie JSON structurée invalide: {error}"),
            )
        })?),
        None => None,
    };

    Ok((text, parsed_json))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    struct MockRequest {
        method: String,
        path: String,
        body: String,
    }

    struct MockResponse {
        status: u16,
        body: String,
    }

    struct MockServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        requests: Arc<Mutex<Vec<MockRequest>>>,
    }

    impl MockServer {
        fn start<F>(handler: F) -> Self
        where
            F: Fn(&MockRequest) -> MockResponse + Send + Sync + 'static,
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop_ref = Arc::clone(&stop);
            let requests_ref = Arc::clone(&requests);
            let handler = Arc::new(handler);
            let handle = thread::spawn(move || {
                while !stop_ref.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let mut buffer = Vec::new();
                            let mut chunk = [0u8; 4096];
                            let header_end;
                            loop {
                                match stream.read(&mut chunk) {
                                    Ok(0) => {
                                        header_end = None;
                                        break;
                                    }
                                    Ok(read) => {
                                        buffer.extend_from_slice(&chunk[..read]);
                                        if let Some(position) = buffer
                                            .windows(4)
                                            .position(|window| window == b"\r\n\r\n")
                                        {
                                            header_end = Some(position + 4);
                                            break;
                                        }
                                    }
                                    Err(_) => {
                                        header_end = None;
                                        break;
                                    }
                                }
                            }
                            let Some(header_end) = header_end else {
                                continue;
                            };
                            let headers =
                                String::from_utf8_lossy(&buffer[..header_end]).to_string();
                            let content_length: usize = headers
                                .lines()
                                .find_map(|line| {
                                    line.to_lowercase()
                                        .strip_prefix("content-length:")
                                        .and_then(|value| value.trim().parse().ok())
                                })
                                .unwrap_or(0);
                            while buffer.len() < header_end + content_length {
                                match stream.read(&mut chunk) {
                                    Ok(0) => break,
                                    Ok(read) => buffer.extend_from_slice(&chunk[..read]),
                                    Err(_) => break,
                                }
                            }
                            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
                            let request_line = headers.lines().next().unwrap_or_default();
                            let mut parts = request_line.split_whitespace();
                            let method = parts.next().unwrap_or_default().to_string();
                            let path = parts.next().unwrap_or_default().to_string();
                            let request = MockRequest { method, path, body };
                            let response = handler(&request);
                            requests_ref.lock().unwrap().push(request);
                            let reason = match response.status {
                                200 => "OK",
                                500 => "Internal Server Error",
                                429 => "Too Many Requests",
                                _ => "Status",
                            };
                            let payload = format!(
                                "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                response.status,
                                reason,
                                response.body.len(),
                                response.body
                            );
                            let _ = stream.write_all(payload.as_bytes());
                            let _ = stream.flush();
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                base_url: format!("http://{addr}/v1"),
                stop,
                handle: Some(handle),
                requests,
            }
        }
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn chat_completion_body(content: &str) -> String {
        json!({
            "id": "chatcmpl-test",
            "object": "chat.completion",
            "created": 1,
            "model": "auto",
            "choices": [{
                "index": 0,
                "message": {"role": "assistant", "content": content},
                "finish_reason": "stop"
            }],
            "usage": {"prompt_tokens": 3, "completion_tokens": 2, "total_tokens": 5}
        })
        .to_string()
    }

    fn setup() -> (tempfile::TempDir, Arc<Mutex<Connection>>) {
        let dir = tempdir().unwrap();
        let connection = open_database(&dir.path().join("app-data/test.db")).unwrap();
        (dir, Arc::new(Mutex::new(connection)))
    }

    #[test]
    fn seeds_two_provider_profiles_and_validates_crud() {
        let (_dir, db) = setup();
        let connection = db.lock().unwrap();
        let providers = list_providers(&connection).unwrap();
        let free = providers
            .iter()
            .find(|provider| provider.id == "freellmapi")
            .unwrap();
        let openrouter = providers
            .iter()
            .find(|provider| provider.id == "openrouter")
            .unwrap();
        assert_eq!(free.base_url, "https://ia-freellmapi.applix.fr/v1");
        assert_eq!(openrouter.base_url, "https://openrouter.ai/api/v1");
        assert!(free.priority < openrouter.priority);

        let created = create_provider(
            &connection,
            CreateProviderInput {
                id: Some("custom-provider".into()),
                name: "Custom".into(),
                base_url: "https://example.com/v1/".into(),
                models: Some(ProviderModels {
                    text: vec!["model-a".into(), "model-a".into()],
                    image: vec![],
                    tts: vec![],
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(created.base_url, "https://example.com/v1");
        assert_eq!(created.models.text, vec!["model-a"]);
        assert_eq!(created.env_var, "STORY_CREATOR_API_KEY_CUSTOM_PROVIDER");

        let updated = update_provider(
            &connection,
            "custom-provider",
            UpdateProviderInput {
                name: Some("Custom 2".into()),
                priority: Some(5),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.name, "Custom 2");
        assert_eq!(updated.priority, 5);

        let bad_url = create_provider(
            &connection,
            CreateProviderInput {
                name: "Bad".into(),
                base_url: "ftp://example.com".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(bad_url.code, "VALIDATION_ERROR");

        delete_provider(&connection, "custom-provider").unwrap();
        assert_eq!(
            get_provider(&connection, "custom-provider")
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn serializes_provider_without_exposing_api_key() {
        let (_dir, db) = setup();
        let var = secrets::env_var_name("secret-test-provider");
        unsafe {
            std::env::set_var(&var, "sk-super-secret");
        }
        let connection = db.lock().unwrap();
        let provider = create_provider(
            &connection,
            CreateProviderInput {
                id: Some("secret-test-provider".into()),
                name: "Secret".into(),
                base_url: "https://example.com/v1".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(provider.has_api_key);
        assert_eq!(provider.api_key_source.as_deref(), Some("env"));
        let serialized = serde_json::to_string(&provider).unwrap();
        assert!(!serialized.contains("sk-super-secret"));
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[test]
    fn project_export_never_contains_api_keys() {
        use crate::models::CreateProjectInput;
        use crate::storage::{create_project, export_project_zip, StoragePaths};
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let secret = "sk-ne-doit-jamais-fuiter-123";
        let var = secrets::env_var_name("freellmapi");
        unsafe {
            std::env::set_var(&var, secret);
        }
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Projet export".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let archive = dir.path().join("export.zip");
        export_project_zip(&connection, &paths, &project.id, archive.to_str().unwrap()).unwrap();
        let file = std::fs::File::open(&archive).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("manifest.json").unwrap(), &mut manifest)
            .unwrap();
        assert!(!manifest.contains(secret));
        assert!(!manifest.contains("apiKey"));
        let providers_json = serde_json::to_string(&list_providers(&connection).unwrap()).unwrap();
        assert!(!providers_json.contains(secret));
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    async fn tests_connection_and_validates_models() {
        let server = MockServer::start(|request| {
            assert_eq!(request.method, "GET");
            assert_eq!(request.path, "/v1/models");
            MockResponse {
                status: 200,
                body: json!({
                    "data": [
                        {"id": "auto"},
                        {"id": "model-a"},
                        {"id": "image-model"}
                    ]
                })
                .to_string(),
            }
        });
        let (_dir, db) = setup();
        let var = secrets::env_var_name("models-test");
        unsafe {
            std::env::set_var(&var, "test-key");
        }
        let provider = {
            let connection = db.lock().unwrap();
            create_provider(
                &connection,
                CreateProviderInput {
                    id: Some("models-test".into()),
                    name: "Models".into(),
                    base_url: server.base_url.clone(),
                    models: Some(ProviderModels {
                        text: vec!["model-a".into(), "missing-model".into()],
                        image: vec!["image-model".into()],
                        tts: vec![],
                    }),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let client = reqwest::Client::new();
        let result = test_provider_connection(&client, &provider).await;
        assert!(result.ok, "{}", result.message);
        assert_eq!(result.models_count, 3);
        assert!(result.validation.text[0].available);
        assert!(!result.validation.text[1].available);
        assert!(result.validation.image[0].available);
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    async fn genai_generates_structured_json_with_custom_service_target_resolver() {
        let server =
            MockServer::start(|request| {
                assert_eq!(request.method, "POST");
                assert_eq!(request.path, "/v1/chat/completions");
                let payload: Value = serde_json::from_str(&request.body).unwrap();
                let messages = payload["messages"].as_array().unwrap();
                assert!(messages.iter().any(|message| message["role"] == "system"
                    && message["content"] == "Réponds en JSON"));
                assert!(messages
                    .iter()
                    .any(|message| message["role"] == "user"
                        && message["content"] == "Donne un titre"));
                MockResponse {
                    status: 200,
                    body: chat_completion_body(r#"{"title":"Le baobab magique"}"#),
                }
            });
        let (_dir, db) = setup();
        let var = secrets::env_var_name("genai-primary");
        unsafe {
            std::env::set_var(&var, "test-key");
        }
        {
            let connection = db.lock().unwrap();
            create_provider(
                &connection,
                CreateProviderInput {
                    id: Some("genai-primary".into()),
                    name: "GenAI".into(),
                    base_url: server.base_url.clone(),
                    priority: Some(1),
                    models: Some(ProviderModels {
                        text: vec!["auto".into()],
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let response = generate_text(
            Arc::clone(&db),
            ProviderTextRequest {
                provider_id: Some("genai-primary".into()),
                system: Some("Réponds en JSON".into()),
                prompt: "Donne un titre".into(),
                json_schema: Some(crate::models::JsonSchemaSpec {
                    name: "title".into(),
                    description: None,
                    schema: json!({
                        "type": "object",
                        "properties": {"title": {"type": "string"}},
                        "required": ["title"],
                        "additionalProperties": false
                    }),
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(response.provider_id, "genai-primary");
        assert_eq!(response.json.unwrap()["title"], "Le baobab magique");
        assert_eq!(response.attempts.len(), 1);
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    #[ignore = "requires a real FreeLLMAPI key in STORY_CREATOR_API_KEY_FREELLMAPI"]
    async fn real_freellmapi_smoke_test() {
        let (_dir, db) = setup();
        let provider = {
            let connection = db.lock().unwrap();
            get_provider(&connection, "freellmapi").unwrap()
        };
        let client = crate::ai_http::ai_http_client().unwrap();
        let connection_test = test_provider_connection(&client, &provider).await;
        assert!(connection_test.ok, "{}", connection_test.message);
        assert!(connection_test.models_count > 0);
        assert!(connection_test
            .validation
            .text
            .iter()
            .all(|entry| entry.available));

        let response = generate_text(
            Arc::clone(&db),
            ProviderTextRequest {
                provider_id: Some("freellmapi".into()),
                prompt: "Réponds uniquement avec un objet JSON contenant les clés ok=true et message=\"bonjour\"."
                    .into(),
                json_schema: Some(crate::models::JsonSchemaSpec {
                    name: "smoke".into(),
                    description: None,
                    schema: json!({
                        "type": "object",
                        "properties": {
                            "ok": {"type": "boolean"},
                            "message": {"type": "string"}
                        },
                        "required": ["ok", "message"],
                        "additionalProperties": false
                    }),
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(response.provider_id, "freellmapi");
        assert_eq!(response.json.unwrap()["ok"], true);
    }

    #[tokio::test]
    #[ignore = "requires a real OpenRouter key in STORY_CREATOR_API_KEY_OPENROUTER"]
    async fn real_openrouter_smoke_test() {
        let (_dir, db) = setup();
        let provider = {
            let connection = db.lock().unwrap();
            get_provider(&connection, "openrouter").unwrap()
        };
        let client = crate::ai_http::ai_http_client().unwrap();
        let connection_test = test_provider_connection(&client, &provider).await;
        assert!(connection_test.ok, "{}", connection_test.message);
        assert!(connection_test.models_count > 0);
        assert!(
            connection_test
                .validation
                .text
                .iter()
                .all(|entry| entry.available),
            "{:?}",
            connection_test.validation.text
        );
        assert!(
            connection_test
                .validation
                .image
                .iter()
                .all(|entry| entry.available),
            "{:?}",
            connection_test.validation.image
        );
        assert!(
            connection_test
                .validation
                .tts
                .iter()
                .all(|entry| entry.available),
            "{:?}",
            connection_test.validation.tts
        );

        let response = generate_text(
            Arc::clone(&db),
            ProviderTextRequest {
                provider_id: Some("openrouter".into()),
                prompt: "Réponds uniquement avec un objet JSON contenant ok=true et message=\"bonjour\"."
                    .into(),
                json_schema: Some(crate::models::JsonSchemaSpec {
                    name: "smoke".into(),
                    description: None,
                    schema: json!({
                        "type": "object",
                        "properties": {
                            "ok": {"type": "boolean"},
                            "message": {"type": "string"}
                        },
                        "required": ["ok", "message"],
                        "additionalProperties": false
                    }),
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(response.provider_id, "openrouter");
        assert_eq!(response.json.unwrap()["ok"], true);
    }

    #[tokio::test]
    async fn generate_text_falls_back_to_second_provider_on_failure() {
        let failing = MockServer::start(|_request| MockResponse {
            status: 500,
            body: json!({"error": "boom"}).to_string(),
        });
        let healthy = MockServer::start(|_request| MockResponse {
            status: 200,
            body: chat_completion_body("Réponse de secours"),
        });
        let (_dir, db) = setup();
        let primary_var = secrets::env_var_name("fallback-primary");
        let secondary_var = secrets::env_var_name("fallback-secondary");
        unsafe {
            std::env::set_var(&primary_var, "test-key-1");
            std::env::set_var(&secondary_var, "test-key-2");
        }
        {
            let connection = db.lock().unwrap();
            create_provider(
                &connection,
                CreateProviderInput {
                    id: Some("fallback-primary".into()),
                    name: "Primary".into(),
                    base_url: failing.base_url.clone(),
                    priority: Some(1),
                    ..Default::default()
                },
            )
            .unwrap();
            create_provider(
                &connection,
                CreateProviderInput {
                    id: Some("fallback-secondary".into()),
                    name: "Secondary".into(),
                    base_url: healthy.base_url.clone(),
                    priority: Some(2),
                    models: Some(ProviderModels {
                        text: vec!["auto".into()],
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let response = generate_text(
            Arc::clone(&db),
            ProviderTextRequest {
                provider_id: Some("fallback-primary".into()),
                prompt: "Bonjour".into(),
                model: Some("auto".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(response.provider_id, "fallback-secondary");
        assert_eq!(response.text, "Réponse de secours");
        assert_eq!(response.attempts.len(), 2);
        assert!(!response.attempts[0].ok);
        assert!(response.attempts[1].ok);
        assert_eq!(healthy.requests.lock().unwrap().len(), 1);
        assert!(!failing.requests.lock().unwrap().is_empty());
        unsafe {
            std::env::remove_var(&primary_var);
            std::env::remove_var(&secondary_var);
        }
    }

    #[test]
    fn reset_restores_seeded_providers_and_keeps_custom_ones() {
        let (_dir, db) = setup();
        let connection = db.lock().unwrap();
        update_provider(
            &connection,
            "freellmapi",
            UpdateProviderInput {
                base_url: Some("https://example.com/v1".into()),
                priority: Some(99),
                ..Default::default()
            },
        )
        .unwrap();
        create_provider(
            &connection,
            CreateProviderInput {
                id: Some("custom-kept".into()),
                name: "Custom".into(),
                base_url: "https://example.com/v2".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let providers = reset_default_providers(&connection).unwrap();
        let free = providers
            .iter()
            .find(|provider| provider.id == "freellmapi")
            .unwrap();
        assert_eq!(free.base_url, "https://ia-freellmapi.applix.fr/v1");
        assert_eq!(free.priority, 10);
        assert!(providers
            .iter()
            .any(|provider| provider.id == "custom-kept"));
    }
}
