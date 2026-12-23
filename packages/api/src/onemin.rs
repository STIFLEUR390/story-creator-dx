//! 1min.ai provider adapter.
//!
//! Text goes through the OpenAI-compatible endpoint (`/openai/v1`, Bearer
//! auth). Image generation and text-to-speech only exist on the proprietary
//! AI Feature API (`/api/features`, `API-KEY` header), which answers with an
//! `aiRecord` whose asset is exposed as a signed `temporaryUrl` to download.

use reqwest::Client;
use serde_json::{json, Value};

use crate::ai_http::{send_json_with_retry_api_key, AiRequestError};

pub const KIND: &str = "onemin-ai";

const MAX_POLLS: usize = 60;
const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(3);
const MAX_ASSET_BYTES: usize = 100 * 1024 * 1024;

fn origin(base_url: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(base_url)
        .map_err(|error| format!("URL du provider invalide: {error}"))?;
    Ok(url.origin().ascii_serialization())
}

fn features_url(base_url: &str) -> Result<String, String> {
    Ok(format!("{}/api/features", origin(base_url)?))
}

fn results_url(base_url: &str, uuid: &str) -> Result<String, String> {
    Ok(format!("{}/api/results/{uuid}", origin(base_url)?))
}

fn parse_size(size: &str) -> (u32, u32) {
    let mut parts = size.split('x');
    let width = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1024);
    let height = parts
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1024);
    (width, height)
}

pub fn image_body(model: &str, prompt: &str, size: &str) -> Value {
    let (width, height) = parse_size(size);
    json!({
        "type": "IMAGE_GENERATOR",
        "model": model,
        "promptObject": {
            "prompt": prompt,
            "width": width,
            "height": height,
            "n": 1,
        },
    })
}

pub fn tts_body(model: &str, text: &str, voice: Option<&str>, format: &str) -> Value {
    let response_format = match format {
        "mp3" | "opus" | "aac" | "flac" | "wav" | "pcm" => format,
        _ => "mp3",
    };
    json!({
        "type": "TEXT_TO_SPEECH",
        "model": model,
        "conversationId": "TEXT_TO_SPEECH",
        "promptObject": {
            "text": text,
            "voice": voice.unwrap_or("alloy"),
            "response_format": response_format,
        },
    })
}

/// Runs an AI Feature request and returns the final `aiRecord`, polling the
/// Get Result API while its status is `PROCESSING`.
pub async fn run_feature(
    client: &Client,
    provider_id: &str,
    base_url: &str,
    api_key: &str,
    body: Value,
    retry_base_delay_ms: u64,
) -> Result<Value, AiRequestError> {
    let url =
        features_url(base_url).map_err(|error| AiRequestError::new(provider_id, None, error))?;
    let response = send_json_with_retry_api_key(
        client,
        provider_id,
        reqwest::Method::POST,
        &url,
        api_key,
        Some(&body),
        retry_base_delay_ms,
    )
    .await?;
    let payload = response.json::<Value>().await.map_err(|error| {
        AiRequestError::new(
            provider_id,
            None,
            format!("Réponse 1min.ai illisible: {error}"),
        )
    })?;
    let mut record = payload.get("aiRecord").cloned().unwrap_or(payload);
    let mut status = record
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let uuid = record
        .get("uuid")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut polls = 0;
    while status == "PROCESSING" && !uuid.is_empty() && polls < MAX_POLLS {
        polls += 1;
        tokio::time::sleep(POLL_INTERVAL).await;
        let poll_url = results_url(base_url, &uuid)
            .map_err(|error| AiRequestError::new(provider_id, None, error))?;
        let response = send_json_with_retry_api_key(
            client,
            provider_id,
            reqwest::Method::GET,
            &poll_url,
            api_key,
            None,
            retry_base_delay_ms,
        )
        .await?;
        let payload = response.json::<Value>().await.map_err(|error| {
            AiRequestError::new(
                provider_id,
                None,
                format!("Réponse 1min.ai illisible: {error}"),
            )
        })?;
        record = payload.get("aiRecord").cloned().unwrap_or(payload);
        status = record
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
    }
    if status == "PROCESSING" {
        return Err(AiRequestError::new(
            provider_id,
            None,
            "Délai dépassé en attendant le résultat 1min.ai",
        ));
    }
    if status == "FAILURE" {
        return Err(AiRequestError::new(
            provider_id,
            None,
            "La génération 1min.ai a échoué",
        ));
    }
    Ok(record)
}

pub fn temporary_url(record: &Value) -> Option<&str> {
    record
        .get("temporaryUrl")
        .and_then(Value::as_str)
        .filter(|url| !url.trim().is_empty())
}

/// Downloads the signed asset URL returned in an `aiRecord`.
pub async fn download_asset(
    client: &Client,
    provider_id: &str,
    url: &str,
) -> Result<Vec<u8>, AiRequestError> {
    let url = crate::security::validate_remote_asset_url(url)
        .map_err(|error| AiRequestError::new(provider_id, None, error))?;
    crate::security::validate_url_resolution(&url, false)
        .await
        .map_err(|error| AiRequestError::new(provider_id, None, error))?;
    let response = client.get(url.as_str()).send().await.map_err(|error| {
        AiRequestError::new(
            provider_id,
            None,
            format!("Téléchargement du résultat impossible: {error}"),
        )
    })?;
    if !response.status().is_success() {
        return Err(AiRequestError::new(
            provider_id,
            Some(response.status().as_u16()),
            format!(
                "Téléchargement du résultat refusé (HTTP {})",
                response.status()
            ),
        ));
    }
    if let Some(length) = response.content_length() {
        if length as usize > MAX_ASSET_BYTES {
            return Err(AiRequestError::new(
                provider_id,
                None,
                "Résultat 1min.ai trop volumineux (> 100 Mo)",
            ));
        }
    }
    let bytes = response.bytes().await.map_err(|error| {
        AiRequestError::new(
            provider_id,
            None,
            format!("Lecture du résultat impossible: {error}"),
        )
    })?;
    if bytes.len() > MAX_ASSET_BYTES {
        return Err(AiRequestError::new(
            provider_id,
            None,
            "Résultat 1min.ai trop volumineux (> 100 Mo)",
        ));
    }
    Ok(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_url_keeps_the_origin_only() {
        assert_eq!(
            features_url("https://api.1min.ai/openai/v1").unwrap(),
            "https://api.1min.ai/api/features"
        );
        assert_eq!(
            results_url("https://api.1min.ai/openai/v1", "abc").unwrap(),
            "https://api.1min.ai/api/results/abc"
        );
    }

    #[test]
    fn image_body_parses_the_size() {
        let body = image_body("qwen-image-3.0", "un baobab", "1024x1792");
        assert_eq!(body["promptObject"]["width"], 1024);
        assert_eq!(body["promptObject"]["height"], 1792);
        assert_eq!(body["type"], "IMAGE_GENERATOR");
    }

    #[test]
    fn tts_body_falls_back_to_mp3() {
        let body = tts_body("tts-1", "bonjour", Some("nova"), "webm");
        assert_eq!(body["promptObject"]["response_format"], "mp3");
        assert_eq!(body["promptObject"]["voice"], "nova");
    }
}
