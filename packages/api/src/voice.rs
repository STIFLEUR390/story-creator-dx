use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::ai_http::DEFAULT_RETRY_BASE_MS;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    EpisodeTimings, LineTiming, TtsSynthesizeInput, VoiceGenerateInput, VoiceGenerationResult,
    VoiceLineOutcome,
};
use crate::presets;
use crate::pronunciation;
use crate::script::estimate_duration_ms;
use crate::storage::{self, StoragePaths};
use crate::tts;

type LineVoiceRow = (String, i64, String, Option<i64>, Option<String>);

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub fn canonical_voice_relative(episode_number: i64, line_position: i64) -> String {
    format!("media/audio/{episode_number:02}-{line_position:02}.wav")
}

fn line_signature(
    text: &str,
    synthesized_text: &str,
    profile: &crate::models::VoiceProfile,
    provider_override: Option<&str>,
    model_override: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    for part in [
        text,
        synthesized_text,
        profile.id.as_str(),
        profile.provider_id.as_deref().unwrap_or(""),
        profile.model.as_deref().unwrap_or(""),
        profile.voice.as_deref().unwrap_or(""),
        profile.language.as_str(),
        profile.instructions.as_deref().unwrap_or(""),
        &profile.params.to_string(),
        provider_override.unwrap_or(""),
        model_override.unwrap_or(""),
    ] {
        hasher.update(part.as_bytes());
        hasher.update(b"|");
    }
    format!("{:x}", hasher.finalize())
}

fn load_timings(connection: &Connection, episode_id: &str) -> ApiResult<EpisodeTimings> {
    let mut statement = connection.prepare(
        "SELECT l.id, l.position, l.text, l.duration_ms, a.id, a.relative_path FROM lines l LEFT JOIN assets a ON l.audio_asset_id = a.id WHERE l.episode_id = ?1 ORDER BY l.position ASC, l.created_at ASC",
    )?;
    let rows = statement.query_map(params![episode_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<i64>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut cursor = 0i64;
    let mut lines = Vec::new();
    for row in rows {
        let (id, position, text, duration_ms, audio_asset_id, audio_path) = row?;
        let duration = duration_ms
            .filter(|value| *value > 0)
            .unwrap_or_else(|| estimate_duration_ms(&text));
        let start_ms = cursor;
        let end_ms = cursor + duration;
        cursor = end_ms;
        lines.push(LineTiming {
            line_id: id,
            position,
            text,
            start_ms,
            end_ms,
            duration_ms: duration,
            audio_asset_id,
            audio_path,
        });
    }
    Ok(EpisodeTimings {
        episode_id: episode_id.to_string(),
        total_duration_ms: cursor,
        lines,
    })
}

pub fn get_episode_timings(connection: &Connection, episode_id: &str) -> ApiResult<EpisodeTimings> {
    let exists: Option<String> = connection
        .query_row(
            "SELECT id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        return Err(ApiError::not_found(format!(
            "Episode '{episode_id}' not found"
        )));
    }
    load_timings(connection, episode_id)
}

struct KokoroCacheGuard;

impl Drop for KokoroCacheGuard {
    fn drop(&mut self) {
        crate::kokoro::clear_engine_cache();
    }
}

pub async fn generate_episode_voice(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    episode_id: &str,
    input: VoiceGenerateInput,
) -> ApiResult<VoiceGenerationResult> {
    // Release the Kokoro model once the episode is voiced; rendering and other
    // long jobs need the memory on small servers.
    let _kokoro_cache_guard = KokoroCacheGuard;
    let (
        project_id,
        episode_number,
        profile,
        provider_override,
        model_override,
        force,
        lines,
        rules,
        use_kokoro_phoneme_plan,
        use_phonetic_llm,
        phonetic_options,
    ) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        let (project_id, number): (String, i64) = connection
            .query_row(
                "SELECT project_id, number FROM episodes WHERE id = ?1",
                params![episode_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))?;
        let project = storage::get_project(&connection, &project_id)?;
        let profile_id = input
            .voice_profile_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
            .or(project.voice_profile_id.clone())
            .or_else(|| {
                presets::list_voice_profiles(&connection, None)
                    .ok()
                    .and_then(|profiles| profiles.into_iter().next().map(|profile| profile.id))
            })
            .ok_or_else(|| {
                ApiError::validation(
                    "Aucun profil de voix : sélectionnez une voix dans Réglages → Voix off",
                )
            })?;
        let profile = presets::get_voice_profile(&connection, &profile_id)?;
        let provider_override = input
            .provider_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        let model_override = input
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned);
        let lines: Vec<LineVoiceRow> = {
            let mut statement = connection.prepare(
                "SELECT id, position, text, duration_ms, audio_asset_id FROM lines WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
            )?;
            let rows = statement.query_map(params![episode_id], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?;
            let mut result = Vec::new();
            for row in rows {
                result.push(row?);
            }
            result
        };
        if lines.is_empty() {
            return Err(ApiError::validation(
                "L'épisode ne contient aucune ligne à synthétiser",
            ));
        }
        let line_filter = input
            .line_ids
            .as_ref()
            .map(|ids| {
                ids.iter()
                    .map(|id| id.trim().to_string())
                    .filter(|id| !id.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|ids| !ids.is_empty());
        let lines = match line_filter {
            Some(ids) => lines
                .into_iter()
                .filter(|(line_id, _, _, _, _)| ids.contains(line_id))
                .collect::<Vec<_>>(),
            None => lines,
        };
        if lines.is_empty() {
            return Err(ApiError::validation(
                "Aucune ligne sélectionnée à synthétiser",
            ));
        }
        let rules = pronunciation::list_rules(&connection, &project_id).unwrap_or_default();
        let preferred_provider = provider_override
            .clone()
            .or_else(|| profile.provider_id.clone());
        let use_kokoro_phoneme_plan = match preferred_provider.as_deref() {
            Some(provider_id) => {
                connection
                    .query_row(
                        "SELECT kind FROM provider_configs WHERE id = ?1",
                        params![provider_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()?
                    .as_deref()
                    == Some("local-kokoro")
            }
            None => true,
        };
        let use_phonetic_llm = input.use_phonetic_llm.unwrap_or(false);
        let phonetic_options = crate::phonetic::RewriteOptions {
            provider_id: input.phonetic_provider_id.clone(),
            model: input.phonetic_model.clone(),
            instructions: input.phonetic_instructions.clone(),
        };
        (
            project_id,
            number,
            profile,
            provider_override,
            model_override,
            input.force.unwrap_or(false),
            lines,
            rules,
            use_kokoro_phoneme_plan,
            use_phonetic_llm,
            phonetic_options,
        )
    };

    let mut items = Vec::new();
    let mut generated = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;

    for (line_id, position, text, line_duration, audio_asset_id) in lines {
        let (synthesized_text, mut applied_rules, mut phonetic_extra) = if use_phonetic_llm {
            match crate::phonetic::rewrite_line(
                Arc::clone(&db),
                &project_id,
                &text,
                phonetic_options.clone(),
            )
            .await
            {
                Ok(result) => {
                    let extra = json!({
                        "usedLlm": result.used_llm,
                        "providerId": result.provider_id,
                        "model": result.model,
                        "llmAppliedRules": result.llm_applied_rules,
                        "warnings": result.warnings,
                    });
                    (result.transformed, result.applied_rules, Some(extra))
                }
                Err(error) => {
                    let (transformed, applied) = pronunciation::apply_rules(&text, &rules, false);
                    (
                        transformed,
                        applied,
                        Some(json!({
                            "usedLlm": false,
                            "warnings": [error.message],
                        })),
                    )
                }
            }
        } else {
            let (transformed, applied) = pronunciation::apply_rules(&text, &rules, false);
            (transformed, applied, None)
        };
        let mut phoneme_text: Option<String> = None;
        if use_kokoro_phoneme_plan {
            match pronunciation::kokoro_phoneme_plan(&synthesized_text, &rules) {
                Ok(plan) if plan.used_ipa => {
                    for rule in plan.applied_rules {
                        if !applied_rules.contains(&rule) {
                            applied_rules.push(rule);
                        }
                    }
                    phoneme_text = Some(plan.phonemes);
                    match phonetic_extra.as_mut() {
                        Some(serde_json::Value::Object(map)) => {
                            map.insert("kokoroPhonemeInjection".into(), json!(true));
                        }
                        _ => {
                            phonetic_extra = Some(json!({ "kokoroPhonemeInjection": true }));
                        }
                    }
                }
                Ok(_) => {}
                Err(error) => match phonetic_extra.as_mut() {
                    Some(serde_json::Value::Object(map)) => {
                        map.insert("phonemePlanError".into(), json!(error.message));
                    }
                    _ => {
                        phonetic_extra = Some(json!({ "phonemePlanError": error.message }));
                    }
                },
            }
        }
        let signature_text = match phoneme_text.as_deref() {
            Some(phonemes) => format!("{synthesized_text}\u{1f}{phonemes}"),
            None => synthesized_text.clone(),
        };
        let signature = line_signature(
            &text,
            &signature_text,
            &profile,
            provider_override.as_deref(),
            model_override.as_deref(),
        );
        let relative_path = canonical_voice_relative(episode_number, position);
        let project_dir = paths.project_dir(&project_id);
        let target_path = project_dir.join(&relative_path);

        if !force {
            if let Some(asset_id) = audio_asset_id.as_deref() {
                let existing: Option<(String, String, Option<i64>)> = {
                    let connection = db
                        .lock()
                        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                    connection
                        .query_row(
                            "SELECT relative_path, metadata_json, duration_ms FROM assets WHERE id = ?1",
                            params![asset_id],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                        )
                        .optional()?
                };
                if let Some((existing_relative, metadata_json, existing_duration)) = existing {
                    let metadata: serde_json::Value =
                        serde_json::from_str(&metadata_json).unwrap_or(serde_json::Value::Null);
                    let same_signature = metadata.get("lineHash").and_then(|value| value.as_str())
                        == Some(signature.as_str());
                    let existing_path = project_dir.join(&existing_relative);
                    if same_signature && existing_path.is_file() {
                        if existing_path != target_path {
                            if let Some(parent) = target_path.parent() {
                                std::fs::create_dir_all(parent)?;
                            }
                            let temp = target_path.with_extension("wav.tmp");
                            std::fs::copy(&existing_path, &temp)?;
                            std::fs::rename(&temp, &target_path)?;
                            let _ = std::fs::remove_file(&existing_path);
                        }
                        let duration_ms = existing_duration
                            .filter(|value| *value > 0)
                            .or(line_duration)
                            .unwrap_or_else(|| estimate_duration_ms(&text));
                        let connection = db
                            .lock()
                            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                        connection.execute(
                            "UPDATE assets SET relative_path = ?1, updated_at = ?2 WHERE id = ?3",
                            params![relative_path, now(), asset_id],
                        )?;
                        connection.execute(
                            "UPDATE lines SET duration_ms = ?1, updated_at = ?2 WHERE id = ?3",
                            params![duration_ms, now(), line_id],
                        )?;
                        let _ = relative_path;
                        skipped += 1;
                        items.push(VoiceLineOutcome {
                            line_id,
                            position,
                            ok: true,
                            skipped: true,
                            audio_path: Some(target_path.to_string_lossy().to_string()),
                            relative_path: Some(relative_path),
                            duration_ms: Some(duration_ms),
                            error: None,
                        });
                        storage::sync_project_manifest(&connection, paths, &project_id)?;
                        continue;
                    }
                }
            }
        }

        let result = tts::synthesize_speech(
            Arc::clone(&db),
            paths,
            client,
            TtsSynthesizeInput {
                project_id: Some(project_id.clone()),
                provider_id: provider_override.clone(),
                voice_profile_id: Some(profile.id.clone()),
                model: model_override.clone(),
                text: synthesized_text.clone(),
                response_format: Some("wav".into()),
                phoneme_text: phoneme_text.clone(),
                ..Default::default()
            },
            DEFAULT_RETRY_BASE_MS,
        )
        .await;

        let result = match result {
            Ok(result) => result,
            Err(error) => {
                failed += 1;
                items.push(VoiceLineOutcome {
                    line_id,
                    position,
                    ok: false,
                    skipped: false,
                    audio_path: None,
                    relative_path: None,
                    duration_ms: None,
                    error: Some(error.message),
                });
                continue;
            }
        };

        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let source_path = std::path::PathBuf::from(&result.path);
        if source_path != target_path {
            let temp = target_path.with_extension("wav.tmp");
            std::fs::copy(&source_path, &temp)?;
            std::fs::rename(&temp, &target_path)?;
        }
        let bytes = std::fs::metadata(&target_path)?.len() as i64;
        let timestamp = now();
        let metadata = json!({
            "lineHash": signature,
            "voiceProfileId": profile.id,
            "cacheKey": result.cache_key,
            "sourceText": text,
            "synthesizedText": synthesized_text,
            "lexiconApplied": applied_rules,
            "phonetic": phonetic_extra,
            "phonemes": phoneme_text,
        })
        .to_string();
        {
            let connection = db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            let old_relative: Option<String> = if let Some(asset_id) = audio_asset_id.as_deref() {
                connection
                    .query_row(
                        "SELECT relative_path FROM assets WHERE id = ?1",
                        params![asset_id],
                        |row| row.get(0),
                    )
                    .optional()?
            } else {
                None
            };
            let asset_id = if let Some(asset_id) = audio_asset_id {
                connection.execute(
                    "UPDATE assets SET relative_path = ?1, mime_type = 'audio/wav', bytes = ?2, duration_ms = ?3, hash = ?4, metadata_json = ?5, updated_at = ?6 WHERE id = ?7",
                    params![
                        relative_path,
                        bytes,
                        result.duration_ms,
                        result.cache_key,
                        metadata,
                        timestamp,
                        asset_id
                    ],
                )?;
                asset_id
            } else {
                let new_id = Uuid::new_v4().to_string();
                connection.execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, hash, metadata_json, is_favorite, created_at, updated_at) VALUES (?1, ?2, ?3, 'audio', ?4, 'audio/wav', ?5, ?6, ?7, ?8, 0, ?9, ?9)",
                    params![
                        new_id,
                        project_id,
                        episode_id,
                        relative_path,
                        bytes,
                        result.duration_ms,
                        result.cache_key,
                        metadata,
                        timestamp
                    ],
                )?;
                connection.execute(
                    "UPDATE lines SET audio_asset_id = ?1 WHERE id = ?2",
                    params![new_id, line_id],
                )?;
                new_id
            };
            connection.execute(
                "UPDATE lines SET duration_ms = ?1, updated_at = ?2 WHERE id = ?3",
                params![result.duration_ms, timestamp, line_id],
            )?;
            let _ = asset_id;
            if let Some(old_relative) = old_relative {
                if old_relative != relative_path && old_relative.starts_with("media/") {
                    let old_path = project_dir.join(old_relative);
                    let _ = std::fs::remove_file(old_path);
                }
            }
            storage::sync_project_manifest(&connection, paths, &project_id)?;
        }
        generated += 1;
        items.push(VoiceLineOutcome {
            line_id,
            position,
            ok: true,
            skipped: false,
            audio_path: Some(target_path.to_string_lossy().to_string()),
            relative_path: Some(relative_path),
            duration_ms: Some(result.duration_ms),
            error: None,
        });
    }

    let timings = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        load_timings(&connection, episode_id)?
    };
    Ok(VoiceGenerationResult {
        episode_id: episode_id.to_string(),
        episode_number,
        total: generated + skipped + failed,
        generated,
        skipped,
        failed,
        items,
        timings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProjectInput, CreateVoiceProfileInput, ProviderModels};
    use crate::providers;
    use crate::secrets::env_var_name;
    use crate::storage::{create_project, write_setting};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    struct MockTts {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        count: Arc<AtomicUsize>,
    }

    impl MockTts {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let count = Arc::new(AtomicUsize::new(0));
            let stop_ref = Arc::clone(&stop);
            let count_ref = Arc::clone(&count);
            let handle = thread::spawn(move || {
                let body = b"RIFFfakewavdata".to_vec();
                while !stop_ref.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let mut buffer = Vec::new();
                            let mut chunk = [0u8; 4096];
                            let mut header_end = None;
                            loop {
                                match stream.read(&mut chunk) {
                                    Ok(0) => break,
                                    Ok(read) => {
                                        buffer.extend_from_slice(&chunk[..read]);
                                        if let Some(pos) =
                                            buffer.windows(4).position(|w| w == b"\r\n\r\n")
                                        {
                                            header_end = Some(pos + 4);
                                            break;
                                        }
                                    }
                                    Err(_) => break,
                                }
                            }
                            if let Some(end) = header_end {
                                let headers = String::from_utf8_lossy(&buffer[..end]).to_string();
                                let content_length: usize = headers
                                    .lines()
                                    .find_map(|line| {
                                        line.to_lowercase()
                                            .strip_prefix("content-length:")
                                            .and_then(|v| v.trim().parse().ok())
                                    })
                                    .unwrap_or(0);
                                while buffer.len() < end + content_length {
                                    match stream.read(&mut chunk) {
                                        Ok(0) => break,
                                        Ok(read) => buffer.extend_from_slice(&chunk[..read]),
                                        Err(_) => break,
                                    }
                                }
                                count_ref.fetch_add(1, Ordering::SeqCst);
                                let head = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.write_all(&body);
                                let _ = stream.flush();
                            }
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
            }
        }
    }

    impl Drop for MockTts {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    #[cfg(unix)]
    fn fake_ffprobe(dir: &std::path::Path) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("ffprobe");
        std::fs::write(&path, "#!/bin/sh\necho 1.250000\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn generates_canonical_voice_files_with_cache_and_resume() {
        let server = MockTts::start();
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffprobe = fake_ffprobe(dir.path());
        write_setting(&connection, "ffprobe_path", ffprobe.to_str().unwrap()).unwrap();
        let var = env_var_name("voice-provider");
        unsafe {
            std::env::set_var(&var, "voice-key");
        }
        providers::create_provider(
            &connection,
            crate::models::CreateProviderInput {
                id: Some("voice-provider".into()),
                name: "Voice".into(),
                base_url: server.base_url.clone(),
                models: Some(ProviderModels {
                    tts: vec!["tts-fr".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Voix".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let profile = presets::create_voice_profile(
            &connection,
            CreateVoiceProfileInput {
                project_id: Some(project.id.clone()),
                name: "Profil test".into(),
                provider_id: Some("voice-provider".into()),
                model: Some("tts-fr".into()),
                voice: Some("sarah".into()),
                language: Some("fr".into()),
                ..Default::default()
            },
        )
        .unwrap();
        connection
            .execute(
                "UPDATE projects SET voice_profile_id = ?1 WHERE id = ?2",
                params![profile.id, project.id],
            )
            .unwrap();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène', 'Awa marche', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 'sc-1', 1, 'Awa marche vers le fleuve.', 3000, ?1, ?1), ('li-2', 'ep-1', 'sc-1', 2, 'Le soleil se couche.', 3000, ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let first = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput::default(),
        )
        .await
        .unwrap();
        assert_eq!(first.total, 2);
        assert_eq!(first.generated, 2);
        assert_eq!(first.skipped, 0);
        assert_eq!(first.timings.total_duration_ms, 2500);
        assert_eq!(first.timings.lines[0].start_ms, 0);
        assert_eq!(first.timings.lines[1].start_ms, 1250);
        assert!(paths
            .project_dir(&project.id)
            .join("media/audio/01-01.wav")
            .is_file());
        assert!(paths
            .project_dir(&project.id)
            .join("media/audio/01-02.wav")
            .is_file());
        let requests_after_first = server.count.load(Ordering::SeqCst);
        assert_eq!(requests_after_first, 2);

        let second = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput::default(),
        )
        .await
        .unwrap();
        assert_eq!(second.skipped, 2);
        assert_eq!(second.generated, 0);
        assert_eq!(server.count.load(Ordering::SeqCst), requests_after_first);

        {
            let connection = db.lock().unwrap();
            crate::script::update_line(
                &connection,
                &paths,
                "li-2",
                crate::models::UpdateLineInput {
                    text: Some("La lune se lève sur le village.".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let third = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput::default(),
        )
        .await
        .unwrap();
        assert_eq!(third.skipped, 1);
        assert_eq!(third.generated, 1);
        assert_eq!(
            server.count.load(Ordering::SeqCst),
            requests_after_first + 1
        );

        // Simulate a crash that lost line 1 asset/file: only that line must be regenerated.
        {
            let connection = db.lock().unwrap();
            connection
                .execute(
                    "UPDATE lines SET audio_asset_id = NULL WHERE id = 'li-1'",
                    [],
                )
                .unwrap();
            std::fs::remove_file(paths.project_dir(&project.id).join("media/audio/01-01.wav"))
                .unwrap();
            let _ = std::fs::remove_dir_all(paths.cache_dir(Some(&project.id), "tts"));
        }
        let fourth = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput::default(),
        )
        .await
        .unwrap();
        assert_eq!(fourth.skipped, 1);
        assert_eq!(fourth.generated, 1);
        assert_eq!(
            server.count.load(Ordering::SeqCst),
            requests_after_first + 2
        );

        // Adding a pronunciation rule changes the synthesized text hash: only the
        // matching line is regenerated, while the stored/subtitle text is untouched.
        {
            let connection = db.lock().unwrap();
            crate::pronunciation::save_rule(
                &connection,
                &project.id,
                crate::models::PronunciationRuleInput {
                    id: None,
                    source: "Awa".into(),
                    replacement: "Awaa".into(),
                    mode: Some("orthographic".into()),
                },
            )
            .unwrap();
        }
        let fifth = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput::default(),
        )
        .await
        .unwrap();
        assert_eq!(fifth.generated, 1);
        assert_eq!(fifth.skipped, 1);
        assert_eq!(
            server.count.load(Ordering::SeqCst),
            requests_after_first + 3
        );
        {
            let connection = db.lock().unwrap();
            let text: String = connection
                .query_row("SELECT text FROM lines WHERE id = 'li-1'", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(text, "Awa marche vers le fleuve.");
            let metadata: String = connection
                .query_row(
                    "SELECT a.metadata_json FROM assets a JOIN lines l ON l.audio_asset_id = a.id WHERE l.id = 'li-1'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let metadata: serde_json::Value = serde_json::from_str(&metadata).unwrap();
            assert_eq!(metadata["sourceText"], "Awa marche vers le fleuve.");
            assert_eq!(metadata["synthesizedText"], "Awaa marche vers le fleuve.");
        }

        // Targeted regeneration only processes the requested line.
        let sixth = generate_episode_voice(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            VoiceGenerateInput {
                line_ids: Some(vec!["li-2".into()]),
                force: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(sixth.total, 1);
        assert_eq!(sixth.generated, 1);
        assert_eq!(sixth.items[0].line_id, "li-2");
        assert_eq!(
            server.count.load(Ordering::SeqCst),
            requests_after_first + 4
        );
        unsafe {
            std::env::remove_var(&var);
        }
    }
}
