use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use futures::StreamExt;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::kokoro;
use crate::models::LocalTtsVoice;
use crate::storage::StoragePaths;

/// Identifiant catalogue du bundle Kokoro-82M + voix française SIWIS.
pub const VOICE_ID: &str = "kokoro-ff-siwis";
const VOICE_LABEL: &str = "Siwis — Kokoro-82M (français, recommandé)";

pub fn download_client() -> ApiResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(std::time::Duration::from_secs(1800))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|error| ApiError::internal(format!("Client de téléchargement Kokoro: {error}")))
}

pub async fn download_file(
    client: &reqwest::Client,
    url: &str,
    destination: &Path,
    sha256: &str,
    expected_bytes: u64,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64),
) -> ApiResult<()> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = destination.with_file_name(format!(
        "{}.part",
        destination
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "kokoro".to_string())
    ));
    let existing = std::fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0);
    if existing >= expected_bytes && expected_bytes > 0 {
        let _ = std::fs::remove_file(&part);
    }
    let resume_from = std::fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0);
    if resume_from > 0 && resume_from < expected_bytes {
        on_progress(resume_from);
    }
    let mut request = client.get(url);
    if resume_from > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={resume_from}-"));
    }
    let response = request.send().await.map_err(|error| {
        ApiError::new("DOWNLOAD_ERROR", format!("Téléchargement Kokoro: {error}"))
    })?;
    if !response.status().is_success() {
        return Err(ApiError::new(
            "DOWNLOAD_ERROR",
            format!("Téléchargement Kokoro: HTTP {}", response.status()),
        ));
    }
    let append = resume_from > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut downloaded = if append { resume_from } else { 0 };
    let mut file = if append {
        std::fs::OpenOptions::new().append(true).open(&part)?
    } else {
        std::fs::File::create(&part)?
    };
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::SeqCst) {
            return Err(ApiError::new("DOWNLOAD_CANCELLED", "Téléchargement annulé"));
        }
        let chunk = chunk.map_err(|error| {
            ApiError::new(
                "DOWNLOAD_ERROR",
                format!("Lecture du téléchargement Kokoro: {error}"),
            )
        })?;
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        if downloaded > expected_bytes {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(ApiError::new(
                "DOWNLOAD_ERROR",
                "Fichier Kokoro plus volumineux que prévu",
            ));
        }
        on_progress(downloaded);
    }
    file.flush()?;
    drop(file);
    if downloaded != expected_bytes {
        return Err(ApiError::new(
            "DOWNLOAD_ERROR",
            format!(
                "Taille incorrecte pour {}: {downloaded} au lieu de {expected_bytes}",
                destination.display()
            ),
        ));
    }
    let actual = sha256_file(&part)?;
    if actual != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(ApiError::new(
            "DOWNLOAD_HASH_MISMATCH",
            format!("SHA-256 incorrect pour {}: {actual}", destination.display()),
        ));
    }
    if destination.exists() {
        let _ = std::fs::remove_file(destination);
    }
    std::fs::rename(&part, destination)?;
    Ok(())
}

fn sha256_file(path: &Path) -> ApiResult<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn find_voice(voice_id: &str) -> ApiResult<()> {
    if matches!(voice_id, VOICE_ID | kokoro::DEFAULT_VOICE) {
        Ok(())
    } else {
        Err(ApiError::not_found(format!(
            "Modèle local Kokoro inconnu: {voice_id}"
        )))
    }
}

fn to_voice(paths: &StoragePaths) -> LocalTtsVoice {
    LocalTtsVoice {
        id: VOICE_ID.to_string(),
        label: VOICE_LABEL.to_string(),
        language: "fr_FR".to_string(),
        quality: "Kokoro-82M".to_string(),
        license: "Apache-2.0 (modèle) + CC-BY 4.0 (voix)".to_string(),
        attribution: Some(
            "Voix SIWIS (Université d'Édimbourg, CC-BY 4.0) — Kokoro-82M (Apache-2.0)".to_string(),
        ),
        bytes: kokoro::MODEL_BYTES as i64,
        url: kokoro::MODEL_URL.to_string(),
        sha256: kokoro::MODEL_SHA256.to_string(),
        config_bytes: kokoro::VOICES_BYTES as i64,
        config_url: kokoro::VOICES_URL.to_string(),
        config_sha256: kokoro::VOICES_SHA256.to_string(),
        downloaded: kokoro::models_ready(paths),
        default: true,
    }
}

pub fn list_voices(paths: &StoragePaths) -> Vec<LocalTtsVoice> {
    vec![to_voice(paths)]
}

pub fn delete_voice(paths: &StoragePaths, voice_id: &str) -> ApiResult<Vec<LocalTtsVoice>> {
    find_voice(voice_id)?;
    if std::env::var_os("STORY_CREATOR_KOKORO_MODEL_PATH").is_some()
        || std::env::var_os("STORY_CREATOR_KOKORO_VOICES_PATH").is_some()
    {
        return Err(ApiError::validation(
            "Suppression désactivée lorsque les chemins Kokoro sont surchargés par l'environnement",
        ));
    }
    let (model, voices) = kokoro::model_paths(paths);
    for path in [
        model.clone(),
        voices.clone(),
        model.with_file_name(format!("{}.part", kokoro::MODEL_FILE_NAME)),
        voices.with_file_name(format!("{}.part", kokoro::VOICES_FILE_NAME)),
    ] {
        if path.is_file() {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(list_voices(paths))
}

pub fn model_paths(paths: &StoragePaths) -> (PathBuf, PathBuf) {
    kokoro::model_paths(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;
    use tempfile::tempdir;

    #[test]
    fn catalog_exposes_one_verified_french_kokoro_bundle() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let voices = list_voices(&paths);
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].id, VOICE_ID);
        assert_eq!(voices[0].sha256.len(), 64);
        assert_eq!(voices[0].config_sha256.len(), 64);
        assert!(!voices[0].downloaded);
        assert!(find_voice("fr_FR-siwis-medium").is_err());
    }

    #[tokio::test]
    async fn download_client_follows_cross_origin_redirect() {
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        let target_addr = target.local_addr().unwrap();
        let payload = b"redirected-model".to_vec();
        let payload_clone = payload.clone();
        let target_handle = thread::spawn(move || {
            let (mut stream, _) = target.accept().unwrap();
            let mut buffer = [0u8; 1024];
            let _ = stream.read(&mut buffer);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload_clone.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&payload_clone);
        });
        let source = TcpListener::bind("127.0.0.1:0").unwrap();
        let source_addr = source.local_addr().unwrap();
        let source_handle = thread::spawn(move || {
            let (mut stream, _) = source.accept().unwrap();
            let mut buffer = [0u8; 1024];
            let _ = stream.read(&mut buffer);
            let head = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://{target_addr}/model.bin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
        });
        let dir = tempdir().unwrap();
        let destination = dir.path().join("model.bin");
        let digest = format!("{:x}", Sha256::digest(&payload));
        let cancel = AtomicBool::new(false);
        let client = download_client().unwrap();
        download_file(
            &client,
            &format!("http://{source_addr}/model.bin"),
            &destination,
            &digest,
            payload.len() as u64,
            &cancel,
            |_| {},
        )
        .await
        .unwrap();
        source_handle.join().unwrap();
        target_handle.join().unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), payload);
    }

    #[tokio::test]
    async fn downloads_resumes_and_verifies_hash() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = b"0123456789abcdef".to_vec();
        let payload_for_server = payload.clone();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).to_string();
            let start = request
                .lines()
                .find_map(|line| {
                    line.to_lowercase()
                        .strip_prefix("range: bytes=")
                        .map(|v| v.to_string())
                })
                .and_then(|value| {
                    value
                        .split('-')
                        .next()
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            let body = &payload_for_server[start..];
            let status = if start > 0 {
                "206 Partial Content"
            } else {
                "200 OK"
            };
            let extra = if start > 0 {
                format!(
                    "Content-Range: bytes {start}-{}/{}\r\n",
                    payload_for_server.len() - 1,
                    payload_for_server.len()
                )
            } else {
                String::new()
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
        });
        let dir = tempdir().unwrap();
        let destination = dir.path().join("model.bin");
        let part = dir.path().join("model.bin.part");
        std::fs::write(&part, &payload[..5]).unwrap();
        let digest = format!("{:x}", Sha256::digest(&payload));
        let cancel = AtomicBool::new(false);
        let client = reqwest::Client::new();
        download_file(
            &client,
            &format!("http://{addr}/model.bin"),
            &destination,
            &digest,
            payload.len() as u64,
            &cancel,
            |_| {},
        )
        .await
        .unwrap();
        handle.join().unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), payload);
        assert!(!part.exists());
    }
}
