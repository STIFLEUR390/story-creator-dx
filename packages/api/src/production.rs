use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use uuid::Uuid;

use crate::ai_http::DEFAULT_RETRY_BASE_MS;
use crate::binaries;
use crate::error::{ApiError, ApiResult};
use crate::images;
use crate::models::{EpisodeImageItem, EpisodeImageRequest, EpisodeImagesResult, ImageBatchInput};
use crate::storage::{self, StoragePaths};
use crate::storyboard;

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub async fn generate_episode_images(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    episode_id: &str,
    input: EpisodeImageRequest,
    retry_base_delay_ms: u64,
) -> ApiResult<EpisodeImagesResult> {
    let (project_id, episode_number, all_shots) = {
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
        let storyboard = storyboard::get_storyboard(&connection, episode_id)?;
        (project_id, number, storyboard.shots)
    };
    if all_shots.is_empty() {
        return Err(ApiError::validation(
            "Aucun storyboard pour cet épisode : générez le storyboard d'abord",
        ));
    }
    let project_dir = paths.project_dir(&project_id);

    let target_shots: Vec<_> = if let Some(shot_ids) = input.shot_ids.as_ref() {
        let mut selected = Vec::new();
        for shot_id in shot_ids {
            let shot = all_shots
                .iter()
                .find(|shot| &shot.id == shot_id)
                .ok_or_else(|| {
                    ApiError::validation(format!(
                        "Le plan '{shot_id}' n'appartient pas à cet épisode"
                    ))
                })?;
            selected.push(shot.clone());
        }
        selected
    } else if input.force.unwrap_or(false) {
        all_shots.clone()
    } else {
        all_shots
            .iter()
            .filter(|shot| {
                if shot.image_asset_id.is_none() || shot.needs_regeneration {
                    return true;
                }
                match shot.image_path.as_deref() {
                    Some(relative) => !project_dir.join(relative).is_file(),
                    None => true,
                }
            })
            .cloned()
            .collect()
    };

    let total_shots = all_shots.len();
    let requested = target_shots.len();
    let mut items = Vec::new();
    let mut generated = 0usize;
    let mut cached = 0usize;
    let mut failed = 0usize;

    for chunk in target_shots.chunks(3) {
        let prompts: Vec<String> = chunk.iter().map(|shot| shot.prompt.clone()).collect();
        let batch = images::generate_images_batch(
            Arc::clone(&db),
            paths,
            client,
            ImageBatchInput {
                project_id: Some(project_id.clone()),
                provider_id: input.provider_id.clone(),
                model: input.model.clone(),
                prompts,
                aspect_ratio: Some("9:16".into()),
                resolution: input.resolution.clone().or(Some("1K".into())),
                response_format: Some("b64_json".into()),
                input_references: input.input_references.clone(),
            },
            retry_base_delay_ms,
        )
        .await?;

        for (shot, item) in chunk.iter().zip(batch.items) {
            if !item.ok {
                failed += 1;
                items.push(EpisodeImageItem {
                    shot_id: shot.id.clone(),
                    position: shot.position,
                    ok: false,
                    cached: false,
                    relative_path: None,
                    path: None,
                    error: item.error,
                });
                continue;
            }
            let Some(image) = item.result else {
                failed += 1;
                items.push(EpisodeImageItem {
                    shot_id: shot.id.clone(),
                    position: shot.position,
                    ok: false,
                    cached: false,
                    relative_path: None,
                    path: None,
                    error: Some("Résultat d'image manquant".to_string()),
                });
                continue;
            };
            let relative_path =
                storyboard::canonical_shot_image_relative(episode_number, shot.position);
            let target_path = project_dir.join(&relative_path);
            let source_path = std::path::PathBuf::from(&image.path);
            let timestamp = now();
            let update_result = (|| -> ApiResult<i64> {
                let connection = db
                    .lock()
                    .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                binaries::ensure_png_file(
                    &connection,
                    &source_path,
                    &target_path,
                    image.mime_type == "image/png",
                )?;
                let bytes = std::fs::metadata(&target_path)?.len() as i64;
                let metadata = json!({
                    "shotId": shot.id,
                    "promptHash": shot.prompt_hash,
                    "cacheKey": image.cache_key,
                })
                .to_string();
                let old_relative: Option<String> =
                    if let Some(asset_id) = shot.image_asset_id.as_deref() {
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
                if let Some(asset_id) = shot.image_asset_id.as_deref() {
                    connection.execute(
                        "UPDATE assets SET episode_id = ?1, kind = 'image', relative_path = ?2, mime_type = 'image/png', bytes = ?3, hash = ?4, metadata_json = ?5, updated_at = ?6 WHERE id = ?7",
                        params![
                            episode_id,
                            relative_path,
                            bytes,
                            image.cache_key,
                            metadata,
                            timestamp,
                            asset_id
                        ],
                    )?;
                } else {
                    let new_asset_id = Uuid::new_v4().to_string();
                    connection.execute(
                        "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, hash, metadata_json, is_favorite, created_at, updated_at) VALUES (?1, ?2, ?3, 'image', ?4, 'image/png', ?5, ?6, ?7, 0, ?8, ?8)",
                        params![
                            new_asset_id,
                            project_id,
                            episode_id,
                            relative_path,
                            bytes,
                            image.cache_key,
                            metadata,
                            timestamp
                        ],
                    )?;
                    connection.execute(
                        "UPDATE storyboard_shots SET image_asset_id = ?1 WHERE id = ?2",
                        params![new_asset_id, shot.id],
                    )?;
                }
                connection.execute(
                    "UPDATE storyboard_shots SET image_generated_prompt_hash = ?1, review_status = 'pending', review_flags_json = '[]', updated_at = ?2 WHERE id = ?3",
                    params![shot.prompt_hash, timestamp, shot.id],
                )?;
                if let Some(old_relative) = old_relative {
                    if old_relative != relative_path && old_relative.starts_with("media/") {
                        let _ = std::fs::remove_file(project_dir.join(old_relative));
                    }
                }
                storage::sync_project_manifest(&connection, paths, &project_id)?;
                Ok(bytes)
            })();
            match update_result {
                Ok(_) => {
                    if image.cached {
                        cached += 1;
                    } else {
                        generated += 1;
                    }
                    items.push(EpisodeImageItem {
                        shot_id: shot.id.clone(),
                        position: shot.position,
                        ok: true,
                        cached: image.cached,
                        relative_path: Some(relative_path.clone()),
                        path: Some(target_path.to_string_lossy().to_string()),
                        error: None,
                    });
                }
                Err(error) => {
                    failed += 1;
                    items.push(EpisodeImageItem {
                        shot_id: shot.id.clone(),
                        position: shot.position,
                        ok: false,
                        cached: false,
                        relative_path: None,
                        path: None,
                        error: Some(error.message),
                    });
                }
            }
        }
    }

    Ok(EpisodeImagesResult {
        episode_id: episode_id.to_string(),
        episode_number,
        total_shots,
        requested,
        generated,
        cached,
        failed,
        items,
    })
}

pub async fn generate_episode_images_default(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    episode_id: &str,
    input: EpisodeImageRequest,
) -> ApiResult<EpisodeImagesResult> {
    generate_episode_images(db, paths, client, episode_id, input, DEFAULT_RETRY_BASE_MS).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProjectInput, ProviderModels};
    use crate::providers;
    use crate::secrets::env_var_name;
    use crate::storage::create_project;
    use base64::Engine;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    const PNG_BYTES: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 0];

    struct MockImageServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        requests: Arc<AtomicUsize>,
        max_active: Arc<AtomicUsize>,
    }

    impl MockImageServer {
        fn start(slow_first: bool) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_ref = Arc::clone(&stop);
            let requests = Arc::new(AtomicUsize::new(0));
            let requests_ref = Arc::clone(&requests);
            let max_active = Arc::new(AtomicUsize::new(0));
            let max_active_ref = Arc::clone(&max_active);
            let encoded = base64::engine::general_purpose::STANDARD.encode(PNG_BYTES);
            let handle = thread::spawn(move || {
                let active = Arc::new(AtomicUsize::new(0));
                let first_request_done = Arc::new(AtomicBool::new(false));
                while !stop_ref.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let active = Arc::clone(&active);
                            let max_active = Arc::clone(&max_active_ref);
                            let requests = Arc::clone(&requests_ref);
                            let encoded = encoded.clone();
                            let first_request_done = Arc::clone(&first_request_done);
                            thread::spawn(move || {
                                let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                                max_active.fetch_max(current, Ordering::SeqCst);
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
                                    let headers =
                                        String::from_utf8_lossy(&buffer[..end]).to_string();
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
                                    let _ = String::from_utf8_lossy(&buffer[end..]);
                                    let delay = if slow_first
                                        && !first_request_done.swap(true, Ordering::SeqCst)
                                    {
                                        160
                                    } else {
                                        2
                                    };
                                    thread::sleep(Duration::from_millis(delay));
                                    requests.fetch_add(1, Ordering::SeqCst);
                                    let response =
                                        json!({"data": [{"b64_json": encoded}]}).to_string();
                                    let head = format!(
                                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                        response.len()
                                    );
                                    let _ = stream.write_all(head.as_bytes());
                                    let _ = stream.write_all(response.as_bytes());
                                    let _ = stream.flush();
                                }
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

    fn setup_batch_episode(
        paths: &StoragePaths,
        connection: &rusqlite::Connection,
        server_base_url: &str,
        total_duration_ms: i64,
        provider_id: &str,
    ) -> String {
        let var = env_var_name(provider_id);
        unsafe {
            std::env::set_var(&var, "image-key");
        }
        providers::create_provider(
            connection,
            crate::models::CreateProviderInput {
                id: Some(provider_id.into()),
                name: "Batch".into(),
                base_url: server_base_url.into(),
                models: Some(ProviderModels {
                    image: vec!["image-model".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let project = create_project(
            connection,
            paths,
            CreateProjectInput {
                name: "Batch".into(),
                ..Default::default()
            },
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
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène', 'Awa marche vers le fleuve.', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 'sc-1', 1, 'Awa marche.', ?1, ?2, ?2)",
                params![total_duration_ms, timestamp],
            )
            .unwrap();
        storyboard::generate_storyboard(connection, paths, "ep-1").unwrap();
        project.id
    }

    #[tokio::test]
    async fn generates_20_canonical_images_in_batches_and_resumes_missing_only() {
        let server = MockImageServer::start(false);
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let provider_id = "batch-image-20";
        let project_id =
            setup_batch_episode(&paths, &connection, &server.base_url, 72000, provider_id);
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let first = generate_episode_images(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            EpisodeImageRequest {
                provider_id: Some(provider_id.into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(first.total_shots, 20);
        assert_eq!(first.requested, 20);
        assert_eq!(first.items.len(), 20);
        assert_eq!(
            first.failed,
            0,
            "errors: {:?}",
            first.items.iter().filter(|i| !i.ok).collect::<Vec<_>>()
        );
        assert_eq!(first.generated, 20);
        assert!(server.max_active.load(Ordering::SeqCst) <= 3);
        for position in 1..=20 {
            let relative = format!("media/img/01-{position:02}.png");
            assert!(
                paths.project_dir(&project_id).join(&relative).is_file(),
                "missing {relative}"
            );
        }
        let requests_after = server.requests.load(Ordering::SeqCst);
        let second = generate_episode_images(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            EpisodeImageRequest {
                provider_id: Some(provider_id.into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(second.requested, 0);
        assert_eq!(server.requests.load(Ordering::SeqCst), requests_after);

        // Missing file (and cache cleared) => only that image is regenerated.
        std::fs::remove_file(paths.project_dir(&project_id).join("media/img/01-05.png")).unwrap();
        let _ = std::fs::remove_dir_all(paths.cache_dir(Some(&project_id), "img"));
        let third = generate_episode_images(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            EpisodeImageRequest {
                provider_id: Some(provider_id.into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(third.requested, 1);
        assert_eq!(third.items[0].position, 5);
        assert!(third.items[0].ok);
        assert!(paths
            .project_dir(&project_id)
            .join("media/img/01-05.png")
            .is_file());
        assert_eq!(server.requests.load(Ordering::SeqCst), requests_after + 1);
        unsafe {
            std::env::remove_var(env_var_name(provider_id));
        }
    }

    #[tokio::test]
    async fn retries_after_provider_timeout() {
        let server = MockImageServer::start(true);
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let provider_id = "batch-image-timeout";
        setup_batch_episode(&paths, &connection, &server.base_url, 3600, provider_id);
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(100))
            .build()
            .unwrap();
        let result = generate_episode_images(
            Arc::clone(&db),
            &paths,
            &client,
            "ep-1",
            EpisodeImageRequest {
                provider_id: Some(provider_id.into()),
                ..Default::default()
            },
            1,
        )
        .await
        .unwrap();
        assert_eq!(result.requested, 1);
        assert_eq!(result.failed, 0, "items: {:?}", result.items);
        assert!(result.items[0].ok);
        unsafe {
            std::env::remove_var(env_var_name(provider_id));
        }
    }
}
