use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use futures::future::join_all;
use rusqlite::Connection;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::ai_http::{join_url, send_json_with_retry, AiRequestError, DEFAULT_RETRY_BASE_MS};
use crate::error::{ApiError, ApiResult};
use crate::models::{
    ImageBatchInput, ImageBatchItem, ImageBatchResult, ImageGenerationResult, ProviderConfig,
};
use crate::providers;
use crate::secrets;
use crate::storage::{self, StoragePaths};

const IMAGE_CONCURRENCY: usize = 3;
const ALLOWED_RESPONSE_FORMATS: [&str; 2] = ["b64_json", "url"];

#[derive(Clone)]
struct CandidatePlan {
    provider: ProviderConfig,
    model: String,
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn validate_aspect_ratio(value: &str) -> ApiResult<String> {
    let trimmed = value.trim();
    let Some((left, right)) = trimmed.split_once(':') else {
        return Err(ApiError::validation(
            "Le format doit être de la forme largeur:hauteur (ex. 9:16)",
        ));
    };
    let left: u32 = left
        .trim()
        .parse()
        .map_err(|_| ApiError::validation("Format d'image invalide"))?;
    let right: u32 = right
        .trim()
        .parse()
        .map_err(|_| ApiError::validation("Format d'image invalide"))?;
    if left == 0 || right == 0 || left > 100 || right > 100 {
        return Err(ApiError::validation("Format d'image invalide"));
    }
    Ok(format!("{left}:{right}"))
}

fn standard_size(aspect_ratio: &str) -> &'static str {
    match aspect_ratio {
        "9:16" => "1024x1792",
        "16:9" => "1792x1024",
        "1:1" => "1024x1024",
        "4:5" => "1024x1280",
        "3:4" => "1024x1365",
        _ => "1024x1792",
    }
}

fn mime_from_bytes(bytes: &[u8]) -> (&'static str, &'static str) {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        ("image/png", "png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("image/jpeg", "jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        ("image/webp", "webp")
    } else if bytes.starts_with(b"GIF8") {
        ("image/gif", "gif")
    } else {
        ("application/octet-stream", "bin")
    }
}

fn find_cached_image(dir: &std::path::Path, key: &str) -> ApiResult<Option<PathBuf>> {
    if !dir.exists() {
        return Ok(None);
    }
    let prefix = format!("{key}.");
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&prefix) {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn normalize_reference(reference: &str) -> ApiResult<String> {
    let trimmed = reference.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation("Référence d'image vide"));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        crate::security::validate_remote_asset_url(trimmed).map_err(ApiError::validation)?;
        return Ok(trimmed.to_string());
    }
    if trimmed.starts_with("data:") {
        if !trimmed.starts_with("data:image/") {
            return Err(ApiError::validation(
                "Seules les data URI d'image sont autorisées",
            ));
        }
        if trimmed.len() > 11 * 1024 * 1024 {
            return Err(ApiError::validation(
                "Chaque image de référence doit faire au maximum 8 Mo",
            ));
        }
        return Ok(trimmed.to_string());
    }
    const MAX_REFERENCE_BYTES: u64 = 8 * 1024 * 1024;
    let bytes =
        crate::security::read_file_limited(std::path::Path::new(trimmed), MAX_REFERENCE_BYTES)
            .map_err(|error| {
                if error.code == "VALIDATION_ERROR" && error.message.contains("volumineux") {
                    ApiError::validation("Chaque image de référence doit faire au maximum 8 Mo")
                } else {
                    error
                }
            })?;
    let (mime, _) = mime_from_bytes(&bytes);
    if !mime.starts_with("image/") {
        return Err(ApiError::validation(
            "La référence locale n'est pas une image supportée",
        ));
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

fn build_request(
    plan: &CandidatePlan,
    prompt: &str,
    aspect_ratio: &str,
    resolution: &str,
    response_format: &str,
    references: &[String],
) -> (&'static str, Value) {
    if plan.provider.kind == "openrouter" {
        let mut body = json!({
            "model": plan.model,
            "prompt": prompt,
            "aspect_ratio": aspect_ratio,
            "resolution": resolution,
            "response_format": response_format,
        });
        if !references.is_empty() {
            body["input_references"] = json!(references);
        }
        ("images", body)
    } else {
        let mut body = json!({
            "model": plan.model,
            "prompt": prompt,
            "size": standard_size(aspect_ratio),
            "response_format": response_format,
        });
        if references.len() == 1 {
            body["image"] = json!(references[0]);
        } else if references.len() > 1 {
            body["image"] = json!(references);
        }
        ("images/generations", body)
    }
}

enum ImagePayload {
    B64(String),
    Url(String),
}

fn extract_payload(payload: &Value) -> Result<ImagePayload, String> {
    // 1min.ai: aiRecord with a signed temporaryUrl for the generated asset.
    if let Some(url) = crate::onemin::temporary_url(payload) {
        return Ok(ImagePayload::Url(url.to_string()));
    }
    let mut items: Vec<&Value> = Vec::new();
    if let Some(data) = payload.get("data").and_then(Value::as_array) {
        items.extend(data.iter());
    }
    if let Some(images) = payload.get("images").and_then(Value::as_array) {
        items.extend(images.iter());
    }
    if items.is_empty() {
        return Err("Réponse image sans données".to_string());
    }
    for item in items {
        if let Some(entry) = item.as_str() {
            if entry.starts_with("http://") || entry.starts_with("https://") {
                return Ok(ImagePayload::Url(entry.to_string()));
            }
            return Ok(ImagePayload::B64(entry.to_string()));
        }
        if let Some(b64) = item.get("b64_json").and_then(Value::as_str) {
            if !b64.trim().is_empty() {
                return Ok(ImagePayload::B64(b64.to_string()));
            }
        }
        if let Some(url) = item.get("url").and_then(Value::as_str) {
            if !url.trim().is_empty() {
                return Ok(ImagePayload::Url(url.to_string()));
            }
        }
        if let Some(image_url) = item
            .get("image_url")
            .and_then(|value| value.get("url").or(Some(value)))
            .and_then(Value::as_str)
        {
            if !image_url.trim().is_empty() {
                return Ok(ImagePayload::Url(image_url.to_string()));
            }
        }
    }
    Err("Réponse image sans b64_json ni url".to_string())
}

fn decode_b64_image(value: &str) -> Result<Vec<u8>, String> {
    let raw = match value.split_once(',') {
        Some((prefix, data)) if prefix.starts_with("data:") => data,
        _ => value,
    };
    base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .map_err(|error| format!("Image base64 invalide: {error}"))
}

async fn download_image(
    client: &reqwest::Client,
    provider_id: &str,
    url: &str,
    retry_base_delay_ms: u64,
) -> Result<Vec<u8>, AiRequestError> {
    let url = crate::security::validate_remote_asset_url(url)
        .map_err(|error| AiRequestError::new(provider_id, None, error))?;
    crate::security::validate_url_resolution(&url, false)
        .await
        .map_err(|error| AiRequestError::new(provider_id, None, error))?;
    let mut last_error = None;
    for attempt in 0..3 {
        if attempt > 0 {
            let delay = retry_base_delay_ms
                .saturating_mul(1u64 << (attempt - 1).min(4))
                .min(3_000);
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        match client.get(url.clone()).send().await {
            Ok(response) => {
                let status = response.status();
                if !status.is_success() {
                    let body = response.text().await.unwrap_or_default();
                    let error = AiRequestError::new(
                        provider_id,
                        Some(status.as_u16()),
                        format!(
                            "Téléchargement de l'image refusé (HTTP {}): {}",
                            status.as_u16(),
                            body.chars().take(200).collect::<String>()
                        ),
                    );
                    if matches!(status.as_u16(), 429 | 500..=599) {
                        last_error = Some(error);
                        continue;
                    }
                    return Err(error);
                }
                let bytes = response.bytes().await.map_err(|error| {
                    AiRequestError::new(
                        provider_id,
                        None,
                        format!("Lecture de l'image téléchargée impossible: {error}"),
                    )
                })?;
                if bytes.len() > 25 * 1024 * 1024 {
                    return Err(AiRequestError::new(
                        provider_id,
                        None,
                        "Image téléchargée trop volumineuse (> 25 Mo)",
                    ));
                }
                return Ok(bytes.to_vec());
            }
            Err(error) => {
                last_error = Some(AiRequestError::new(
                    provider_id,
                    None,
                    format!("Échec du téléchargement de l'image: {error}"),
                ));
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        AiRequestError::new(provider_id, None, "Échec du téléchargement de l'image")
    }))
}

pub async fn generate_images_batch(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    input: ImageBatchInput,
    retry_base_delay_ms: u64,
) -> ApiResult<ImageBatchResult> {
    if input.prompts.is_empty() {
        return Err(ApiError::validation("Aucun prompt d'image fourni"));
    }
    if input.prompts.len() > 50 {
        return Err(ApiError::validation("Maximum 50 images par lot"));
    }
    let prompts: Vec<String> = input
        .prompts
        .iter()
        .map(|prompt| prompt.trim().to_string())
        .collect();
    if prompts.iter().any(|prompt| prompt.is_empty()) {
        return Err(ApiError::validation(
            "Un prompt d'image ne peut pas être vide",
        ));
    }
    if prompts.iter().any(|prompt| prompt.chars().count() > 4000) {
        return Err(ApiError::validation(
            "Un prompt d'image ne peut pas dépasser 4000 caractères",
        ));
    }
    let aspect_ratio = validate_aspect_ratio(input.aspect_ratio.as_deref().unwrap_or("9:16"))?;
    let resolution = input
        .resolution
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("1K")
        .to_string();
    if resolution.len() > 32 {
        return Err(ApiError::validation("Résolution invalide"));
    }
    let mut response_format = input
        .response_format
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("b64_json")
        .to_lowercase();
    if !ALLOWED_RESPONSE_FORMATS.contains(&response_format.as_str()) {
        return Err(ApiError::validation(
            "responseFormat doit être 'b64_json' ou 'url'",
        ));
    }
    if response_format == "url" {
        // We always need bytes to cache locally; 'url' only changes the provider response hint.
        response_format = "url".to_string();
    }
    let raw_references = input.input_references.unwrap_or_default();
    if raw_references.len() > 4 {
        return Err(ApiError::validation("Maximum 4 images de référence"));
    }
    let mut references = Vec::new();
    for reference in raw_references {
        references.push(normalize_reference(&reference)?);
    }

    let plans: Vec<CandidatePlan> = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        if let Some(project_id) = input.project_id.as_deref() {
            storage::get_project(&connection, project_id)?;
        }
        let preferred = match input.provider_id.clone() {
            Some(provider_id) => {
                providers::get_provider(&connection, &provider_id)?;
                Some(provider_id)
            }
            None => match input.project_id.as_deref() {
                Some(project_id) => storage::get_project(&connection, project_id)?.provider_id,
                None => None,
            },
        };
        let candidates =
            providers::candidate_providers(&connection, preferred.as_deref(), "image")?;
        let mut plans = Vec::new();
        for (index, provider) in candidates.into_iter().enumerate() {
            let is_preferred = Some(provider.id.as_str()) == preferred.as_deref()
                || (preferred.is_none() && index == 0);
            let model = if is_preferred {
                input
                    .model
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToOwned::to_owned)
                    .or_else(|| provider.models.image.first().cloned())
            } else {
                provider.models.image.first().cloned()
            };
            if let Some(model) = model {
                plans.push(CandidatePlan { provider, model });
            }
        }
        plans
    };
    if plans.is_empty() {
        return Err(ApiError::validation(
            "Aucun provider image activé avec un modèle configuré",
        ));
    }
    let plans = Arc::new(plans);
    let project_id = input.project_id.clone();
    let cache_dir = paths.cache_dir(project_id.as_deref(), "img");
    let semaphore = Arc::new(Semaphore::new(IMAGE_CONCURRENCY));
    let client_ref = client.clone();
    let paths_ref = paths.clone();

    let futures = prompts.into_iter().map(|prompt| {
        let semaphore = Arc::clone(&semaphore);
        let plans = Arc::clone(&plans);
        let client = client_ref.clone();
        let paths = paths_ref.clone();
        let project_id = project_id.clone();
        let cache_dir = cache_dir.clone();
        let aspect_ratio = aspect_ratio.clone();
        let resolution = resolution.clone();
        let response_format = response_format.clone();
        let references = references.clone();
        async move {
            let _permit = semaphore.acquire().await;
            generate_one_real(
                paths,
                client,
                plans,
                project_id,
                cache_dir,
                prompt,
                aspect_ratio,
                resolution,
                response_format,
                references,
                retry_base_delay_ms,
            )
            .await
        }
    });
    let items: Vec<ImageBatchItem> = join_all(futures).await;
    Ok(ImageBatchResult { items })
}

pub async fn generate_images_batch_default(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    input: ImageBatchInput,
) -> ApiResult<ImageBatchResult> {
    generate_images_batch(db, paths, client, input, DEFAULT_RETRY_BASE_MS).await
}

#[allow(clippy::too_many_arguments)]
async fn generate_one_real(
    paths: StoragePaths,
    client: reqwest::Client,
    plans: Arc<Vec<CandidatePlan>>,
    project_id: Option<String>,
    cache_dir: PathBuf,
    prompt: String,
    aspect_ratio: String,
    resolution: String,
    response_format: String,
    references: Vec<String>,
    retry_base_delay_ms: u64,
) -> ImageBatchItem {
    let references_key = references.join("\u{1f}");
    let mut attempt_errors = Vec::new();

    for plan in plans.iter() {
        let key = sha256_hex(&format!(
            "{}|{}|{}|{}|{}|{}|{}",
            plan.provider.id,
            plan.model,
            prompt,
            aspect_ratio,
            resolution,
            response_format,
            references_key
        ));
        if let Ok(Some(cached_path)) = find_cached_image(&cache_dir, &key) {
            match std::fs::read(&cached_path) {
                Ok(bytes) => {
                    let (mime_type, _) = mime_from_bytes(&bytes);
                    let file_name = cached_path
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_default();
                    return ImageBatchItem {
                        prompt: prompt.clone(),
                        ok: true,
                        result: Some(ImageGenerationResult {
                            prompt: prompt.clone(),
                            provider_id: plan.provider.id.clone(),
                            model: plan.model.clone(),
                            path: cached_path.to_string_lossy().to_string(),
                            relative_path: paths.cache_relative_path(
                                project_id.as_deref(),
                                "img",
                                &file_name,
                            ),
                            mime_type: mime_type.to_string(),
                            bytes: bytes.len(),
                            cached: true,
                            cache_key: key,
                        }),
                        error: None,
                    };
                }
                Err(error) => {
                    attempt_errors.push(format!("cache illisible: {error}"));
                }
            }
        }

        let api_key = match secrets::require_api_key(&plan.provider.id) {
            Ok(key) => key,
            Err(error) => {
                attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                continue;
            }
        };
        let payload: Value = if plan.provider.kind == crate::onemin::KIND {
            let size = standard_size(aspect_ratio.as_str());
            let body = crate::onemin::image_body(&plan.model, &prompt, size);
            match crate::onemin::run_feature(
                &client,
                &plan.provider.id,
                &plan.provider.base_url,
                &api_key,
                body,
                retry_base_delay_ms,
            )
            .await
            {
                Ok(record) => record,
                Err(error) => {
                    attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                    continue;
                }
            }
        } else {
            let (path, body) = build_request(
                plan,
                &prompt,
                &aspect_ratio,
                &resolution,
                &response_format,
                &references,
            );
            let url = join_url(&plan.provider.base_url, path);
            let response = match send_json_with_retry(
                &client,
                &plan.provider.id,
                reqwest::Method::POST,
                &url,
                Some(&api_key),
                Some(&body),
                retry_base_delay_ms,
            )
            .await
            {
                Ok(response) => response,
                Err(error) => {
                    attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                    continue;
                }
            };
            match response.json().await {
                Ok(value) => value,
                Err(error) => {
                    attempt_errors.push(format!(
                        "{}: réponse JSON invalide: {error}",
                        plan.provider.id
                    ));
                    continue;
                }
            }
        };
        let image_payload = match extract_payload(&payload) {
            Ok(payload) => payload,
            Err(error) => {
                attempt_errors.push(format!("{}: {error}", plan.provider.id));
                continue;
            }
        };
        let bytes = match image_payload {
            ImagePayload::B64(encoded) => match decode_b64_image(&encoded) {
                Ok(bytes) => bytes,
                Err(error) => {
                    attempt_errors.push(format!("{}: {error}", plan.provider.id));
                    continue;
                }
            },
            ImagePayload::Url(url) => {
                match download_image(&client, &plan.provider.id, &url, retry_base_delay_ms).await {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                        continue;
                    }
                }
            }
        };
        if bytes.len() > 25 * 1024 * 1024 {
            attempt_errors.push(format!(
                "{}: image trop volumineuse (> 25 Mo)",
                plan.provider.id
            ));
            continue;
        }
        let (mime_type, extension) = mime_from_bytes(&bytes);
        let file_name = format!("{key}.{extension}");
        if let Err(error) = std::fs::create_dir_all(&cache_dir) {
            return ImageBatchItem {
                prompt: prompt.clone(),
                ok: false,
                result: None,
                error: Some(format!("Impossible de créer le cache image: {error}")),
            };
        }
        let target = cache_dir.join(&file_name);
        let temp = cache_dir.join(format!("{file_name}.tmp"));
        if let Err(error) =
            std::fs::write(&temp, &bytes).and_then(|_| std::fs::rename(&temp, &target))
        {
            let _ = std::fs::remove_file(&temp);
            return ImageBatchItem {
                prompt: prompt.clone(),
                ok: false,
                result: None,
                error: Some(format!("Impossible de sauvegarder l'image: {error}")),
            };
        }
        return ImageBatchItem {
            prompt: prompt.clone(),
            ok: true,
            result: Some(ImageGenerationResult {
                prompt: prompt.clone(),
                provider_id: plan.provider.id.clone(),
                model: plan.model.clone(),
                path: target.to_string_lossy().to_string(),
                relative_path: paths.cache_relative_path(project_id.as_deref(), "img", &file_name),
                mime_type: mime_type.to_string(),
                bytes: bytes.len(),
                cached: false,
                cache_key: key,
            }),
            error: None,
        };
    }

    ImageBatchItem {
        prompt: prompt.clone(),
        ok: false,
        result: None,
        error: Some(if attempt_errors.is_empty() {
            "Aucun provider image n'a pu générer cette image".to_string()
        } else {
            attempt_errors.join("; ")
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProviderInput, ProviderModels};
    use crate::secrets::env_var_name;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;
    use tempfile::tempdir;

    const PNG_BYTES: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
    const PNG_B64: &str = "iVBORw0KGgoAAAAA";

    type Handler = Arc<dyn Fn(&str, &str) -> (u16, String) + Send + Sync>;

    struct MockImageServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        requests: Arc<Mutex<Vec<(String, String)>>>,
        max_active: Arc<AtomicUsize>,
    }

    impl MockImageServer {
        fn start(handler: Handler) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let requests = Arc::new(Mutex::new(Vec::new()));
            let max_active = Arc::new(AtomicUsize::new(0));
            let stop_ref = Arc::clone(&stop);
            let requests_ref = Arc::clone(&requests);
            let max_active_ref = Arc::clone(&max_active);
            let handle = thread::spawn(move || {
                let active = Arc::new(AtomicUsize::new(0));
                while !stop_ref.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let active = Arc::clone(&active);
                            let max_active = Arc::clone(&max_active_ref);
                            let requests = Arc::clone(&requests_ref);
                            let handler = Arc::clone(&handler);
                            thread::spawn(move || {
                                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                                max_active.fetch_max(current, Ordering::SeqCst);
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
                                            if let Some(position) =
                                                buffer.windows(4).position(|w| w == b"\r\n\r\n")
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
                                    active.fetch_sub(1, Ordering::SeqCst);
                                    return;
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
                                let body =
                                    String::from_utf8_lossy(&buffer[header_end..]).to_string();
                                let path = headers
                                    .lines()
                                    .next()
                                    .unwrap_or_default()
                                    .split_whitespace()
                                    .nth(1)
                                    .unwrap_or_default()
                                    .to_string();
                                requests.lock().unwrap().push((path.clone(), body.clone()));
                                let (status, response_body) = handler(&path, &body);
                                let head = format!(
                                    "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    status,
                                    if status == 200 { "OK" } else { "Error" },
                                    response_body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.write_all(response_body.as_bytes());
                                let _ = stream.flush();
                                active.fetch_sub(1, Ordering::SeqCst);
                            });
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
                max_active,
            }
        }
    }

    impl Drop for MockImageServer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn setup_provider(
        server_url: &str,
        id: &str,
        kind: &str,
    ) -> (tempfile::TempDir, Arc<Mutex<Connection>>, StoragePaths) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let var = env_var_name(id);
        unsafe {
            std::env::set_var(&var, "image-key");
        }
        providers::create_provider(
            &connection,
            CreateProviderInput {
                id: Some(id.into()),
                name: "Image provider".into(),
                base_url: server_url.into(),
                kind: Some(kind.into()),
                priority: Some(1),
                models: Some(ProviderModels {
                    image: vec!["image-model".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        // Isolate the test from any real API key present in the OS keyring.
        connection
            .execute(
                "UPDATE provider_configs SET enabled = 0 WHERE id != ?1",
                rusqlite::params![id],
            )
            .unwrap();
        (dir, Arc::new(Mutex::new(connection)), paths)
    }

    #[tokio::test]
    async fn generates_six_images_with_concurrency_limit_retries_and_cache() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = Arc::clone(&attempts);
        let server = MockImageServer::start(Arc::new(move |path, body| {
            assert_eq!(path, "/v1/images/generations");
            let payload: Value = serde_json::from_str(body).unwrap();
            let prompt = payload["prompt"].as_str().unwrap_or_default();
            assert_eq!(payload["size"], "1024x1792");
            if prompt.contains("fragile") {
                let attempt = attempts_ref.fetch_add(1, Ordering::SeqCst);
                if attempt < 2 {
                    return (500, json!({"error": "temporary"}).to_string());
                }
            }
            thread::sleep(Duration::from_millis(30));
            (200, json!({"data": [{"b64_json": PNG_B64}]}).to_string())
        }));
        let (_dir, db, paths) =
            setup_provider(&server.base_url, "image-provider", "openai-compatible");
        let client = reqwest::Client::new();
        let prompts = vec![
            "fragile forêt".to_string(),
            "rivière".to_string(),
            "village".to_string(),
            "montagne".to_string(),
            "marché".to_string(),
            "nuit".to_string(),
        ];
        let input = ImageBatchInput {
            provider_id: Some("image-provider".into()),
            prompts: prompts.clone(),
            aspect_ratio: Some("9:16".into()),
            resolution: Some("1K".into()),
            response_format: Some("b64_json".into()),
            ..Default::default()
        };
        let result = generate_images_batch(Arc::clone(&db), &paths, &client, input.clone(), 1)
            .await
            .unwrap();
        assert_eq!(result.items.len(), 6);
        for item in &result.items {
            assert!(item.ok, "{:?}", item.error);
            let image = item.result.as_ref().unwrap();
            assert!(!image.cached);
            assert_eq!(image.mime_type, "image/png");
            assert!(std::path::Path::new(&image.path).is_file());
            assert_eq!(image.bytes, PNG_BYTES.len());
        }
        assert!(server.max_active.load(Ordering::SeqCst) <= 3);
        let request_count = server.requests.lock().unwrap().len();
        assert!(request_count >= 8);

        let cached = generate_images_batch(Arc::clone(&db), &paths, &client, input, 1)
            .await
            .unwrap();
        assert!(cached.items.iter().all(|item| item.ok));
        assert!(cached
            .items
            .iter()
            .all(|item| item.result.as_ref().unwrap().cached));
        assert_eq!(server.requests.lock().unwrap().len(), request_count);

        let var = env_var_name("image-provider");
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    async fn openrouter_adapter_sends_aspect_ratio_resolution_and_references() {
        let server = MockImageServer::start(Arc::new(|path, body| {
            assert_eq!(path, "/v1/images");
            let payload: Value = serde_json::from_str(body).unwrap();
            assert_eq!(payload["aspect_ratio"], "9:16");
            assert_eq!(payload["resolution"], "2K");
            assert_eq!(payload["response_format"], "b64_json");
            assert_eq!(
                payload["input_references"][0],
                "https://example.com/ref.png"
            );
            (200, json!({"data": [{"b64_json": PNG_B64}]}).to_string())
        }));
        let (_dir, db, paths) = setup_provider(&server.base_url, "openrouter-test", "openrouter");
        let client = reqwest::Client::new();
        let result = generate_images_batch(
            db,
            &paths,
            &client,
            ImageBatchInput {
                provider_id: Some("openrouter-test".into()),
                prompts: vec!["Awa au village".into()],
                aspect_ratio: Some("9:16".into()),
                resolution: Some("2K".into()),
                response_format: Some("b64_json".into()),
                input_references: Some(vec!["https://example.com/ref.png".into()]),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert!(result.items[0].ok, "{:?}", result.items[0].error);
        let var = env_var_name("openrouter-test");
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    async fn reports_item_failure_without_retrying_402() {
        let server = MockImageServer::start(Arc::new(|_path, _body| {
            (402, json!({"error": "no credit"}).to_string())
        }));
        let (_dir, db, paths) = setup_provider(&server.base_url, "image-402", "openai-compatible");
        let client = reqwest::Client::new();
        let result = generate_images_batch(
            db,
            &paths,
            &client,
            ImageBatchInput {
                provider_id: Some("image-402".into()),
                prompts: vec!["test".into()],
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert!(!result.items[0].ok);
        let error = result.items[0].error.as_deref().unwrap();
        assert!(error.contains("402") || error.contains("quota") || error.contains("crédit"));
        assert_eq!(server.requests.lock().unwrap().len(), 1);
        let var = env_var_name("image-402");
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    #[ignore = "requires a real OpenRouter key in STORY_CREATOR_API_KEY_OPENROUTER"]
    async fn real_openrouter_image_smoke_test() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = crate::ai_http::ai_http_client().unwrap();
        let result = generate_images_batch(
            Arc::clone(&db),
            &paths,
            &client,
            ImageBatchInput {
                provider_id: Some("openrouter".into()),
                model: Some("google/gemini-2.5-flash-image".into()),
                prompts: vec![
                    "Un baobab au coucher du soleil, peinture africaine cinématographique, composition verticale".into(),
                ],
                aspect_ratio: Some("9:16".into()),
                resolution: Some("1K".into()),
                response_format: Some("b64_json".into()),
                ..Default::default()
            },
            200,
        )
        .await
        .unwrap();
        assert!(result.items[0].ok, "{:?}", result.items[0].error);
        let image = result.items[0].result.as_ref().unwrap();
        assert_eq!(image.provider_id, "openrouter");
        assert!(image.bytes > 1000);
        assert!(std::path::Path::new(&image.path).is_file());
        assert!(matches!(
            image.mime_type.as_str(),
            "image/jpeg" | "image/png"
        ));
    }

    #[tokio::test]
    #[ignore = "requires a real FreeLLMAPI key in STORY_CREATOR_API_KEY_FREELLMAPI and ffmpeg"]
    async fn real_freellmapi_image_smoke_test() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = crate::ai_http::ai_http_client().unwrap();
        let result = generate_images_batch(
            Arc::clone(&db),
            &paths,
            &client,
            ImageBatchInput {
                provider_id: Some("freellmapi".into()),
                model: Some("auto".into()),
                prompts: vec![
                    "Un baobab au coucher du soleil, peinture africaine cinématographique, composition verticale".into(),
                ],
                aspect_ratio: Some("9:16".into()),
                resolution: Some("1K".into()),
                response_format: Some("b64_json".into()),
                ..Default::default()
            },
            200,
        )
        .await
        .unwrap();
        assert!(result.items[0].ok, "{:?}", result.items[0].error);
        let image = result.items[0].result.as_ref().unwrap();
        assert_eq!(image.provider_id, "freellmapi");
        assert!(image.bytes > 1000);
        assert!(std::path::Path::new(&image.path).is_file());
        assert!(matches!(
            image.mime_type.as_str(),
            "image/jpeg" | "image/png"
        ));
        let connection = db.lock().unwrap();
        let converted = dir.path().join("converted.png");
        crate::binaries::ensure_png_file(
            &connection,
            std::path::Path::new(&image.path),
            &converted,
            image.mime_type == "image/png",
        )
        .unwrap();
        let bytes = std::fs::read(&converted).unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn validates_inputs_and_formats() {
        assert_eq!(validate_aspect_ratio("9:16").unwrap(), "9:16");
        assert!(validate_aspect_ratio("abc").is_err());
        assert_eq!(standard_size("16:9"), "1792x1024");
        let (mime, ext) = mime_from_bytes(PNG_BYTES);
        assert_eq!((mime, ext), ("image/png", "png"));
    }
}
