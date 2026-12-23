//! File transfers for the web build: the browser sends file bytes as base64
//! through a server function, the server stages them in `cache/uploads/`, and
//! the existing import/export functions work on that staged path.

use std::path::{Path, PathBuf};

use base64::Engine;

use crate::error::{ApiError, ApiResult};
use crate::storage::StoragePaths;

/// Maximum raw bytes accepted by one web transfer (upload or export).
///
/// shortcut: base64 over JSON keeps the whole file in memory; 64 MiB is safe
/// for the default container and covers most projects. Upgrade to streaming
/// multipart/HTTP routes if larger archives must move through the web UI.
pub const MAX_TRANSFER_BYTES: usize = 64 * 1024 * 1024;

const MAX_ENCODED_BYTES: usize = MAX_TRANSFER_BYTES / 3 * 4 + 4;

pub fn uploads_dir(paths: &StoragePaths) -> PathBuf {
    paths.cache_dir(None, "uploads")
}

fn sanitize_upload_name(raw: &str) -> ApiResult<String> {
    let name = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | ' ')
        })
        .collect::<String>();
    let name = name.trim().trim_start_matches('.').trim();
    if name.is_empty() {
        return Err(ApiError::validation("Nom de fichier invalide"));
    }
    Ok(name.chars().take(120).collect())
}

fn decode_base64(data_base64: &str) -> ApiResult<Vec<u8>> {
    if data_base64.len() > MAX_ENCODED_BYTES {
        return Err(ApiError::validation(format!(
            "Fichier trop volumineux (max {} Mo)",
            MAX_TRANSFER_BYTES / (1024 * 1024)
        )));
    }
    let compact: String = data_base64
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|_| ApiError::validation("Données de fichier base64 invalides"))?;
    if bytes.len() > MAX_TRANSFER_BYTES {
        return Err(ApiError::validation(format!(
            "Fichier trop volumineux (max {} Mo)",
            MAX_TRANSFER_BYTES / (1024 * 1024)
        )));
    }
    Ok(bytes)
}

/// Decode a browser upload and persist it under `cache/uploads/`.
pub fn stage_upload(
    paths: &StoragePaths,
    file_name: &str,
    data_base64: &str,
) -> ApiResult<(PathBuf, String, usize)> {
    let name = sanitize_upload_name(file_name)?;
    let bytes = decode_base64(data_base64)?;
    if bytes.is_empty() {
        return Err(ApiError::validation("Le fichier envoyé est vide"));
    }
    let directory = uploads_dir(paths);
    std::fs::create_dir_all(&directory)?;
    let path = directory.join(format!("{}-{name}", uuid::Uuid::new_v4()));
    std::fs::write(&path, &bytes)?;
    Ok((path, name, bytes.len()))
}

/// Delete a staged upload. Only files directly inside `cache/uploads/` are
/// accepted, which keeps the server function from becoming an arbitrary
/// file-deletion primitive.
pub fn discard_upload(paths: &StoragePaths, path: &str) -> ApiResult<bool> {
    let directory = uploads_dir(paths);
    let candidate = Path::new(path);
    if !candidate.is_absolute() {
        return Err(ApiError::validation(
            "Chemin de fichier temporaire invalide",
        ));
    }
    let Ok(directory) = directory.canonicalize() else {
        return Ok(false);
    };
    let Ok(canonical) = candidate.canonicalize() else {
        return Ok(false);
    };
    if canonical.parent() != Some(directory.as_path()) {
        return Err(ApiError::validation(
            "Le fichier n'appartient pas aux fichiers temporaires d'import",
        ));
    }
    std::fs::remove_file(canonical)?;
    Ok(true)
}

/// Zip a project into `cache/uploads/` and return it base64-encoded so the
/// browser can trigger a download.
pub fn export_project_zip_transfer(
    connection: &rusqlite::Connection,
    paths: &StoragePaths,
    id: &str,
) -> ApiResult<crate::models::FileTransfer> {
    let project = crate::storage::get_project(connection, id)?;
    let directory = uploads_dir(paths);
    std::fs::create_dir_all(&directory)?;
    let destination = directory.join(format!("export-{}.zip", uuid::Uuid::new_v4()));
    let result =
        crate::storage::export_project_zip(connection, paths, id, &destination.to_string_lossy());
    let result = result.and_then(|_| {
        let bytes = crate::security::read_file_limited(&destination, MAX_TRANSFER_BYTES as u64)
            .map_err(|error| {
                if error.message.contains("volumineux") {
                    ApiError::validation(format!(
                        "Projet trop volumineux pour l'export web (max {} Mo) ; utilisez l'export ZIP desktop",
                        MAX_TRANSFER_BYTES / (1024 * 1024)
                    ))
                } else {
                    error
                }
            })?;
        Ok(crate::models::FileTransfer {
            file_name: format!("{}.zip", sanitize_upload_name(&project.name)?.trim()),
            data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
            bytes: bytes.len(),
        })
    });
    let _ = std::fs::remove_file(&destination);
    result
}

fn episode_out_context(
    connection: &rusqlite::Connection,
    episode_id: &str,
) -> ApiResult<(String, i64)> {
    crate::security::validate_id_component(episode_id)?;
    connection
        .query_row(
            "SELECT project_id, number FROM episodes WHERE id = ?1",
            rusqlite::params![episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| ApiError::not_found(format!("Épisode '{episode_id}' introuvable")))
}

fn output_kind(file_name: &str) -> Option<&'static str> {
    match file_name.rsplit_once('.').map(|(_, extension)| extension) {
        Some("mp4") => Some("video"),
        Some("ass") => Some("subtitles"),
        Some("json") => Some("metadata"),
        Some("wav") => Some("audio"),
        _ => None,
    }
}

fn output_platform(file_name: &str, prefix: &str, kind: &str) -> Option<String> {
    let rest = file_name.strip_prefix(prefix)?;
    match kind {
        "video" | "subtitles" | "audio" => rest
            .rsplit_once('.')
            .map(|(slug, _)| slug.to_string())
            .filter(|slug| slug != "mix"),
        "metadata" => rest
            .strip_suffix(".metadata.json")
            .map(|slug| slug.to_string()),
        _ => None,
    }
}

/// List rendered files for an episode (`out/<NN>-*`).
pub fn list_render_outputs(
    connection: &rusqlite::Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<Vec<crate::models::RenderOutputFile>> {
    let (project_id, number) = episode_out_context(connection, episode_id)?;
    let prefix = format!("{number:02}-");
    let out_dir = paths.project_dir(&project_id).join("out");
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&out_dir) {
        for entry in entries.flatten() {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().to_string();
            let Some(kind) = output_kind(&file_name) else {
                continue;
            };
            if !file_name.starts_with(&prefix) {
                continue;
            }
            files.push(crate::models::RenderOutputFile {
                platform_slug: output_platform(&file_name, &prefix, kind),
                relative_path: format!("out/{file_name}"),
                file_name,
                kind: kind.to_string(),
                bytes: metadata.len(),
            });
        }
    }
    files.sort_by(|left, right| left.file_name.cmp(&right.file_name));
    Ok(files)
}

/// Read one rendered file as base64 for a browser download.
pub fn transfer_render_output(
    connection: &rusqlite::Connection,
    paths: &StoragePaths,
    episode_id: &str,
    file_name: &str,
) -> ApiResult<crate::models::FileTransfer> {
    let (project_id, number) = episode_out_context(connection, episode_id)?;
    let trimmed = file_name.trim();
    if !trimmed.starts_with(&format!("{number:02}-"))
        || !trimmed.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
    {
        return Err(ApiError::validation("Nom de fichier de rendu invalide"));
    }
    let path = crate::security::resolve_inside_project(
        paths,
        &project_id,
        &format!("out/{trimmed}"),
        &["out"],
    )?;
    let bytes = crate::security::read_file_limited(&path, MAX_TRANSFER_BYTES as u64)?;
    Ok(crate::models::FileTransfer {
        file_name: trimmed.to_string(),
        data_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        bytes: bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use tempfile::tempdir;

    #[test]
    fn stages_and_discards_uploads_inside_cache_only() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let (path, name, bytes) =
            stage_upload(&paths, "../evil name.zip", &STANDARD.encode(b"zip")).unwrap();
        assert_eq!(name, "evil name.zip");
        assert_eq!(bytes, 3);
        assert!(path.starts_with(uploads_dir(&paths)));
        assert!(discard_upload(&paths, &path.to_string_lossy()).unwrap());
        assert!(!path.exists());
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, b"x").unwrap();
        assert!(discard_upload(&paths, &outside.to_string_lossy()).is_err());
    }

    #[test]
    fn classifies_render_outputs() {
        assert_eq!(output_kind("01-tiktok.mp4"), Some("video"));
        assert_eq!(output_kind("01-tiktok.ass"), Some("subtitles"));
        assert_eq!(output_kind("01-tiktok.metadata.json"), Some("metadata"));
        assert_eq!(output_kind("01-mix.wav"), Some("audio"));
        assert_eq!(output_kind("01-tiktok.txt"), None);
        assert_eq!(
            output_platform("01-tiktok.mp4", "01-", "video"),
            Some("tiktok".to_string())
        );
        assert_eq!(output_platform("01-mix.wav", "01-", "audio"), None);
        assert_eq!(
            output_platform("01-tiktok.metadata.json", "01-", "metadata"),
            Some("tiktok".to_string())
        );
        assert_eq!(output_platform("02-tiktok.mp4", "01-", "video"), None);
    }

    #[test]
    fn rejects_invalid_or_oversized_payloads() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        assert!(stage_upload(&paths, "a.zip", "%%%").is_err());
        assert!(stage_upload(&paths, "  ", &STANDARD.encode(b"x")).is_err());
        assert!(stage_upload(&paths, "a.zip", "").is_err());
        let oversized = "A".repeat(MAX_ENCODED_BYTES + 4);
        let error = stage_upload(&paths, "a.zip", &oversized).unwrap_err();
        assert_eq!(error.code, "VALIDATION_ERROR");
    }
}
