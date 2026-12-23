use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::ai_http::{join_url, send_json_with_retry, DEFAULT_RETRY_BASE_MS};
use crate::binaries;
use crate::error::{ApiError, ApiResult};
use crate::models::{TtsSynthesizeInput, TtsSynthesizeResult};
use crate::presets;
use crate::providers;
use crate::secrets;
use crate::storage::{self, StoragePaths};

const ALLOWED_FORMATS: [&str; 6] = ["mp3", "wav", "pcm", "opus", "aac", "flac"];

fn is_shared_openai_voice(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "alloy"
            | "ash"
            | "ballad"
            | "coral"
            | "echo"
            | "fable"
            | "nova"
            | "onyx"
            | "sage"
            | "shimmer"
            | "verse"
    )
}

#[allow(clippy::too_many_arguments)]
fn cache_key(
    provider_id: &str,
    model: &str,
    voice: Option<&str>,
    language: &str,
    instructions: &str,
    speed: Option<f32>,
    format: &str,
    text: &str,
    phoneme_text: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider_id.as_bytes());
    hasher.update(b"|");
    hasher.update(model.as_bytes());
    hasher.update(b"|");
    hasher.update(voice.unwrap_or("").as_bytes());
    hasher.update(b"|");
    hasher.update(language.as_bytes());
    hasher.update(b"|");
    hasher.update(instructions.as_bytes());
    hasher.update(b"|");
    hasher.update(format!("{:?}", speed).as_bytes());
    hasher.update(b"|");
    hasher.update(format.as_bytes());
    hasher.update(b"|");
    hasher.update(text.as_bytes());
    hasher.update(b"|");
    hasher.update(phoneme_text.unwrap_or("").as_bytes());
    format!("{:x}", hasher.finalize())
}

fn find_cached(dir: &std::path::Path, key: &str) -> ApiResult<Option<PathBuf>> {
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

fn build_request_body(
    model: &str,
    text: &str,
    voice: Option<&str>,
    format: &str,
    speed: Option<f32>,
    instructions: Option<&str>,
) -> Value {
    let mut body = json!({
        "model": model,
        "input": text,
        "response_format": format,
    });
    if let Some(voice) = voice.map(str::trim).filter(|value| !value.is_empty()) {
        body["voice"] = json!(voice);
    }
    if let Some(speed) = speed {
        body["speed"] = json!(speed);
    }
    if let Some(instructions) = instructions
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        body["instructions"] = json!(instructions);
    }
    body
}

pub async fn synthesize_speech(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    input: TtsSynthesizeInput,
    retry_base_delay_ms: u64,
) -> ApiResult<TtsSynthesizeResult> {
    let text = input.text.trim().to_string();
    if text.is_empty() {
        return Err(ApiError::validation(
            "Le texte à synthétiser ne peut pas être vide",
        ));
    }
    if text.chars().count() > 8000 {
        return Err(ApiError::validation(
            "Le texte à synthétiser ne peut pas dépasser 8000 caractères",
        ));
    }

    let phoneme_text = input
        .phoneme_text
        .clone()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let (preferred_id, candidates, model_override, voice, language, instructions, speed, format) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;

        if let Some(project_id) = input.project_id.as_deref() {
            storage::get_project(&connection, project_id)?;
        }

        let profile = match input.voice_profile_id.as_deref() {
            Some(profile_id) => {
                let profile = presets::get_voice_profile(&connection, profile_id)?;
                if let (Some(profile_project), Some(project_id)) =
                    (profile.project_id.as_deref(), input.project_id.as_deref())
                {
                    if profile_project != project_id {
                        return Err(ApiError::validation(
                            "Le profil de voix appartient à un autre projet",
                        ));
                    }
                }
                Some(profile)
            }
            None => None,
        };

        let preferred = input.provider_id.clone().or_else(|| {
            profile
                .as_ref()
                .and_then(|profile| profile.provider_id.clone())
        });
        if let Some(provider_id) = preferred.as_deref() {
            providers::get_provider(&connection, provider_id)?;
        }

        let model_override = input
            .model
            .clone()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| profile.as_ref().and_then(|profile| profile.model.clone()));

        let voice = input
            .voice
            .clone()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| {
                profile
                    .as_ref()
                    .and_then(|profile| profile.voice.clone())
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            });

        let language = input
            .language
            .clone()
            .map(|value| value.trim().to_lowercase())
            .filter(|value| !value.is_empty())
            .or_else(|| profile.as_ref().map(|profile| profile.language.clone()))
            .unwrap_or_else(|| "fr".to_string());

        let instructions = input
            .instructions
            .clone()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| {
                profile
                    .as_ref()
                    .and_then(|profile| profile.instructions.clone())
            })
            .unwrap_or_default();

        let params = profile
            .as_ref()
            .map(|profile| &profile.params)
            .cloned()
            .unwrap_or(Value::Null);
        let format = input
            .response_format
            .clone()
            .or_else(|| {
                params
                    .get("response_format")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| "mp3".to_string())
            .trim()
            .to_lowercase();
        if !ALLOWED_FORMATS.contains(&format.as_str()) {
            return Err(ApiError::validation(format!(
                "Format audio non supporté '{format}' (attendu: {})",
                ALLOWED_FORMATS.join(", ")
            )));
        }
        let speed = input.speed.or_else(|| {
            params
                .get("speed")
                .and_then(Value::as_f64)
                .map(|value| value as f32)
        });
        if let Some(speed) = speed {
            if !(0.25..=4.0).contains(&speed) {
                return Err(ApiError::validation(
                    "La vitesse doit être comprise entre 0.25 et 4.0",
                ));
            }
        }

        let candidates = providers::candidate_providers(&connection, preferred.as_deref(), "tts")?;
        (
            preferred,
            candidates,
            model_override,
            voice,
            language,
            instructions,
            speed,
            format,
        )
    };

    if candidates.is_empty() {
        return Err(ApiError::validation(
            "Aucun provider TTS activé n'est configuré",
        ));
    }

    struct CandidatePlan {
        provider: crate::models::ProviderConfig,
        model: String,
        voice: Option<String>,
        format: String,
        key: String,
    }

    let mut plans = Vec::new();
    for (index, provider) in candidates.into_iter().enumerate() {
        let is_preferred = Some(provider.id.as_str()) == preferred_id.as_deref()
            || (preferred_id.is_none() && index == 0);
        let model = if is_preferred {
            model_override
                .clone()
                .or_else(|| provider.models.tts.first().cloned())
        } else {
            provider.models.tts.first().cloned()
        };
        let Some(model) = model else {
            continue;
        };
        let plan_voice = if provider.kind == "local-kokoro" {
            Some(
                voice
                    .clone()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or_else(|| crate::kokoro::DEFAULT_VOICE.to_string()),
            )
        } else if provider.kind == "openrouter" {
            voice
                .as_ref()
                .filter(|value| !is_shared_openai_voice(value))
                .cloned()
        } else {
            match &voice {
                Some(value) => Some(value.clone()),
                None => continue,
            }
        };
        let plan_format = if provider.kind == "local-kokoro" {
            "wav".to_string()
        } else {
            format.clone()
        };
        let key = cache_key(
            &provider.id,
            &model,
            plan_voice.as_deref(),
            &language,
            &instructions,
            speed,
            &plan_format,
            &text,
            phoneme_text.as_deref(),
        );
        plans.push(CandidatePlan {
            provider,
            model,
            voice: plan_voice,
            format: plan_format,
            key,
        });
    }

    if plans.is_empty() {
        if voice.is_none() {
            return Err(ApiError::validation(
                "La voix est requise (choisissez un profil de voix ou renseignez une voix)",
            ));
        }
        return Err(ApiError::validation(
            "Aucun modèle TTS n'est configuré sur les providers activés",
        ));
    }

    let cache_dir = paths.cache_dir(input.project_id.as_deref(), "tts");
    for plan in &plans {
        if let Some(cached_path) = find_cached(&cache_dir, &plan.key)? {
            let duration_ms = {
                let connection = db
                    .lock()
                    .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                binaries::probe_audio_duration_ms(&connection, &cached_path, &plan.format)?
            };
            let bytes = std::fs::metadata(&cached_path)?.len() as usize;
            let file_name = cached_path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            return Ok(TtsSynthesizeResult {
                provider_id: plan.provider.id.clone(),
                model: plan.model.clone(),
                voice: plan.voice.clone().unwrap_or_else(|| "default".to_string()),
                format: plan.format.clone(),
                path: cached_path.to_string_lossy().to_string(),
                relative_path: paths.cache_relative_path(
                    input.project_id.as_deref(),
                    "tts",
                    &file_name,
                ),
                duration_ms,
                bytes,
                cached: true,
                cache_key: plan.key.clone(),
            });
        }
    }

    let mut attempt_errors = Vec::new();
    let mut last_error: Option<ApiError> = None;

    for plan in &plans {
        if plan.provider.kind == "local-kokoro" {
            let voice = plan
                .voice
                .clone()
                .unwrap_or_else(|| crate::kokoro::DEFAULT_VOICE.to_string());
            std::fs::create_dir_all(&cache_dir)?;
            let file_name = format!("{}.{}", plan.key, plan.format);
            let target = cache_dir.join(&file_name);
            let temp = cache_dir.join(format!("{}.part.wav", plan.key));
            let _ = std::fs::remove_file(&temp);
            let synth_result = if let Some(phonemes) = phoneme_text.as_deref() {
                crate::kokoro::synthesize_phonemes_to_file(
                    paths,
                    phonemes,
                    &voice,
                    speed.unwrap_or(1.0),
                    &temp,
                )
                .await
            } else {
                crate::kokoro::synthesize_to_file(paths, &text, &voice, speed.unwrap_or(1.0), &temp)
                    .await
            };
            if let Err(error) = synth_result {
                let _ = std::fs::remove_file(&temp);
                attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                last_error = Some(error);
                continue;
            }
            if let Err(error) = std::fs::rename(&temp, &target) {
                let _ = std::fs::remove_file(&temp);
                attempt_errors.push(format!("{}: {error}", plan.provider.id));
                last_error = Some(ApiError::internal(format!("Cache audio local: {error}")));
                continue;
            }
            let duration_ms = {
                let connection = db
                    .lock()
                    .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                match binaries::probe_audio_duration_ms(&connection, &target, &plan.format) {
                    Ok(duration) => duration,
                    Err(error) => {
                        let _ = std::fs::remove_file(&target);
                        return Err(error);
                    }
                }
            };
            let bytes = std::fs::metadata(&target)?.len() as usize;
            return Ok(TtsSynthesizeResult {
                provider_id: plan.provider.id.clone(),
                model: plan.model.clone(),
                voice,
                format: plan.format.clone(),
                path: target.to_string_lossy().to_string(),
                relative_path: paths.cache_relative_path(
                    input.project_id.as_deref(),
                    "tts",
                    &file_name,
                ),
                duration_ms,
                bytes,
                cached: false,
                cache_key: plan.key.clone(),
            });
        }
        let api_key = match secrets::require_api_key(&plan.provider.id) {
            Ok(key) => key,
            Err(error) => {
                attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                last_error = Some(error);
                continue;
            }
        };
        let bytes = if plan.provider.kind == crate::onemin::KIND {
            let body =
                crate::onemin::tts_body(&plan.model, &text, plan.voice.as_deref(), &plan.format);
            match crate::onemin::run_feature(
                client,
                &plan.provider.id,
                &plan.provider.base_url,
                &api_key,
                body,
                retry_base_delay_ms,
            )
            .await
            {
                Ok(record) => {
                    let Some(url) = crate::onemin::temporary_url(&record) else {
                        let message = "Réponse TTS 1min.ai sans fichier audio".to_string();
                        attempt_errors.push(format!("{}: {message}", plan.provider.id));
                        last_error = Some(ApiError::new("PROVIDER_EMPTY_RESPONSE", message));
                        continue;
                    };
                    match crate::onemin::download_asset(client, &plan.provider.id, url).await {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                            last_error = Some(error.to_api_error());
                            continue;
                        }
                    }
                }
                Err(error) => {
                    attempt_errors.push(format!("{}: {}", plan.provider.id, error.message));
                    last_error = Some(error.to_api_error());
                    continue;
                }
            }
        } else {
            let url = join_url(&plan.provider.base_url, "audio/speech");
            let body = build_request_body(
                &plan.model,
                &text,
                plan.voice.as_deref(),
                &plan.format,
                speed,
                Some(&instructions),
            );
            let response = match send_json_with_retry(
                client,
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
                    last_error = Some(error.to_api_error());
                    continue;
                }
            };
            match response.bytes().await {
                Ok(bytes) if !bytes.is_empty() => bytes.to_vec(),
                Ok(_) => {
                    let message = "Le provider a retourné un fichier audio vide".to_string();
                    attempt_errors.push(format!("{}: {message}", plan.provider.id));
                    last_error = Some(ApiError::new("PROVIDER_EMPTY_RESPONSE", message));
                    continue;
                }
                Err(error) => {
                    let message = format!("Lecture de la réponse audio impossible: {error}");
                    attempt_errors.push(format!("{}: {message}", plan.provider.id));
                    last_error = Some(ApiError::new("PROVIDER_NETWORK_ERROR", message));
                    continue;
                }
            }
        };
        if bytes.len() > 100 * 1024 * 1024 {
            return Err(ApiError::validation(
                "Fichier audio trop volumineux (> 100 Mo)",
            ));
        }

        std::fs::create_dir_all(&cache_dir)?;
        let file_name = format!("{}.{}", plan.key, plan.format);
        let target = cache_dir.join(&file_name);
        let temp = cache_dir.join(format!("{file_name}.tmp"));
        std::fs::write(&temp, &bytes)?;
        std::fs::rename(&temp, &target)?;

        let duration_ms = {
            let connection = db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            match binaries::probe_audio_duration_ms(&connection, &target, &plan.format) {
                Ok(duration) => duration,
                Err(error) => {
                    let _ = std::fs::remove_file(&target);
                    return Err(error);
                }
            }
        };

        return Ok(TtsSynthesizeResult {
            provider_id: plan.provider.id.clone(),
            model: plan.model.clone(),
            voice: plan.voice.clone().unwrap_or_else(|| "default".to_string()),
            format: plan.format.clone(),
            path: target.to_string_lossy().to_string(),
            relative_path: paths.cache_relative_path(
                input.project_id.as_deref(),
                "tts",
                &file_name,
            ),
            duration_ms,
            bytes: bytes.len(),
            cached: false,
            cache_key: plan.key.clone(),
        });
    }

    let mut error = last_error.unwrap_or_else(|| {
        ApiError::new(
            "PROVIDER_ERROR",
            "Tous les providers TTS ont échoué sans détail",
        )
    });
    if !attempt_errors.is_empty() {
        error.message = format!(
            "{} (tentatives: {})",
            error.message,
            attempt_errors.join("; ")
        );
    }
    Err(error)
}

pub async fn synthesize_speech_default(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    input: TtsSynthesizeInput,
) -> ApiResult<TtsSynthesizeResult> {
    synthesize_speech(db, paths, client, input, DEFAULT_RETRY_BASE_MS).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProjectInput, CreateProviderInput, ProviderModels};
    use crate::providers::create_provider;
    use crate::secrets::env_var_name;
    use crate::storage::{create_project, write_setting};
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    struct MockServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        count: Arc<AtomicUsize>,
        last_body: Arc<Mutex<String>>,
    }

    impl MockServer {
        fn start(status: u16, body: Vec<u8>, content_type: &'static str) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let count = Arc::new(AtomicUsize::new(0));
            let last_body = Arc::new(Mutex::new(String::new()));
            let stop_ref = Arc::clone(&stop);
            let count_ref = Arc::clone(&count);
            let body_ref = Arc::clone(&last_body);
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
                            *body_ref.lock().unwrap() =
                                String::from_utf8_lossy(&buffer[header_end..]).to_string();
                            count_ref.fetch_add(1, Ordering::SeqCst);
                            let reason = if status == 200 { "OK" } else { "Error" };
                            let head = format!(
                                "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                status,
                                reason,
                                content_type,
                                body.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&body);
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
                count,
                last_body,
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

    #[cfg(unix)]
    fn fake_ffprobe(dir: &std::path::Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("ffprobe");
        std::fs::write(&path, "#!/bin/sh\necho 1.500000\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn synthesizes_french_speech_saves_to_cache_and_probes_duration() {
        let server = MockServer::start(200, b"ID3fake-audio".to_vec(), "audio/mpeg");
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffprobe = fake_ffprobe(dir.path());
        write_setting(&connection, "ffprobe_path", ffprobe.to_str().unwrap()).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Voix".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let var = env_var_name("tts-provider");
        unsafe {
            std::env::set_var(&var, "tts-key");
        }
        create_provider(
            &connection,
            CreateProviderInput {
                id: Some("tts-provider".into()),
                name: "TTS".into(),
                base_url: server.base_url.clone(),
                models: Some(ProviderModels {
                    tts: vec!["tts-fr".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let input = TtsSynthesizeInput {
            project_id: Some(project.id.clone()),
            provider_id: Some("tts-provider".into()),
            voice: Some("sarah".into()),
            language: Some("fr".into()),
            instructions: Some("Ton chaleureux".into()),
            text: "Il était une fois un baobab magique.".into(),
            response_format: Some("mp3".into()),
            speed: Some(1.0),
            ..Default::default()
        };
        let first = synthesize_speech(Arc::clone(&db), &paths, &client, input.clone(), 1)
            .await
            .unwrap();
        assert!(!first.cached);
        assert_eq!(first.duration_ms, 1500);
        assert_eq!(first.voice, "sarah");
        assert_eq!(first.model, "tts-fr");
        assert_eq!(first.format, "mp3");
        assert!(first.path.ends_with(".mp3"));
        assert_eq!(first.bytes, b"ID3fake-audio".len());
        assert_eq!(server.count.load(Ordering::SeqCst), 1);

        let payload: Value = serde_json::from_str(&server.last_body.lock().unwrap()).unwrap();
        assert_eq!(payload["model"], "tts-fr");
        assert_eq!(payload["voice"], "sarah");
        assert_eq!(payload["input"], "Il était une fois un baobab magique.");
        assert_eq!(payload["response_format"], "mp3");
        assert_eq!(payload["instructions"], "Ton chaleureux");

        let second = synthesize_speech(Arc::clone(&db), &paths, &client, input, 1)
            .await
            .unwrap();
        assert!(second.cached);
        assert_eq!(second.duration_ms, 1500);
        assert_eq!(server.count.load(Ordering::SeqCst), 1);
        unsafe {
            std::env::remove_var(&var);
        }
    }

    #[tokio::test]
    #[ignore = "requires a real FreeLLMAPI key in STORY_CREATOR_API_KEY_FREELLMAPI and ffprobe"]
    async fn real_freellmapi_tts_smoke_test() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = crate::ai_http::ai_http_client().unwrap();
        let result = synthesize_speech(
            db,
            &paths,
            &client,
            TtsSynthesizeInput {
                provider_id: Some("freellmapi".into()),
                model: Some("auto".into()),
                voice: Some("alloy".into()),
                language: Some("fr".into()),
                instructions: Some("Narration française chaleureuse.".into()),
                text: "Bonjour, ceci est un test de synthèse vocale française.".into(),
                response_format: Some("wav".into()),
                speed: Some(1.0),
                ..Default::default()
            },
            200,
        )
        .await
        .unwrap();
        assert_eq!(result.provider_id, "freellmapi");
        assert_eq!(result.model, "auto");
        assert_eq!(result.format, "wav");
        assert!(result.bytes > 1000);
        assert!(result.duration_ms > 0);
        assert!(std::path::Path::new(&result.path).is_file());
    }

    #[tokio::test]
    #[ignore = "requires a real OpenRouter key in STORY_CREATOR_API_KEY_OPENROUTER and ffprobe"]
    async fn real_openrouter_tts_smoke_test() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = crate::ai_http::ai_http_client().unwrap();
        let result = synthesize_speech(
            db,
            &paths,
            &client,
            TtsSynthesizeInput {
                voice_profile_id: Some("voice-preset-fr-elevenlabs".into()),
                voice: None,
                language: None,
                instructions: None,
                text: "Bonjour, ceci est un test de synthèse vocale française.".into(),
                response_format: None,
                speed: None,
                ..Default::default()
            },
            200,
        )
        .await
        .unwrap();
        assert_eq!(result.provider_id, "openrouter");
        assert_eq!(result.model, "fish-audio/s3-pro:free");
        assert_eq!(result.format, "mp3");
        assert!(result.bytes > 1000);
        assert!(result.duration_ms > 0);
        assert!(std::path::Path::new(&result.path).is_file());
    }

    #[tokio::test]
    async fn validates_tts_inputs_before_network() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let error = synthesize_speech(
            db,
            &paths,
            &client,
            TtsSynthesizeInput {
                text: "  ".into(),
                voice: Some("sarah".into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "VALIDATION_ERROR");
        let _ = json!({});
    }

    #[cfg(unix)]
    #[tokio::test]
    #[ignore = "requires Kokoro model files in STORY_CREATOR_KOKORO_MODEL_PATH / STORY_CREATOR_KOKORO_VOICES_PATH"]
    async fn real_kokoro_synthesis_writes_wav_and_cache() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffprobe = fake_ffprobe(dir.path());
        write_setting(&connection, "ffprobe_path", ffprobe.to_str().unwrap()).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let input = TtsSynthesizeInput {
            provider_id: Some("local-kokoro".into()),
            voice_profile_id: Some("voice-preset-local-kokoro".into()),
            text: "Bonjour, ceci est un test du moteur Kokoro local.".into(),
            ..Default::default()
        };
        let first = synthesize_speech(Arc::clone(&db), &paths, &client, input.clone(), 1)
            .await
            .unwrap();
        assert!(!first.cached);
        assert_eq!(first.provider_id, "local-kokoro");
        assert_eq!(first.voice, "ff_siwis");
        assert_eq!(first.format, "wav");
        assert!(first.bytes > 10_000);
        assert!(std::path::Path::new(&first.path).is_file());

        let second = synthesize_speech(Arc::clone(&db), &paths, &client, input, 1)
            .await
            .unwrap();
        assert!(second.cached);
        assert_eq!(second.path, first.path);
    }

    #[cfg(unix)]
    #[tokio::test]
    #[ignore = "requires Kokoro model files in STORY_CREATOR_KOKORO_MODEL_PATH / STORY_CREATOR_KOKORO_VOICES_PATH"]
    async fn real_kokoro_phoneme_injection_uses_explicit_phonemes() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffprobe = fake_ffprobe(dir.path());
        write_setting(&connection, "ffprobe_path", ffprobe.to_str().unwrap()).unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let input = TtsSynthesizeInput {
            provider_id: Some("local-kokoro".into()),
            voice_profile_id: Some("voice-preset-local-kokoro".into()),
            text: "Axoum est loin.".into(),
            phoneme_text: Some("aksˈum ɛ lwɛ̃.".into()),
            ..Default::default()
        };
        let first = synthesize_speech(Arc::clone(&db), &paths, &client, input.clone(), 1)
            .await
            .unwrap();
        assert_eq!(first.provider_id, "local-kokoro");
        assert_eq!(first.format, "wav");
        assert!(first.bytes > 10_000);
        let mut other = input;
        other.phoneme_text = Some("aksˈom ɛ lwɛ̃.".into());
        let second = synthesize_speech(Arc::clone(&db), &paths, &client, other, 1)
            .await
            .unwrap();
        assert_ne!(second.cache_key, first.cache_key);
        assert!(!second.cached);
    }
}
