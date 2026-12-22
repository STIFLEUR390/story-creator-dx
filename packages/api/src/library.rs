use base64::Engine;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::models::{ImportMediaInput, MediaAsset, MediaPreview, StoryboardResult};
use crate::storage::{self, StoragePaths};
use crate::{binaries, storyboard};

fn now() -> String {
    Utc::now().to_rfc3339()
}

const ASSET_COLUMNS: &str = "id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, width, height, hash, metadata_json, is_favorite, created_at, updated_at";

fn asset_from_row(
    row: &rusqlite::Row<'_>,
    project_dir: &std::path::Path,
) -> rusqlite::Result<MediaAsset> {
    let relative_path: String = row.get(4)?;
    let metadata_json: String = row.get(11)?;
    let path = project_dir.join(&relative_path);
    Ok(MediaAsset {
        id: row.get(0)?,
        project_id: row.get(1)?,
        episode_id: row.get(2)?,
        kind: row.get(3)?,
        path: path.to_string_lossy().to_string(),
        relative_path,
        mime_type: row.get(5)?,
        bytes: row.get(6)?,
        duration_ms: row.get(7)?,
        width: row.get(8)?,
        height: row.get(9)?,
        hash: row.get(10)?,
        metadata: serde_json::from_str(&metadata_json).unwrap_or(Value::Null),
        favorite: row.get::<_, i64>(12)? != 0,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
    })
}

pub fn get_asset(connection: &Connection, paths: &StoragePaths, id: &str) -> ApiResult<MediaAsset> {
    let asset: Option<(String, String)> = connection
        .query_row(
            "SELECT project_id, relative_path FROM assets WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((project_id, _)) = asset else {
        return Err(ApiError::not_found(format!("Asset '{id}' not found")));
    };
    let sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE id = ?1");
    let project_dir = paths.project_dir(&project_id);
    connection
        .query_row(&sql, params![id], |row| asset_from_row(row, &project_dir))
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Asset '{id}' not found")))
}

pub fn list_media(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    kind: Option<&str>,
    favorites_only: bool,
) -> ApiResult<Vec<MediaAsset>> {
    storage::get_project(connection, project_id)?;
    let project_dir = paths.project_dir(project_id);
    let mut assets = Vec::new();
    let mut sql = format!("SELECT {ASSET_COLUMNS} FROM assets WHERE project_id = ?1");
    if kind.is_some() {
        sql.push_str(" AND kind = ?2");
    }
    if favorites_only {
        sql.push_str(" AND is_favorite = 1");
    }
    sql.push_str(" ORDER BY created_at DESC, id ASC");
    let mut statement = connection.prepare(&sql)?;
    let map_row = |row: &rusqlite::Row<'_>| asset_from_row(row, &project_dir);
    if let Some(kind) = kind {
        let rows = statement.query_map(params![project_id, kind], map_row)?;
        for row in rows {
            assets.push(row?);
        }
    } else {
        let rows = statement.query_map(params![project_id], map_row)?;
        for row in rows {
            assets.push(row?);
        }
    }
    Ok(assets)
}

fn detect_media_type(bytes: &[u8], extension: &str) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(("image", "image/png"));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(("image", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("image", "image/webp"));
    }
    if bytes.starts_with(b"GIF8") {
        return Some(("image", "image/gif"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return Some(("audio", "audio/wav"));
    }
    if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        return Some(("audio", "audio/mpeg"));
    }
    if bytes.starts_with(b"OggS") {
        return Some(("audio", "audio/ogg"));
    }
    if bytes.starts_with(b"fLaC") {
        return Some(("audio", "audio/flac"));
    }
    match extension {
        "png" => Some(("image", "image/png")),
        "jpg" | "jpeg" => Some(("image", "image/jpeg")),
        "webp" => Some(("image", "image/webp")),
        "gif" => Some(("image", "image/gif")),
        "wav" => Some(("audio", "audio/wav")),
        "mp3" => Some(("audio", "audio/mpeg")),
        "ogg" => Some(("audio", "audio/ogg")),
        "flac" => Some(("audio", "audio/flac")),
        "m4a" | "aac" => Some(("audio", "audio/mp4")),
        _ => None,
    }
}

fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "audio/wav" => "wav",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/flac" => "flac",
        "audio/mp4" => "m4a",
        _ => "bin",
    }
}

pub fn import_media_file(
    connection: &Connection,
    paths: &StoragePaths,
    input: ImportMediaInput,
) -> ApiResult<MediaAsset> {
    storage::get_project(connection, &input.project_id)?;
    if let Some(episode_id) = input.episode_id.as_deref() {
        if !episode_id.trim().is_empty() {
            let belongs: Option<String> = connection
                .query_row(
                    "SELECT id FROM episodes WHERE id = ?1 AND project_id = ?2",
                    params![episode_id, input.project_id],
                    |row| row.get(0),
                )
                .optional()?;
            if belongs.is_none() {
                return Err(ApiError::validation(format!(
                    "L'épisode '{episode_id}' n'appartient pas au projet '{}'",
                    input.project_id
                )));
            }
        }
    }
    let source_path = input.source_path.trim();
    if source_path.is_empty() {
        return Err(ApiError::validation("Le chemin du fichier source est vide"));
    }
    let source = std::path::Path::new(source_path);
    if !source.is_file() {
        return Err(ApiError::validation(format!(
            "Fichier source introuvable: {source_path}"
        )));
    }
    let max_size = 200 * 1024 * 1024;
    let bytes = crate::security::read_file_limited(source, max_size as u64).map_err(|error| {
        if error.message.contains("volumineux") {
            ApiError::validation("Fichier trop volumineux (> 200 Mo)")
        } else {
            error
        }
    })?;
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let Some((detected_kind, mime)) = detect_media_type(&bytes, &extension) else {
        return Err(ApiError::validation(
            "Type de média non supporté (images PNG/JPEG/WebP/GIF, audio WAV/MP3/OGG/FLAC/M4A)",
        ));
    };
    let requested_kind = input
        .kind
        .as_deref()
        .map(|value| if value == "music" { "audio" } else { value });
    if let Some(kind) = requested_kind {
        if !matches!(kind, "image" | "audio") {
            return Err(ApiError::validation(
                "Type de média demandé invalide (image ou audio)",
            ));
        }
        if kind != detected_kind {
            return Err(ApiError::validation(format!(
                "Le fichier détecté est de type {detected_kind}, pas {kind}"
            )));
        }
    }
    let limit = if detected_kind == "image" {
        25 * 1024 * 1024
    } else {
        max_size
    };
    if bytes.len() as i64 > limit {
        return Err(ApiError::validation("Fichier trop volumineux pour ce type"));
    }
    let ext = extension_for_mime(mime);
    let id = Uuid::new_v4().to_string();
    let subdir = if detected_kind == "image" {
        "media/img/library"
    } else {
        "media/audio/library"
    };
    let relative_path = format!("{subdir}/{id}.{ext}");
    let project_dir = paths.project_dir(&input.project_id);
    let target = project_dir.join(&relative_path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = target.with_extension(format!("{ext}.tmp"));
    std::fs::write(&temp, &bytes)?;
    std::fs::rename(&temp, &target)?;

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash = format!("{:x}", hasher.finalize());
    let (width, height, duration_ms) = if detected_kind == "image" {
        let dims = binaries::probe_image_dimensions(connection, &target).ok();
        (dims.map(|value| value.0), dims.map(|value| value.1), None)
    } else {
        let duration = binaries::probe_audio_duration_ms(connection, &target, ext).ok();
        (None, None, duration)
    };
    let timestamp = now();
    let episode_id = input
        .episode_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    connection.execute(
        "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, width, height, hash, metadata_json, is_favorite, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0, ?13, ?13)",
        params![
            id,
            input.project_id,
            episode_id,
            detected_kind,
            relative_path,
            mime,
            bytes.len() as i64,
            duration_ms,
            width,
            height,
            hash,
            json!({"imported": true}).to_string(),
            timestamp
        ],
    )?;
    storage::sync_project_manifest(connection, paths, &input.project_id)?;
    get_asset(connection, paths, &id)
}

pub fn delete_media(
    connection: &Connection,
    paths: &StoragePaths,
    asset_id: &str,
) -> ApiResult<()> {
    let asset = get_asset(connection, paths, asset_id)?;
    let line_refs: i64 = connection.query_row(
        "SELECT count(*) FROM lines WHERE audio_asset_id = ?1",
        params![asset_id],
        |row| row.get(0),
    )?;
    let shot_refs: i64 = connection.query_row(
        "SELECT count(*) FROM storyboard_shots WHERE image_asset_id = ?1",
        params![asset_id],
        |row| row.get(0),
    )?;
    let soundtrack_refs: i64 = connection.query_row(
        "SELECT count(*) FROM soundtracks WHERE asset_id = ?1",
        params![asset_id],
        |row| row.get(0),
    )?;
    if line_refs + shot_refs + soundtrack_refs > 0 {
        return Err(ApiError::conflict(format!(
            "Ce média est utilisé par {line_refs} ligne(s), {shot_refs} plan(s) et {soundtrack_refs} bande(s) son : remplacez-le ou retirez-le avant suppression"
        )));
    }
    let target = crate::security::resolve_inside_project(
        paths,
        &asset.project_id,
        &asset.relative_path,
        &["media"],
    )?;
    connection.execute("DELETE FROM assets WHERE id = ?1", params![asset_id])?;
    if target.is_file() {
        std::fs::remove_file(&target)?;
    }
    storage::sync_project_manifest(connection, paths, &asset.project_id)?;
    Ok(())
}

pub fn set_favorite(
    connection: &Connection,
    paths: &StoragePaths,
    asset_id: &str,
    favorite: bool,
) -> ApiResult<MediaAsset> {
    let asset = get_asset(connection, paths, asset_id)?;
    connection.execute(
        "UPDATE assets SET is_favorite = ?1, updated_at = ?2 WHERE id = ?3",
        params![i64::from(favorite), now(), asset_id],
    )?;
    storage::sync_project_manifest(connection, paths, &asset.project_id)?;
    get_asset(connection, paths, asset_id)
}

pub fn replace_shot_image(
    connection: &Connection,
    paths: &StoragePaths,
    shot_id: &str,
    asset_id: &str,
) -> ApiResult<StoryboardResult> {
    let asset = get_asset(connection, paths, asset_id)?;
    if asset.kind != "image" {
        return Err(ApiError::validation(
            "Le média sélectionné n'est pas une image",
        ));
    }
    let shot_info: Option<(String, String)> = connection
        .query_row(
            "SELECT episode_id, project_id FROM (SELECT s.episode_id, e.project_id FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE s.id = ?1)",
            params![shot_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((episode_id, project_id)) = shot_info else {
        return Err(ApiError::not_found(format!("Shot '{shot_id}' not found")));
    };
    if project_id != asset.project_id {
        return Err(ApiError::validation(
            "Le média n'appartient pas au projet du plan",
        ));
    }
    connection.execute(
        "UPDATE storyboard_shots SET image_asset_id = ?1, image_generated_prompt_hash = prompt_hash, review_status = 'pending', review_flags_json = '[]', updated_at = ?2 WHERE id = ?3",
        params![asset_id, now(), shot_id],
    )?;
    storage::sync_project_manifest(connection, paths, &project_id)?;
    storyboard::get_storyboard(connection, &episode_id)
}

pub fn replace_scene_image(
    connection: &Connection,
    paths: &StoragePaths,
    scene_id: &str,
    asset_id: &str,
) -> ApiResult<StoryboardResult> {
    let shot_id: Option<String> = connection
        .query_row(
            "SELECT id FROM storyboard_shots WHERE scene_id = ?1 ORDER BY position ASC LIMIT 1",
            params![scene_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(shot_id) = shot_id else {
        return Err(ApiError::validation(
            "Aucun plan storyboard pour cette scène : générez le storyboard d'abord",
        ));
    };
    replace_shot_image(connection, paths, &shot_id, asset_id)
}

pub fn get_preview(
    connection: &Connection,
    paths: &StoragePaths,
    asset_id: &str,
) -> ApiResult<MediaPreview> {
    let asset = get_asset(connection, paths, asset_id)?;
    let path = crate::security::resolve_inside_project(
        paths,
        &asset.project_id,
        &asset.relative_path,
        &["media"],
    )?;
    if !path.is_file() {
        return Err(ApiError::not_found(
            "Fichier média introuvable sur le disque",
        ));
    }
    let bytes = crate::security::read_file_limited(&path, 25 * 1024 * 1024).map_err(|error| {
        if error.message.contains("volumineux") {
            ApiError::validation("Média trop volumineux pour l'aperçu")
        } else {
            error
        }
    })?;
    let mime = match asset.mime_type.as_deref() {
        Some(mime)
            if matches!(
                mime,
                "image/png"
                    | "image/jpeg"
                    | "image/webp"
                    | "image/gif"
                    | "audio/wav"
                    | "audio/mpeg"
                    | "audio/ogg"
                    | "audio/flac"
                    | "audio/mp4"
            ) =>
        {
            mime.to_string()
        }
        _ => {
            return Err(ApiError::validation(
                "Type MIME de média non autorisé pour l'aperçu",
            ));
        }
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(MediaPreview {
        asset_id: asset.id,
        mime_type: mime.clone(),
        data_url: format!("data:{mime};base64,{encoded}"),
        bytes: bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::{create_project, StoragePaths};
    use tempfile::tempdir;

    const PNG_BYTES: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 0];

    fn wav_bytes() -> Vec<u8> {
        let mut bytes = b"RIFF".to_vec();
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&[16; 4]);
        bytes
    }

    fn setup() -> (tempfile::TempDir, Connection, StoragePaths, String) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Médias".into(),
                ..Default::default()
            },
        )
        .unwrap();
        (dir, connection, paths, project.id)
    }

    #[test]
    fn imports_lists_favorites_previews_and_deletes_media_without_ai() {
        let (dir, connection, paths, project_id) = setup();
        let image_source = dir.path().join("photo.png");
        std::fs::write(&image_source, PNG_BYTES).unwrap();
        let audio_source = dir.path().join("music.wav");
        std::fs::write(&audio_source, wav_bytes()).unwrap();

        let image = import_media_file(
            &connection,
            &paths,
            ImportMediaInput {
                project_id: project_id.clone(),
                source_path: image_source.to_string_lossy().to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(image.kind, "image");
        assert_eq!(image.mime_type.as_deref(), Some("image/png"));
        assert!(image.relative_path.starts_with("media/img/library/"));
        assert!(std::path::Path::new(&image.path).is_file());

        let audio = import_media_file(
            &connection,
            &paths,
            ImportMediaInput {
                project_id: project_id.clone(),
                source_path: audio_source.to_string_lossy().to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(audio.kind, "audio");
        assert_eq!(audio.mime_type.as_deref(), Some("audio/wav"));

        let images = list_media(&connection, &paths, &project_id, Some("image"), false).unwrap();
        assert_eq!(images.len(), 1);
        let favorite = set_favorite(&connection, &paths, &image.id, true).unwrap();
        assert!(favorite.favorite);
        assert_eq!(
            list_media(&connection, &paths, &project_id, None, true)
                .unwrap()
                .len(),
            1
        );
        let preview = get_preview(&connection, &paths, &image.id).unwrap();
        assert!(preview.data_url.starts_with("data:image/png;base64,"));

        delete_media(&connection, &paths, &audio.id).unwrap();
        assert!(!std::path::Path::new(&audio.path).exists());
        assert_eq!(
            get_asset(&connection, &paths, &audio.id).unwrap_err().code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn safe_delete_refuses_referenced_asset_and_replaces_shot_image() {
        let (dir, connection, paths, project_id) = setup();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode', ?2, ?2)",
                params![project_id, timestamp],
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
                "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 'sc-1', 1, 'Awa marche.', 3600, ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        let storyboard = storyboard::generate_storyboard(&connection, &paths, "ep-1").unwrap();
        let shot = &storyboard.shots[0];

        let source = dir.path().join("custom.png");
        std::fs::write(&source, PNG_BYTES).unwrap();
        let asset = import_media_file(
            &connection,
            &paths,
            ImportMediaInput {
                project_id: project_id.clone(),
                source_path: source.to_string_lossy().to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        let updated = replace_shot_image(&connection, &paths, &shot.id, &asset.id).unwrap();
        assert_eq!(
            updated.shots[0].image_asset_id.as_deref(),
            Some(asset.id.as_str())
        );
        assert!(!updated.shots[0].needs_regeneration);
        let blocked = delete_media(&connection, &paths, &asset.id).unwrap_err();
        assert_eq!(blocked.code, "CONFLICT");
    }
}
