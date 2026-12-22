use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::models::{
    AnimationPreset, PlatformPreset, ProjectAnimation, SceneAnimation, UpdateProjectAnimationInput,
};
use crate::storage::{self, StoragePaths};

pub const MOTION_STYLES: [&str; 7] = [
    "auto",
    "zoom_in",
    "zoom_out",
    "pan_left",
    "pan_right",
    "parallax",
    "static",
];
pub const TRANSITION_STYLES: [&str; 8] = [
    "auto",
    "fade",
    "slideleft",
    "dissolve",
    "circleopen",
    "wipeleft",
    "wiperight",
    "pixelize",
];

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn platform_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PlatformPreset> {
    let safe_zones: String = row.get(9)?;
    let metadata: String = row.get(10)?;
    Ok(PlatformPreset {
        id: row.get(0)?,
        slug: row.get(1)?,
        name: row.get(2)?,
        aspect_ratio: row.get(3)?,
        width: row.get(4)?,
        height: row.get(5)?,
        fps: row.get(6)?,
        min_duration_s: row.get(7)?,
        max_duration_s: row.get(8)?,
        safe_zones: serde_json::from_str(&safe_zones).unwrap_or(Value::Null),
        metadata: serde_json::from_str(&metadata).unwrap_or(Value::Null),
        video_codec: row.get(11)?,
        audio_codec: row.get(12)?,
        audio_sample_rate: row.get(13)?,
        bitrate_kbps: row.get(14)?,
        faststart: row.get::<_, i64>(15)? != 0,
        is_builtin: row.get::<_, i64>(16)? != 0,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
    })
}

const PLATFORM_COLUMNS: &str = "id, slug, name, aspect_ratio, width, height, fps, min_duration_s, max_duration_s, safe_zones_json, metadata_json, video_codec, audio_codec, audio_sample_rate, bitrate_kbps, faststart, is_builtin, created_at, updated_at";

pub fn list_platforms(connection: &Connection) -> ApiResult<Vec<PlatformPreset>> {
    let sql = format!(
        "SELECT {PLATFORM_COLUMNS} FROM platform_presets ORDER BY is_builtin DESC, name ASC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], platform_from_row)?;
    let mut platforms = Vec::new();
    for row in rows {
        platforms.push(row?);
    }
    Ok(platforms)
}

pub fn get_platform(connection: &Connection, id: &str) -> ApiResult<PlatformPreset> {
    let sql = format!("SELECT {PLATFORM_COLUMNS} FROM platform_presets WHERE id = ?1");
    connection
        .query_row(&sql, params![id], platform_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Platform preset '{id}' not found")))
}

fn animation_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AnimationPreset> {
    Ok(AnimationPreset {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        motion_style: row.get(3)?,
        transition_style: row.get(4)?,
        subtitle_template: row.get(5)?,
        overlay_template: row.get(6)?,
        is_builtin: row.get::<_, i64>(7)? != 0,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

const ANIMATION_COLUMNS: &str = "id, name, description, motion_style, transition_style, subtitle_template, overlay_template, is_builtin, created_at, updated_at";

pub fn list_animation_presets(connection: &Connection) -> ApiResult<Vec<AnimationPreset>> {
    let sql = format!(
        "SELECT {ANIMATION_COLUMNS} FROM animation_presets ORDER BY is_builtin DESC, name ASC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], animation_from_row)?;
    let mut presets = Vec::new();
    for row in rows {
        presets.push(row?);
    }
    Ok(presets)
}

pub fn get_animation_preset(connection: &Connection, id: &str) -> ApiResult<AnimationPreset> {
    let sql = format!("SELECT {ANIMATION_COLUMNS} FROM animation_presets WHERE id = ?1");
    connection
        .query_row(&sql, params![id], animation_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Animation preset '{id}' not found")))
}

pub fn get_project_animation(
    connection: &Connection,
    project_id: &str,
) -> ApiResult<ProjectAnimation> {
    let project = storage::get_project(connection, project_id)?;
    let preset = match project.animation_preset_id.as_deref() {
        Some(preset_id) => get_animation_preset(connection, preset_id).ok(),
        None => None,
    };
    let mut statement = connection.prepare(
        "SELECT s.id, s.title, s.motion_style, s.transition_style FROM scenes s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1 ORDER BY e.number ASC, s.position ASC",
    )?;
    let rows = statement.query_map(params![project_id], |row| {
        Ok(SceneAnimation {
            scene_id: row.get(0)?,
            scene_title: row.get(1)?,
            motion_style: row.get(2)?,
            transition_style: row.get(3)?,
        })
    })?;
    let mut scenes = Vec::new();
    for row in rows {
        scenes.push(row?);
    }
    Ok(ProjectAnimation {
        project_id: project_id.to_string(),
        animation_preset_id: project.animation_preset_id,
        preset,
        scenes,
    })
}

pub fn update_project_animation(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    input: UpdateProjectAnimationInput,
) -> ApiResult<ProjectAnimation> {
    let mut project = storage::get_project(connection, project_id)?;
    if let Some(preset_id) = input.animation_preset_id {
        let trimmed = preset_id.trim();
        if trimmed.is_empty() {
            project.animation_preset_id = None;
        } else {
            get_animation_preset(connection, trimmed)?;
            project.animation_preset_id = Some(trimmed.to_string());
        }
    }
    let timestamp = now();
    connection.execute(
        "UPDATE projects SET animation_preset_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![project.animation_preset_id, timestamp, project_id],
    )?;
    if let Some(scenes) = input.scenes {
        for scene in scenes {
            let belongs: Option<String> = connection
                .query_row(
                    "SELECT s.id FROM scenes s JOIN episodes e ON s.episode_id = e.id WHERE s.id = ?1 AND e.project_id = ?2",
                    params![scene.scene_id, project_id],
                    |row| row.get(0),
                )
                .optional()?;
            if belongs.is_none() {
                return Err(ApiError::validation(format!(
                    "La scène '{}' n'appartient pas au projet",
                    scene.scene_id
                )));
            }
            if let Some(motion) = scene.motion_style {
                let motion = motion.trim().to_lowercase();
                if !MOTION_STYLES.contains(&motion.as_str()) {
                    return Err(ApiError::validation(format!(
                        "Style de mouvement inconnu '{motion}'"
                    )));
                }
                connection.execute(
                    "UPDATE scenes SET motion_style = ?1, updated_at = ?2 WHERE id = ?3",
                    params![motion, timestamp, scene.scene_id],
                )?;
            }
            if let Some(transition) = scene.transition_style {
                let transition = transition.trim().to_lowercase();
                if !TRANSITION_STYLES.contains(&transition.as_str()) {
                    return Err(ApiError::validation(format!(
                        "Transition inconnue '{transition}'"
                    )));
                }
                connection.execute(
                    "UPDATE scenes SET transition_style = ?1, updated_at = ?2 WHERE id = ?3",
                    params![transition, timestamp, scene.scene_id],
                )?;
            }
        }
    }
    storage::sync_project_manifest(connection, paths, project_id)?;
    get_project_animation(connection, project_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use tempfile::tempdir;

    #[test]
    fn seeds_platforms_and_animation_presets_and_updates_scene_overrides() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let platforms = list_platforms(&connection).unwrap();
        assert_eq!(platforms.len(), 4);
        for slug in [
            "tiktok",
            "youtube-shorts",
            "instagram-reels",
            "facebook-reels",
        ] {
            let platform = platforms
                .iter()
                .find(|platform| platform.slug == slug)
                .unwrap_or_else(|| panic!("preset {slug} manquant"));
            assert_eq!(platform.aspect_ratio, "9:16");
            assert_eq!(
                (platform.width, platform.height, platform.fps),
                (1080, 1920, 30)
            );
            assert_eq!(platform.video_codec, "libx264");
            assert_eq!(platform.audio_codec, "aac");
            assert_eq!(platform.audio_sample_rate, 48000);
            assert_eq!(platform.bitrate_kbps, 8000);
            assert!((30..=90).contains(&platform.min_duration_s));
            assert_eq!((platform.min_duration_s, platform.max_duration_s), (30, 90));
            assert!(platform.faststart);
            let safe = &platform.safe_zones;
            assert!(safe["subtitles"]["marginV"].as_i64().unwrap_or(0) > 0);
            for edge in ["top", "bottom", "left", "right"] {
                assert!(safe["ui"][edge].as_i64().unwrap_or(0) > 0);
            }
            assert!(platform.metadata["hashtags"].is_array());
        }

        let presets = list_animation_presets(&connection).unwrap();
        assert!(presets.len() >= 3);
        assert!(presets
            .iter()
            .any(|preset| preset.subtitle_template == "kinetic"));

        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Animation".into(),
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
                "INSERT INTO scenes (id, episode_id, position, title, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        let animation = update_project_animation(
            &connection,
            &paths,
            &project.id,
            UpdateProjectAnimationInput {
                animation_preset_id: Some("anim-documentary".into()),
                scenes: Some(vec![crate::models::UpdateSceneAnimationInput {
                    scene_id: "sc-1".into(),
                    motion_style: Some("pan_right".into()),
                    transition_style: Some("wipeleft".into()),
                }]),
            },
        )
        .unwrap();
        assert_eq!(
            animation.animation_preset_id.as_deref(),
            Some("anim-documentary")
        );
        assert_eq!(animation.scenes[0].motion_style, "pan_right");
        assert_eq!(animation.scenes[0].transition_style, "wipeleft");
        let invalid = update_project_animation(
            &connection,
            &paths,
            &project.id,
            UpdateProjectAnimationInput {
                animation_preset_id: Some("missing".into()),
                scenes: None,
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "NOT_FOUND");
    }
}
