use std::process::Command;

use base64::Engine;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::binaries::{self, BinaryKind};
use crate::error::{ApiError, ApiResult};
use crate::models::{ContactSheetCell, ContactSheetResult, StoryboardResult, UpdateReviewInput};
use crate::storage::{self, StoragePaths};
use crate::storyboard;

const ALLOWED_STATUSES: [&str; 3] = ["pending", "approved", "rejected"];
const ALLOWED_FLAGS: [&str; 4] = ["off_topic", "duplicate", "watermark", "low_quality"];

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub fn update_shot_review(
    connection: &Connection,
    paths: &StoragePaths,
    shot_id: &str,
    input: UpdateReviewInput,
) -> ApiResult<StoryboardResult> {
    let current: Option<(String, String, String)> = connection
        .query_row(
            "SELECT s.episode_id, s.review_status, s.review_flags_json FROM storyboard_shots s WHERE s.id = ?1",
            params![shot_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((episode_id, current_status, current_flags_json)) = current else {
        return Err(ApiError::not_found(format!("Shot '{shot_id}' not found")));
    };
    let status = input
        .status
        .map(|value| value.trim().to_lowercase())
        .unwrap_or(current_status);
    if !ALLOWED_STATUSES.contains(&status.as_str()) {
        return Err(ApiError::validation(
            "Statut de revue invalide (pending, approved ou rejected)",
        ));
    }
    let flags: Vec<String> = match input.flags {
        Some(flags) => {
            let mut cleaned = Vec::new();
            for flag in flags {
                let flag = flag.trim().to_lowercase();
                if !ALLOWED_FLAGS.contains(&flag.as_str()) {
                    return Err(ApiError::validation(format!(
                        "Marqueur de revue inconnu '{flag}' (attendu: {})",
                        ALLOWED_FLAGS.join(", ")
                    )));
                }
                if !cleaned.contains(&flag) {
                    cleaned.push(flag);
                }
            }
            cleaned
        }
        None => serde_json::from_str(&current_flags_json).unwrap_or_default(),
    };
    let project_id: String = connection.query_row(
        "SELECT e.project_id FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE s.id = ?1",
        params![shot_id],
        |row| row.get(0),
    )?;
    connection.execute(
        "UPDATE storyboard_shots SET review_status = ?1, review_flags_json = ?2, updated_at = ?3 WHERE id = ?4",
        params![
            status,
            serde_json::to_string(&flags)?,
            now(),
            shot_id
        ],
    )?;
    storage::sync_project_manifest(connection, paths, &project_id)?;
    storyboard::get_storyboard(connection, &episode_id)
}

pub fn generate_contact_sheet(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<ContactSheetResult> {
    let (project_id, episode_number): (String, i64) = connection
        .query_row(
            "SELECT project_id, number FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))?;
    let storyboard = storyboard::get_storyboard(connection, episode_id)?;
    if storyboard.shots.is_empty() {
        return Err(ApiError::validation(
            "Aucun plan storyboard : générez le storyboard et ses images d'abord",
        ));
    }
    let project_dir = paths.project_dir(&project_id);
    let mut available = Vec::new();
    let mut missing_positions = Vec::new();
    for shot in &storyboard.shots {
        let file_exists = shot
            .image_path
            .as_deref()
            .map(|relative| project_dir.join(relative).is_file())
            .unwrap_or(false);
        if file_exists {
            available.push(shot.clone());
        } else {
            missing_positions.push(shot.position);
        }
    }
    if available.is_empty() {
        return Err(ApiError::validation(
            "Aucune image disponible pour la planche contact",
        ));
    }
    let count = available.len();
    let columns = count.min(4);
    let rows = count.div_ceil(columns);
    let cell_width: i64 = 216;
    let cell_height: i64 = 384;
    let width = columns as i64 * cell_width;
    let height = rows as i64 * cell_height;

    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    let out_dir = project_dir.join("out");
    std::fs::create_dir_all(&out_dir)?;
    let relative_path = format!("out/{episode_number:02}-contact-sheet.png");
    let output_path = project_dir.join(&relative_path);

    let mut args: Vec<String> = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
    ];
    for shot in &available {
        let path = project_dir.join(shot.image_path.as_ref().unwrap());
        args.push("-i".to_string());
        args.push(path.to_string_lossy().to_string());
    }
    let mut filters = Vec::new();
    for index in 0..count {
        filters.push(format!(
            "[{index}:v]scale={cell_width}:{cell_height}:force_original_aspect_ratio=decrease,pad={cell_width}:{cell_height}:(ow-iw)/2:(oh-ih)/2:color=black,format=rgb24[v{index}]"
        ));
    }
    if count == 1 {
        filters.push("[v0]null[out]".to_string());
    } else {
        let layout: String = (0..count)
            .map(|index| {
                let column = index % columns;
                let row = index / columns;
                format!(
                    "{}_{}",
                    column as i64 * cell_width,
                    row as i64 * cell_height
                )
            })
            .collect::<Vec<_>>()
            .join("|");
        let inputs: String = (0..count).map(|index| format!("[v{index}]")).collect();
        filters.push(format!(
            "{inputs}xstack=inputs={count}:layout={layout}:fill=black[out]"
        ));
    }
    args.push("-filter_complex".to_string());
    args.push(filters.join(";"));
    args.push("-map".to_string());
    args.push("[out]".to_string());
    args.push("-frames:v".to_string());
    args.push("1".to_string());
    args.push(output_path.to_string_lossy().to_string());
    let output = Command::new(&ffmpeg)
        .args(&args)
        .output()
        .map_err(|error| ApiError::new("FFMPEG_ERROR", format!("planche contact: {error}")))?;
    if !output.status.success() {
        return Err(ApiError::new(
            "FFMPEG_ERROR",
            format!(
                "Planche contact échouée: {}",
                String::from_utf8_lossy(&output.stderr)
                    .chars()
                    .take(500)
                    .collect::<String>()
            ),
        ));
    }
    let bytes = std::fs::read(&output_path)?;
    if bytes.len() > 30 * 1024 * 1024 {
        return Err(ApiError::validation("Planche contact trop volumineuse"));
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);

    let cells: Vec<ContactSheetCell> = available
        .iter()
        .enumerate()
        .map(|(index, shot)| {
            let column = index % columns;
            let row = index / columns;
            ContactSheetCell {
                shot_id: shot.id.clone(),
                position: shot.position,
                row,
                column,
                x: column as i64 * cell_width,
                y: row as i64 * cell_height,
                width: cell_width,
                height: cell_height,
                image_asset_id: shot.image_asset_id.clone(),
                image_path: shot.image_path.clone(),
                scene_title: shot.scene_title.clone(),
                review_status: shot.review_status.clone(),
                review_flags: shot.review_flags.clone(),
            }
        })
        .collect();

    Ok(ContactSheetResult {
        episode_id: episode_id.to_string(),
        episode_number,
        path: output_path.to_string_lossy().to_string(),
        relative_path,
        width,
        height,
        columns,
        rows,
        cell_width,
        cell_height,
        cells,
        missing_positions,
        data_url: format!("data:image/png;base64,{encoded}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use std::path::Path;
    use std::process::Command;
    use tempfile::tempdir;

    fn setup_episode() -> (tempfile::TempDir, Connection, StoragePaths, String) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Revue".into(),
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
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène', 'Awa marche.', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 'sc-1', 1, 'Awa marche.', 14400, ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        storyboard::generate_storyboard(&connection, &paths, "ep-1").unwrap();
        (dir, connection, paths, project.id)
    }

    #[test]
    fn marks_review_status_and_flags() {
        let (_dir, connection, paths, _project_id) = setup_episode();
        let result: StoryboardResult = storyboard::get_storyboard(&connection, "ep-1").unwrap();
        let shot_id = result.shots[0].id.clone();
        let updated = update_shot_review(
            &connection,
            &paths,
            &shot_id,
            UpdateReviewInput {
                status: Some("rejected".into()),
                flags: Some(vec!["off_topic".into(), "watermark".into()]),
            },
        )
        .unwrap();
        assert_eq!(updated.shots[0].review_status, "rejected");
        assert_eq!(
            updated.shots[0].review_flags,
            vec!["off_topic".to_string(), "watermark".to_string()]
        );
        let cleared = update_shot_review(
            &connection,
            &paths,
            &shot_id,
            UpdateReviewInput {
                status: Some("approved".into()),
                flags: Some(vec![]),
            },
        )
        .unwrap();
        assert_eq!(cleared.shots[0].review_status, "approved");
        assert!(cleared.shots[0].review_flags.is_empty());
        let invalid = update_shot_review(
            &connection,
            &paths,
            &shot_id,
            UpdateReviewInput {
                status: Some("nope".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "VALIDATION_ERROR");
    }

    #[test]
    fn generates_contact_sheet_png_with_cell_mapping() {
        let (_dir, connection, paths, project_id) = setup_episode();
        let ffmpeg = match binaries::tool_path(&connection, BinaryKind::Ffmpeg) {
            Ok(path) if path.is_file() => path,
            _ => {
                eprintln!("ffmpeg indisponible, test planche contact ignoré");
                return;
            }
        };
        let result = storyboard::get_storyboard(&connection, "ep-1").unwrap();
        let project_dir = paths.project_dir(&project_id);
        let timestamp = now();
        for (index, shot) in result.shots.iter().enumerate() {
            let relative = format!("media/img/01-{:02}.png", shot.position);
            let path = project_dir.join(&relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let status = Command::new(&ffmpeg)
                .args([
                    "-y",
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=blue:s=100x200:d=1",
                    "-frames:v",
                    "1",
                    path.to_str().unwrap(),
                ])
                .status()
                .unwrap();
            assert!(status.success());
            let asset_id = format!("asset-{}", index);
            connection
                .execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, created_at, updated_at) VALUES (?1, ?2, 'ep-1', 'image', ?3, 'image/png', ?4, ?4)",
                    params![asset_id, project_id, relative, timestamp],
                )
                .unwrap();
            connection
                .execute(
                    "UPDATE storyboard_shots SET image_asset_id = ?1, image_generated_prompt_hash = prompt_hash WHERE id = ?2",
                    params![asset_id, shot.id],
                )
                .unwrap();
        }
        let sheet = generate_contact_sheet(&connection, &paths, "ep-1").unwrap();
        assert_eq!(sheet.columns, 4);
        assert_eq!(sheet.rows, 1);
        assert_eq!(sheet.width, 4 * 216);
        assert_eq!(sheet.height, 384);
        assert_eq!(sheet.cells.len(), 4);
        assert!(sheet.cells[1].column == 1 && sheet.cells[1].row == 0);
        assert!(sheet.data_url.starts_with("data:image/png;base64,"));
        assert!(Path::new(&sheet.path).is_file());
    }
}
