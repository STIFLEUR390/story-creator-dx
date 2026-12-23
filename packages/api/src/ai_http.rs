use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, Method, Response, StatusCode};
use serde_json::Value;

use crate::error::ApiError;

pub const DEFAULT_RETRY_BASE_MS: u64 = 200;
pub const MAX_ATTEMPTS: usize = 4;

#[derive(Debug, Clone)]
pub struct AiRequestError {
    pub provider_id: String,
    pub status: Option<u16>,
    pub message: String,
}

impl AiRequestError {
    pub fn new(provider_id: &str, status: Option<u16>, message: impl Into<String>) -> Self {
        Self {
            provider_id: provider_id.to_string(),
            status,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self.status {
            Some(401) | Some(403) => "PROVIDER_AUTH_ERROR",
            Some(402) => "PROVIDER_PAYMENT_REQUIRED",
            Some(429) => "PROVIDER_RATE_LIMIT",
            Some(status) if (500..=599).contains(&status) => "PROVIDER_SERVER_ERROR",
            Some(_) => "PROVIDER_HTTP_ERROR",
            None => "PROVIDER_NETWORK_ERROR",
        }
    }

    pub fn to_api_error(&self) -> ApiError {
        ApiError::new(
            self.code(),
            format!("[{}] {}", self.provider_id, self.message),
        )
    }
}

pub fn join_url(base_url: &str, path: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let path = path.trim_start_matches('/');
    format!("{base}/{path}")
}

fn retryable_status(status: StatusCode) -> bool {
    matches!(
        status.as_u16(),
        408 | 425 | 429 | 500 | 502 | 503 | 504 | 520 | 521 | 522 | 523 | 524
    )
}

fn truncate_body(body: &str) -> String {
    let trimmed = body.trim();
    let mut result: String = trimmed.chars().take(400).collect();
    if trimmed.chars().count() > 400 {
        result.push('…');
    }
    result
}

fn error_for_status(provider_id: &str, status: StatusCode, body: &str) -> AiRequestError {
    let code = status.as_u16();
    let detail = truncate_body(body);
    let message = match code {
        401 | 403 => format!("Clé API refusée (HTTP {code}). {detail}"),
        402 => format!("Crédit/quota épuisé (HTTP 402). {detail}"),
        429 => format!("Limite de débit atteinte (HTTP 429). {detail}"),
        500..=599 => format!("Erreur serveur du fournisseur (HTTP {code}). {detail}"),
        _ => format!("Requête refusée (HTTP {code}). {detail}"),
    };
    AiRequestError::new(provider_id, Some(code), message)
}

async fn read_error_body(response: Response) -> String {
    response.text().await.unwrap_or_default()
}

pub async fn send_json_with_retry(
    client: &Client,
    provider_id: &str,
    method: Method,
    url: &str,
    api_key: Option<&str>,
    body: Option<&Value>,
    retry_base_delay_ms: u64,
) -> Result<Response, AiRequestError> {
    send_json_with_retry_auth(
        client,
        provider_id,
        method,
        url,
        api_key.map(KeyAuth::Bearer),
        body,
        retry_base_delay_ms,
    )
    .await
}

/// Some providers (1min.ai) authenticate their proprietary endpoints with an
/// `API-KEY` header instead of `Authorization: Bearer`.
pub async fn send_json_with_retry_api_key(
    client: &Client,
    provider_id: &str,
    method: Method,
    url: &str,
    api_key: &str,
    body: Option<&Value>,
    retry_base_delay_ms: u64,
) -> Result<Response, AiRequestError> {
    send_json_with_retry_auth(
        client,
        provider_id,
        method,
        url,
        Some(KeyAuth::ApiKey(api_key)),
        body,
        retry_base_delay_ms,
    )
    .await
}

enum KeyAuth<'a> {
    Bearer(&'a str),
    ApiKey(&'a str),
}

async fn send_json_with_retry_auth(
    client: &Client,
    provider_id: &str,
    method: Method,
    url: &str,
    auth: Option<KeyAuth<'_>>,
    body: Option<&Value>,
    retry_base_delay_ms: u64,
) -> Result<Response, AiRequestError> {
    let url = crate::security::validate_outbound_url(url, true)
        .map_err(|error| AiRequestError::new(provider_id, None, error.message))?;
    crate::security::validate_url_resolution(&url, true)
        .await
        .map_err(|error| AiRequestError::new(provider_id, None, error))?;
    let mut last_error: Option<AiRequestError> = None;

    for attempt in 0..MAX_ATTEMPTS {
        if attempt > 0 {
            let delay = retry_base_delay_ms
                .saturating_mul(1u64 << (attempt - 1).min(4))
                .min(3_000);
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }

        let mut request = client.request(method.clone(), url.clone());
        match &auth {
            Some(KeyAuth::Bearer(key)) => request = request.bearer_auth(*key),
            Some(KeyAuth::ApiKey(key)) => request = request.header("API-KEY", *key),
            None => {}
        }
        if let Some(body) = body {
            request = request.json(body);
        }

        match request.send().await {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    return Ok(response);
                }
                let body = read_error_body(response).await;
                let error = error_for_status(provider_id, status, &body);
                if !retryable_status(status) {
                    return Err(error);
                }
                last_error = Some(error);
            }
            Err(error) => {
                let message = if error.is_timeout() {
                    "Délai d'attente dépassé".to_string()
                } else {
                    format!("Erreur réseau: {error}")
                };
                last_error = Some(AiRequestError::new(provider_id, None, message));
            }
        }
    }

    Err(last_error.unwrap_or_else(|| {
        AiRequestError::new(
            provider_id,
            None,
            "Échec de la requête après plusieurs tentatives",
        )
    }))
}

fn same_origin_redirect_policy() -> Policy {
    Policy::custom(|attempt| {
        if attempt.previous().len() >= 3 {
            return attempt.error("too many redirects");
        }
        let Some(initial) = attempt.previous().first() else {
            return attempt.follow();
        };
        let target = attempt.url();
        let same_origin = initial.scheme() == target.scheme()
            && initial.host_str() == target.host_str()
            && initial.port_or_known_default() == target.port_or_known_default();
        if !same_origin || crate::security::validate_outbound_url(target.as_str(), true).is_err() {
            return attempt.error("redirect refused");
        }
        attempt.follow()
    })
}

pub fn ai_http_client() -> reqwest::Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(15))
        .redirect(same_origin_redirect_policy())
        .build()
}
