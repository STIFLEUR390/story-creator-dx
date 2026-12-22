use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{ApiError, ApiResult};
use crate::models::{
    CleanupReport, CreateProjectInput, Project, ProjectOverview, UpdateProjectInput,
};

const MANIFEST_FORMAT: &str = "story-creator-project";
const MANIFEST_VERSION: u32 = 1;
const MAX_NAME_LENGTH: usize = 200;
const MAX_MANIFEST_BYTES: u64 = 5 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 10_000;
const MAX_ARCHIVE_ENTRY_BYTES: u64 = 200 * 1024 * 1024;
const MAX_ARCHIVE_TOTAL_BYTES: u64 = 500 * 1024 * 1024;
const MOTION_STYLES: [&str; 7] = [
    "auto",
    "zoom_in",
    "zoom_out",
    "pan_left",
    "pan_right",
    "parallax",
    "static",
];
const TRANSITION_STYLES: [&str; 8] = [
    "auto",
    "fade",
    "slideleft",
    "dissolve",
    "circleopen",
    "wipeleft",
    "wiperight",
    "pixelize",
];

#[derive(Debug, Clone)]
pub struct StoragePaths {
    pub app_data_dir: PathBuf,
    pub db_path: PathBuf,
    pub projects_dir: PathBuf,
}

impl StoragePaths {
    pub fn new(app_data_dir: PathBuf) -> Self {
        Self {
            db_path: app_data_dir.join("story-creator.db"),
            projects_dir: app_data_dir.join("projects"),
            app_data_dir,
        }
    }

    pub fn project_dir(&self, project_id: &str) -> PathBuf {
        self.projects_dir.join(project_id)
    }

    pub fn cache_dir(&self, project_id: Option<&str>, subdir: &str) -> PathBuf {
        match project_id {
            Some(project_id) => self.project_dir(project_id).join("cache").join(subdir),
            None => self.app_data_dir.join("cache").join(subdir),
        }
    }

    #[allow(dead_code)]
    pub fn cache_relative_path(
        &self,
        project_id: Option<&str>,
        subdir: &str,
        file_name: &str,
    ) -> Option<String> {
        project_id.map(|_| format!("cache/{subdir}/{file_name}"))
    }
}

#[allow(dead_code)]
pub fn sync_project_manifest(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
) -> ApiResult<()> {
    let project = get_project(connection, project_id)?;
    write_manifest(connection, paths, &project)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectData {
    pub voice_profiles: Vec<serde_json::Value>,
    pub episodes: Vec<serde_json::Value>,
    pub locations: Vec<serde_json::Value>,
    pub characters: Vec<serde_json::Value>,
    pub assets: Vec<serde_json::Value>,
    pub scenes: Vec<serde_json::Value>,
    pub lines: Vec<serde_json::Value>,
    pub shots: Vec<serde_json::Value>,
    pub soundtracks: Vec<serde_json::Value>,
    pub pronunciation_rules: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub format: String,
    pub format_version: u32,
    pub project: Project,
    #[serde(default)]
    pub data: ProjectData,
}

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn snake_to_camel(name: &str) -> String {
    let mut result = String::new();
    let mut uppercase_next = false;
    for character in name.chars() {
        if character == '_' {
            uppercase_next = true;
        } else if uppercase_next {
            result.extend(character.to_uppercase());
            uppercase_next = false;
        } else {
            result.push(character);
        }
    }
    result
}

fn query_json_rows(
    connection: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
) -> ApiResult<Vec<serde_json::Value>> {
    use rusqlite::types::ValueRef;
    let mut statement = connection.prepare(sql)?;
    let names: Vec<String> = statement.column_names().map(snake_to_camel).collect();
    let rows = statement.query_map(params, |row| {
        let mut map = serde_json::Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = match row.get_ref(index)? {
                ValueRef::Null => serde_json::Value::Null,
                ValueRef::Integer(number) => serde_json::Value::from(number),
                ValueRef::Real(number) => serde_json::Value::from(number),
                ValueRef::Text(text) => {
                    serde_json::Value::String(String::from_utf8_lossy(text).into_owned())
                }
                ValueRef::Blob(_) => serde_json::Value::Null,
            };
            map.insert(name.clone(), value);
        }
        Ok(serde_json::Value::Object(map))
    })?;
    let mut values = Vec::new();
    for row in rows {
        values.push(row?);
    }
    Ok(values)
}

fn query_project_data(connection: &Connection, project_id: &str) -> ApiResult<ProjectData> {
    Ok(ProjectData {
        voice_profiles: query_json_rows(
            connection,
            "SELECT * FROM voice_profiles WHERE project_id = ?1 ORDER BY created_at",
            &[&project_id],
        )?,
        episodes: query_json_rows(
            connection,
            "SELECT * FROM episodes WHERE project_id = ?1 ORDER BY number",
            &[&project_id],
        )?,
        locations: query_json_rows(
            connection,
            "SELECT * FROM locations WHERE project_id = ?1 ORDER BY created_at",
            &[&project_id],
        )?,
        characters: query_json_rows(
            connection,
            "SELECT * FROM characters WHERE project_id = ?1 ORDER BY created_at",
            &[&project_id],
        )?,
        assets: query_json_rows(
            connection,
            "SELECT * FROM assets WHERE project_id = ?1 ORDER BY created_at",
            &[&project_id],
        )?,
        scenes: query_json_rows(
            connection,
            "SELECT s.* FROM scenes s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1 ORDER BY e.number, s.position",
            &[&project_id],
        )?,
        lines: query_json_rows(
            connection,
            "SELECT l.* FROM lines l JOIN episodes e ON l.episode_id = e.id WHERE e.project_id = ?1 ORDER BY e.number, l.position",
            &[&project_id],
        )?,
        shots: query_json_rows(
            connection,
            "SELECT s.* FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1 ORDER BY e.number, s.position",
            &[&project_id],
        )?,
        soundtracks: query_json_rows(
            connection,
            "SELECT st.* FROM soundtracks st JOIN episodes e ON st.episode_id = e.id WHERE e.project_id = ?1 ORDER BY e.number",
            &[&project_id],
        )?,
        pronunciation_rules: query_json_rows(
            connection,
            "SELECT * FROM pronunciation_rules WHERE project_id = ?1 ORDER BY source COLLATE NOCASE",
            &[&project_id],
        )?,
    })
}

fn json_field<'a>(row: &'a serde_json::Value, key: &str) -> &'a serde_json::Value {
    row.get(key).unwrap_or(&serde_json::Value::Null)
}

fn json_string(row: &serde_json::Value, key: &str) -> String {
    json_field(row, key)
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn json_optional_string(row: &serde_json::Value, key: &str) -> Option<String> {
    json_field(row, key).as_str().map(ToOwned::to_owned)
}

fn json_i64(row: &serde_json::Value, key: &str) -> i64 {
    json_field(row, key).as_i64().unwrap_or(0)
}

fn json_optional_i64(row: &serde_json::Value, key: &str) -> Option<i64> {
    json_field(row, key).as_i64()
}

fn json_f64(row: &serde_json::Value, key: &str, default: f64) -> f64 {
    json_field(row, key).as_f64().unwrap_or(default)
}

fn insert_project_data(
    connection: &Connection,
    project_id: &str,
    data: &ProjectData,
    project_voice_profile_id: Option<&str>,
) -> ApiResult<Option<String>> {
    use rusqlite::params_from_iter;
    use rusqlite::types::Value as SqlValue;

    fn map_id(
        map: &std::collections::HashMap<String, String>,
        old: Option<String>,
    ) -> Option<String> {
        old.and_then(|value| map.get(&value).cloned())
    }

    fn insert_row(
        connection: &Connection,
        table: &str,
        columns: &[&str],
        values: Vec<SqlValue>,
    ) -> ApiResult<()> {
        let placeholders: Vec<String> = (1..=columns.len())
            .map(|index| format!("?{index}"))
            .collect();
        let sql = format!(
            "INSERT INTO {table} ({}) VALUES ({})",
            columns.join(", "),
            placeholders.join(", ")
        );
        connection.execute(&sql, params_from_iter(values.iter()))?;
        Ok(())
    }

    fn to_sql(value: Option<String>) -> SqlValue {
        match value {
            Some(text) => SqlValue::Text(text),
            None => SqlValue::Null,
        }
    }

    let mut voice_profile_ids = std::collections::HashMap::new();
    let mut episode_ids = std::collections::HashMap::new();
    let mut scene_ids = std::collections::HashMap::new();
    let mut character_ids = std::collections::HashMap::new();
    let mut asset_ids = std::collections::HashMap::new();

    for row in &data.voice_profiles {
        voice_profile_ids.insert(json_string(row, "id"), Uuid::new_v4().to_string());
    }
    for row in &data.episodes {
        episode_ids.insert(json_string(row, "id"), Uuid::new_v4().to_string());
    }
    for row in &data.scenes {
        scene_ids.insert(json_string(row, "id"), Uuid::new_v4().to_string());
    }
    for row in &data.characters {
        character_ids.insert(json_string(row, "id"), Uuid::new_v4().to_string());
    }
    for row in &data.assets {
        asset_ids.insert(json_string(row, "id"), Uuid::new_v4().to_string());
    }

    for row in &data.voice_profiles {
        let old_id = json_string(row, "id");
        insert_row(
            connection,
            "voice_profiles",
            &[
                "id",
                "project_id",
                "name",
                "provider_id",
                "model",
                "voice",
                "language",
                "instructions",
                "params_json",
                "created_at",
                "updated_at",
            ],
            vec![
                to_sql(voice_profile_ids.get(&old_id).cloned()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Text(json_string(row, "name")),
                SqlValue::Null,
                to_sql(json_optional_string(row, "model")),
                to_sql(json_optional_string(row, "voice")),
                SqlValue::Text(if json_string(row, "language").is_empty() {
                    "fr".to_string()
                } else {
                    json_string(row, "language")
                }),
                to_sql(json_optional_string(row, "instructions")),
                SqlValue::Text(if json_string(row, "paramsJson").is_empty() {
                    "{}".to_string()
                } else {
                    json_string(row, "paramsJson")
                }),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.episodes {
        let old_id = json_string(row, "id");
        insert_row(
            connection,
            "episodes",
            &[
                "id",
                "project_id",
                "number",
                "title",
                "summary",
                "estimated_duration_ms",
                "created_at",
                "updated_at",
            ],
            vec![
                to_sql(episode_ids.get(&old_id).cloned()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Integer(json_i64(row, "number")),
                SqlValue::Text(json_string(row, "title")),
                to_sql(json_optional_string(row, "summary")),
                match json_optional_i64(row, "estimatedDurationMs") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.locations {
        insert_row(
            connection,
            "locations",
            &[
                "id",
                "project_id",
                "name",
                "description",
                "visual_markers",
                "created_at",
                "updated_at",
            ],
            vec![
                SqlValue::Text(Uuid::new_v4().to_string()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Text(json_string(row, "name")),
                to_sql(json_optional_string(row, "description")),
                to_sql(json_optional_string(row, "visualMarkers")),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.characters {
        let old_id = json_string(row, "id");
        let voice_profile_id = map_id(
            &voice_profile_ids,
            json_optional_string(row, "voiceProfileId"),
        );
        insert_row(
            connection,
            "characters",
            &[
                "id",
                "project_id",
                "name",
                "description",
                "visual_markers",
                "voice_profile_id",
                "created_at",
                "updated_at",
            ],
            vec![
                to_sql(character_ids.get(&old_id).cloned()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Text(json_string(row, "name")),
                to_sql(json_optional_string(row, "description")),
                to_sql(json_optional_string(row, "visualMarkers")),
                to_sql(voice_profile_id),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.assets {
        let old_id = json_string(row, "id");
        let episode_id = map_id(&episode_ids, json_optional_string(row, "episodeId"));
        let relative_path = json_string(row, "relativePath");
        crate::security::validate_relative_path(&relative_path, &["media"])?;
        insert_row(
            connection,
            "assets",
            &[
                "id",
                "project_id",
                "episode_id",
                "kind",
                "relative_path",
                "mime_type",
                "bytes",
                "duration_ms",
                "width",
                "height",
                "hash",
                "metadata_json",
                "is_favorite",
                "created_at",
                "updated_at",
            ],
            vec![
                to_sql(asset_ids.get(&old_id).cloned()),
                SqlValue::Text(project_id.to_string()),
                to_sql(episode_id),
                SqlValue::Text(json_string(row, "kind")),
                SqlValue::Text(relative_path),
                to_sql(json_optional_string(row, "mimeType")),
                match json_optional_i64(row, "bytes") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                match json_optional_i64(row, "durationMs") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                match json_optional_i64(row, "width") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                match json_optional_i64(row, "height") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                to_sql(json_optional_string(row, "hash")),
                SqlValue::Text(if json_string(row, "metadataJson").is_empty() {
                    "{}".to_string()
                } else {
                    json_string(row, "metadataJson")
                }),
                SqlValue::Integer(
                    if json_field(row, "isFavorite").as_i64().unwrap_or(0) != 0 {
                        1
                    } else {
                        0
                    },
                ),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.scenes {
        let old_id = json_string(row, "id");
        let episode_id = map_id(&episode_ids, json_optional_string(row, "episodeId"));
        let motion_style = json_string(row, "motionStyle").trim().to_lowercase();
        let motion_style = if MOTION_STYLES.contains(&motion_style.as_str()) {
            motion_style
        } else {
            "auto".to_string()
        };
        let transition_style = json_string(row, "transitionStyle").trim().to_lowercase();
        let transition_style = if TRANSITION_STYLES.contains(&transition_style.as_str()) {
            transition_style
        } else {
            "auto".to_string()
        };
        insert_row(
            connection,
            "scenes",
            &[
                "id",
                "episode_id",
                "position",
                "title",
                "description",
                "image_prompt",
                "motion_style",
                "transition_style",
                "created_at",
                "updated_at",
            ],
            vec![
                to_sql(scene_ids.get(&old_id).cloned()),
                to_sql(episode_id),
                SqlValue::Integer(json_i64(row, "position")),
                SqlValue::Text(json_string(row, "title")),
                to_sql(json_optional_string(row, "description")),
                to_sql(json_optional_string(row, "imagePrompt")),
                SqlValue::Text(motion_style),
                SqlValue::Text(transition_style),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.lines {
        insert_row(
            connection,
            "lines",
            &[
                "id",
                "episode_id",
                "scene_id",
                "position",
                "text",
                "speaker_character_id",
                "audio_asset_id",
                "duration_ms",
                "created_at",
                "updated_at",
            ],
            vec![
                SqlValue::Text(Uuid::new_v4().to_string()),
                to_sql(map_id(&episode_ids, json_optional_string(row, "episodeId"))),
                to_sql(map_id(&scene_ids, json_optional_string(row, "sceneId"))),
                SqlValue::Integer(json_i64(row, "position")),
                SqlValue::Text(json_string(row, "text")),
                to_sql(map_id(
                    &character_ids,
                    json_optional_string(row, "speakerCharacterId"),
                )),
                to_sql(map_id(
                    &asset_ids,
                    json_optional_string(row, "audioAssetId"),
                )),
                match json_optional_i64(row, "durationMs") {
                    Some(value) => SqlValue::Integer(value),
                    None => SqlValue::Null,
                },
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.shots {
        insert_row(
            connection,
            "storyboard_shots",
            &[
                "id",
                "episode_id",
                "scene_id",
                "position",
                "start_ms",
                "end_ms",
                "duration_ms",
                "description",
                "prompt",
                "prompt_hash",
                "image_asset_id",
                "image_generated_prompt_hash",
                "crop_focus_x",
                "crop_focus_y",
                "review_status",
                "review_flags_json",
                "created_at",
                "updated_at",
            ],
            vec![
                SqlValue::Text(Uuid::new_v4().to_string()),
                to_sql(map_id(&episode_ids, json_optional_string(row, "episodeId"))),
                to_sql(map_id(&scene_ids, json_optional_string(row, "sceneId"))),
                SqlValue::Integer(json_i64(row, "position")),
                SqlValue::Integer(json_i64(row, "startMs")),
                SqlValue::Integer(json_i64(row, "endMs")),
                SqlValue::Integer(json_i64(row, "durationMs")),
                SqlValue::Text(json_string(row, "description")),
                SqlValue::Text(json_string(row, "prompt")),
                SqlValue::Text(json_string(row, "promptHash")),
                to_sql(map_id(
                    &asset_ids,
                    json_optional_string(row, "imageAssetId"),
                )),
                to_sql(json_optional_string(row, "imageGeneratedPromptHash")),
                SqlValue::Real(json_f64(row, "cropFocusX", 0.5)),
                SqlValue::Real(json_f64(row, "cropFocusY", 0.5)),
                SqlValue::Text(if json_string(row, "reviewStatus").is_empty() {
                    "pending".to_string()
                } else {
                    json_string(row, "reviewStatus")
                }),
                SqlValue::Text(
                    serde_json::to_string(json_field(row, "reviewFlags"))
                        .unwrap_or_else(|_| "[]".to_string()),
                ),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.soundtracks {
        insert_row(
            connection,
            "soundtracks",
            &[
                "id",
                "project_id",
                "episode_id",
                "mode",
                "asset_id",
                "loop_music",
                "ducking",
                "voice_volume_db",
                "music_volume_db",
                "fade_in_ms",
                "fade_out_ms",
                "synth_frequency_hz",
                "synth_noise_level",
                "created_at",
                "updated_at",
            ],
            vec![
                SqlValue::Text(Uuid::new_v4().to_string()),
                SqlValue::Text(project_id.to_string()),
                to_sql(map_id(&episode_ids, json_optional_string(row, "episodeId"))),
                SqlValue::Text(if json_string(row, "mode").is_empty() {
                    "none".to_string()
                } else {
                    json_string(row, "mode")
                }),
                to_sql(map_id(&asset_ids, json_optional_string(row, "assetId"))),
                SqlValue::Integer(json_i64(row, "loopMusic")),
                SqlValue::Integer(json_i64(row, "ducking")),
                SqlValue::Real(json_f64(row, "voiceVolumeDb", 0.0)),
                SqlValue::Real(json_f64(row, "musicVolumeDb", -14.0)),
                SqlValue::Integer(json_i64(row, "fadeInMs")),
                SqlValue::Integer(json_i64(row, "fadeOutMs")),
                SqlValue::Integer(json_i64(row, "synthFrequencyHz")),
                SqlValue::Real(json_f64(row, "synthNoiseLevel", 0.08)),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    for row in &data.pronunciation_rules {
        let source = json_string(row, "source");
        let replacement = json_string(row, "replacement");
        if source.trim().is_empty() || replacement.trim().is_empty() {
            continue;
        }
        let mode = json_string(row, "mode");
        let mode = if mode == "ipa" { "ipa" } else { "orthographic" };
        insert_row(
            connection,
            "pronunciation_rules",
            &[
                "id",
                "project_id",
                "source",
                "replacement",
                "mode",
                "created_at",
                "updated_at",
            ],
            vec![
                SqlValue::Text(Uuid::new_v4().to_string()),
                SqlValue::Text(project_id.to_string()),
                SqlValue::Text(source),
                SqlValue::Text(replacement),
                SqlValue::Text(mode.to_string()),
                SqlValue::Text(json_string(row, "createdAt")),
                SqlValue::Text(json_string(row, "updatedAt")),
            ],
        )?;
    }

    Ok(project_voice_profile_id.and_then(|old_id| voice_profile_ids.get(old_id).cloned()))
}

fn project_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        language: row.get(3)?,
        source_text: row.get(4)?,
        style_preset_id: row.get(5)?,
        platform_preset_id: row.get(6)?,
        voice_profile_id: row.get(7)?,
        provider_id: row.get(8)?,
        tone: row.get(9)?,
        era: row.get(10)?,
        palette: row.get(11)?,
        animation_preset_id: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
        is_archived: row.get::<_, i64>(15)? != 0,
    })
}

const PROJECT_COLUMNS: &str = "id, name, description, language, source_text, style_preset_id, platform_preset_id, voice_profile_id, provider_id, tone, era, palette, animation_preset_id, created_at, updated_at, is_archived";

const INSERT_PROJECT_SQL: &str = "INSERT INTO projects (id, name, description, language, source_text, style_preset_id, platform_preset_id, voice_profile_id, provider_id, tone, era, palette, animation_preset_id, created_at, updated_at, is_archived) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)";

fn validate_project_name(name: &str) -> ApiResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation("Project name cannot be empty"));
    }
    if trimmed.chars().count() > MAX_NAME_LENGTH {
        return Err(ApiError::validation(format!(
            "Project name cannot exceed {MAX_NAME_LENGTH} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_language(language: &str) -> ApiResult<String> {
    let trimmed = language.trim();
    if trimmed.is_empty() || trimmed.len() > 16 {
        return Err(ApiError::validation(
            "Language must be a non-empty code (max 16 chars)",
        ));
    }
    Ok(trimmed.to_lowercase())
}

fn validate_project_id(id: &str) -> ApiResult<()> {
    crate::security::validate_id_component(id)
}

pub fn list_projects(connection: &Connection) -> ApiResult<Vec<Project>> {
    let sql = format!(
        "SELECT {PROJECT_COLUMNS} FROM projects ORDER BY is_archived ASC, updated_at DESC, name ASC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], project_from_row)?;
    let mut projects = Vec::new();
    for row in rows {
        projects.push(row?);
    }
    Ok(projects)
}

pub fn get_project(connection: &Connection, id: &str) -> ApiResult<Project> {
    validate_project_id(id)?;
    let sql = format!("SELECT {PROJECT_COLUMNS} FROM projects WHERE id = ?1");
    connection
        .query_row(&sql, params![id], project_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Project '{id}' not found")))
}

pub fn list_projects_overview(connection: &Connection) -> ApiResult<Vec<ProjectOverview>> {
    let projects = list_projects(connection)?;
    let mut overviews = Vec::with_capacity(projects.len());
    for project in projects {
        let episodes_count: i64 = connection.query_row(
            "SELECT count(*) FROM episodes WHERE project_id = ?1",
            params![project.id],
            |row| row.get(0),
        )?;
        let scenes_count: i64 = connection.query_row(
            "SELECT count(*) FROM scenes s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1",
            params![project.id],
            |row| row.get(0),
        )?;
        let lines_count: i64 = connection.query_row(
            "SELECT count(*) FROM lines l JOIN episodes e ON l.episode_id = e.id WHERE e.project_id = ?1",
            params![project.id],
            |row| row.get(0),
        )?;
        let shots_count: i64 = connection.query_row(
            "SELECT count(*) FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1",
            params![project.id],
            |row| row.get(0),
        )?;
        let images_count: i64 = connection.query_row(
            "SELECT count(*) FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1 AND s.image_asset_id IS NOT NULL",
            params![project.id],
            |row| row.get(0),
        )?;
        let render_done: i64 = connection.query_row(
            "SELECT count(*) FROM jobs WHERE project_id = ?1 AND kind = 'render' AND status = 'done'",
            params![project.id],
            |row| row.get(0),
        )?;
        let cover_asset_id: Option<String> = connection
            .query_row(
                "SELECT s.image_asset_id FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id WHERE e.project_id = ?1 AND s.image_asset_id IS NOT NULL ORDER BY e.number ASC, s.position ASC LIMIT 1",
                params![project.id],
                |row| row.get(0),
            )
            .optional()?
            .flatten()
            .or_else(|| {
                connection
                    .query_row(
                        "SELECT id FROM assets WHERE project_id = ?1 AND kind = 'image' ORDER BY is_favorite DESC, created_at DESC LIMIT 1",
                        params![project.id],
                        |row| row.get(0),
                    )
                    .optional()
                    .ok()
                    .flatten()
            });
        let platform_names: Vec<String> =
            if let Some(platform_id) = project.platform_preset_id.as_deref() {
                connection
                    .query_row(
                        "SELECT name FROM platform_presets WHERE id = ?1",
                        params![platform_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()?
                    .into_iter()
                    .collect()
            } else {
                let mut statement = connection.prepare(
                    "SELECT name FROM platform_presets WHERE is_builtin = 1 ORDER BY name ASC",
                )?;
                let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
                let mut names = Vec::new();
                for row in rows {
                    names.push(row?);
                }
                names
            };
        let has_source = project
            .source_text
            .as_deref()
            .map(|text| !text.trim().is_empty())
            .unwrap_or(false);
        let (status_code, status) = if render_done > 0 {
            ("rendered", "Rendu disponible")
        } else if shots_count > 0 && images_count >= shots_count {
            ("ready", "Prêt à rendre")
        } else if shots_count > 0 {
            ("images_missing", "Images manquantes")
        } else if episodes_count > 0 {
            ("storyboard_pending", "Storyboard à générer")
        } else if has_source {
            ("script_pending", "À découper")
        } else {
            ("draft", "Brouillon")
        };
        overviews.push(ProjectOverview {
            project,
            platform_names,
            status: status.to_string(),
            status_code: status_code.to_string(),
            cover_asset_id,
            episodes_count,
            scenes_count,
            lines_count,
            shots_count,
            images_count,
        });
    }
    Ok(overviews)
}

pub fn set_project_archived(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    archived: bool,
) -> ApiResult<Project> {
    let mut project = get_project(connection, id)?;
    project.is_archived = archived;
    project.updated_at = now();
    connection.execute(
        "UPDATE projects SET is_archived = ?1, updated_at = ?2 WHERE id = ?3",
        params![i64::from(archived), project.updated_at, project.id],
    )?;
    write_manifest(connection, paths, &project)?;
    Ok(project)
}

fn write_manifest(
    connection: &Connection,
    paths: &StoragePaths,
    project: &Project,
) -> ApiResult<()> {
    let manifest = ProjectManifest {
        format: MANIFEST_FORMAT.to_string(),
        format_version: MANIFEST_VERSION,
        project: project.clone(),
        data: query_project_data(connection, &project.id)?,
    };
    let project_dir = paths.project_dir(&project.id);
    fs::create_dir_all(&project_dir)?;
    let manifest_path = project_dir.join("manifest.json");
    let temp_path = project_dir.join("manifest.json.tmp");
    let content = serde_json::to_string_pretty(&manifest)?;
    fs::write(&temp_path, content)?;
    fs::rename(temp_path, manifest_path)?;
    Ok(())
}

fn ensure_project_tree(paths: &StoragePaths, project_id: &str) -> ApiResult<()> {
    let project_dir = paths.project_dir(project_id);
    for subdir in ["media/img", "media/audio", "out", "cache"] {
        fs::create_dir_all(project_dir.join(subdir))?;
    }
    Ok(())
}

pub fn create_project(
    connection: &Connection,
    paths: &StoragePaths,
    input: CreateProjectInput,
) -> ApiResult<Project> {
    let name = validate_project_name(&input.name)?;
    let language = validate_language(input.language.as_deref().unwrap_or("fr"))?;
    let timestamp = now();
    let project = Project {
        id: Uuid::new_v4().to_string(),
        name,
        description: input.description,
        language,
        source_text: input.source_text,
        style_preset_id: None,
        platform_preset_id: None,
        voice_profile_id: None,
        provider_id: None,
        tone: None,
        era: None,
        palette: None,
        animation_preset_id: None,
        created_at: timestamp.clone(),
        updated_at: timestamp,
        is_archived: false,
    };

    connection.execute(
        INSERT_PROJECT_SQL,
        params![
            project.id,
            project.name,
            project.description,
            project.language,
            project.source_text,
            project.style_preset_id,
            project.platform_preset_id,
            project.voice_profile_id,
            project.provider_id,
            project.tone,
            project.era,
            project.palette,
            project.animation_preset_id,
            project.created_at,
            project.updated_at,
            i64::from(project.is_archived)
        ],
    )?;

    ensure_project_tree(paths, &project.id)?;
    crate::pronunciation::seed_default_rules(connection, &project.id)?;
    write_manifest(connection, paths, &project)?;
    Ok(project)
}

fn validate_project_reference(
    connection: &Connection,
    table: &str,
    value: Option<String>,
    label: &str,
) -> ApiResult<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let sql = format!("SELECT id FROM {table} WHERE id = ?1");
    let exists: Option<String> = connection
        .query_row(&sql, params![trimmed], |row| row.get(0))
        .optional()?;
    if exists.is_none() {
        return Err(ApiError::not_found(format!(
            "{label} '{trimmed}' not found"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

pub fn update_project(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    input: UpdateProjectInput,
) -> ApiResult<Project> {
    let mut project = get_project(connection, id)?;

    if let Some(name) = input.name {
        project.name = validate_project_name(&name)?;
    }
    if let Some(language) = input.language {
        project.language = validate_language(&language)?;
    }
    if let Some(description) = input.description {
        project.description = Some(description);
    }
    if let Some(source_text) = input.source_text {
        project.source_text = Some(source_text);
    }
    if let Some(tone) = input.tone {
        project.tone = if tone.trim().is_empty() {
            None
        } else {
            Some(tone.trim().to_string())
        };
    }
    if let Some(era) = input.era {
        project.era = if era.trim().is_empty() {
            None
        } else {
            Some(era.trim().to_string())
        };
    }
    if let Some(palette) = input.palette {
        project.palette = if palette.trim().is_empty() {
            None
        } else {
            Some(palette.trim().to_string())
        };
    }
    if input.style_preset_id.is_some() {
        project.style_preset_id = validate_project_reference(
            connection,
            "style_presets",
            input.style_preset_id,
            "Style preset",
        )?;
    }
    if input.platform_preset_id.is_some() {
        project.platform_preset_id = validate_project_reference(
            connection,
            "platform_presets",
            input.platform_preset_id,
            "Platform preset",
        )?;
    }
    if input.voice_profile_id.is_some() {
        project.voice_profile_id = validate_project_reference(
            connection,
            "voice_profiles",
            input.voice_profile_id,
            "Voice profile",
        )?;
    }
    project.updated_at = now();

    connection.execute(
        "UPDATE projects SET name = ?1, description = ?2, language = ?3, source_text = ?4, tone = ?5, era = ?6, palette = ?7, style_preset_id = ?8, platform_preset_id = ?9, voice_profile_id = ?10, updated_at = ?11 WHERE id = ?12",
        params![
            project.name,
            project.description,
            project.language,
            project.source_text,
            project.tone,
            project.era,
            project.palette,
            project.style_preset_id,
            project.platform_preset_id,
            project.voice_profile_id,
            project.updated_at,
            project.id
        ],
    )?;
    write_manifest(connection, paths, &project)?;
    Ok(project)
}

pub fn set_project_provider(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    provider_id: Option<String>,
) -> ApiResult<Project> {
    let mut project = get_project(connection, id)?;
    if let Some(provider_id) = provider_id.as_deref() {
        let provider_id = provider_id.trim();
        if provider_id.is_empty() {
            project.provider_id = None;
        } else {
            let exists: Option<String> = connection
                .query_row(
                    "SELECT id FROM provider_configs WHERE id = ?1",
                    params![provider_id],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(ApiError::not_found(format!(
                    "Provider '{provider_id}' not found"
                )));
            }
            project.provider_id = Some(provider_id.to_string());
        }
    } else {
        project.provider_id = None;
    }
    project.updated_at = now();
    connection.execute(
        "UPDATE projects SET provider_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![project.provider_id, project.updated_at, project.id],
    )?;
    write_manifest(connection, paths, &project)?;
    Ok(project)
}

pub fn delete_project(connection: &Connection, paths: &StoragePaths, id: &str) -> ApiResult<()> {
    get_project(connection, id)?;
    connection.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
    let project_dir = paths.project_dir(id);
    if project_dir.exists() {
        fs::remove_dir_all(project_dir)?;
    }
    Ok(())
}

fn copy_dir_recursive(source: &Path, destination: &Path) -> ApiResult<()> {
    if !source.exists() {
        return Ok(());
    }
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn duplicate_project(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
) -> ApiResult<Project> {
    let source = get_project(connection, id)?;
    let source_data = query_project_data(connection, id)?;
    let base_name = format!("{} (copie)", source.name);
    let name: String = if base_name.chars().count() <= MAX_NAME_LENGTH {
        base_name
    } else {
        let suffix = " (copie)";
        let limit = MAX_NAME_LENGTH - suffix.len();
        format!(
            "{}{suffix}",
            source.name.chars().take(limit).collect::<String>()
        )
    };
    let timestamp = now();
    let duplicate = Project {
        id: Uuid::new_v4().to_string(),
        name,
        description: source.description.clone(),
        language: source.language.clone(),
        source_text: source.source_text.clone(),
        style_preset_id: source.style_preset_id.clone(),
        platform_preset_id: source.platform_preset_id.clone(),
        voice_profile_id: None,
        provider_id: source.provider_id.clone(),
        tone: source.tone.clone(),
        era: source.era.clone(),
        palette: source.palette.clone(),
        animation_preset_id: source.animation_preset_id.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
        is_archived: false,
    };

    connection.execute(
        INSERT_PROJECT_SQL,
        params![
            duplicate.id,
            duplicate.name,
            duplicate.description,
            duplicate.language,
            duplicate.source_text,
            duplicate.style_preset_id,
            duplicate.platform_preset_id,
            duplicate.voice_profile_id,
            duplicate.provider_id,
            duplicate.tone,
            duplicate.era,
            duplicate.palette,
            duplicate.animation_preset_id,
            duplicate.created_at,
            duplicate.updated_at,
            i64::from(duplicate.is_archived)
        ],
    )?;

    let mut duplicate = duplicate;
    duplicate.voice_profile_id = insert_project_data(
        connection,
        &duplicate.id,
        &source_data,
        source.voice_profile_id.as_deref(),
    )?;
    if let Some(voice_profile_id) = &duplicate.voice_profile_id {
        connection.execute(
            "UPDATE projects SET voice_profile_id = ?1 WHERE id = ?2",
            params![voice_profile_id, duplicate.id],
        )?;
    }

    let source_dir = paths.project_dir(id);
    let target_dir = paths.project_dir(&duplicate.id);
    copy_dir_recursive(&source_dir, &target_dir)?;
    ensure_project_tree(paths, &duplicate.id)?;
    write_manifest(connection, paths, &duplicate)?;
    Ok(duplicate)
}

fn add_directory_to_zip(zip: &mut ZipWriter<File>, root: &Path, current: &Path) -> ApiResult<()> {
    if !current.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .map_err(|_| ApiError::internal("Failed to compute archive relative path"))?;
        let name = relative.to_string_lossy().replace('\\', "/");
        if entry.file_type()?.is_dir() {
            add_directory_to_zip(zip, root, &path)?;
        } else if entry.file_type()?.is_file() {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )?;
            let mut file = File::open(&path)?;
            std::io::copy(&mut file, zip)?;
        }
    }
    Ok(())
}

pub fn export_project_zip(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    destination: &str,
) -> ApiResult<String> {
    let project = get_project(connection, id)?;
    let destination = destination.trim();
    if destination.is_empty() {
        return Err(ApiError::validation("Export destination cannot be empty"));
    }
    let destination_path = PathBuf::from(destination);
    if destination_path.is_dir() {
        return Err(ApiError::validation(
            "Export destination must be a file path",
        ));
    }
    if let Some(parent) = destination_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    write_manifest(connection, paths, &project)?;
    let project_dir = paths.project_dir(id);
    let manifest_path = project_dir.join("manifest.json");

    let file = File::create(&destination_path)?;
    let mut zip = ZipWriter::new(file);

    zip.start_file("manifest.json", SimpleFileOptions::default())?;
    let mut manifest = File::open(&manifest_path)?;
    std::io::copy(&mut manifest, &mut zip)?;

    add_directory_to_zip(&mut zip, &project_dir, &project_dir.join("media"))?;
    // Empty media folders are represented implicitly; create a marker so the tree exists after import.
    zip.add_directory("media/img/", SimpleFileOptions::default())?;
    zip.add_directory("media/audio/", SimpleFileOptions::default())?;
    zip.finish()?;

    Ok(destination_path.to_string_lossy().to_string())
}

fn safe_archive_path(raw: &str) -> ApiResult<PathBuf> {
    let path = Path::new(raw);
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return Err(ApiError::validation(format!("Unsafe archive entry: {raw}"))),
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(ApiError::validation(format!(
            "Invalid archive entry: {raw}"
        )));
    }
    Ok(clean)
}

pub fn import_project_zip(
    connection: &Connection,
    paths: &StoragePaths,
    zip_path: &str,
) -> ApiResult<Project> {
    let zip_path = zip_path.trim();
    if zip_path.is_empty() {
        return Err(ApiError::validation("Import archive path cannot be empty"));
    }
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(ApiError::validation(format!(
            "Archive trop volumineuse (max {MAX_ARCHIVE_ENTRIES} entrées)"
        )));
    }

    let manifest_json = {
        let mut manifest_entry = archive
            .by_name("manifest.json")
            .map_err(|_| ApiError::validation("Archive does not contain manifest.json"))?;
        if manifest_entry.size() > MAX_MANIFEST_BYTES {
            return Err(ApiError::validation("manifest.json trop volumineux"));
        }
        let mut content = String::new();
        manifest_entry
            .by_ref()
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_string(&mut content)
            .map_err(|_| ApiError::validation("manifest.json invalide ou trop volumineux"))?;
        if content.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(ApiError::validation("manifest.json trop volumineux"));
        }
        content
    };
    let manifest: ProjectManifest = serde_json::from_str(&manifest_json)
        .map_err(|error| ApiError::validation(format!("Invalid manifest.json: {error}")))?;
    if manifest.format != MANIFEST_FORMAT || manifest.format_version != MANIFEST_VERSION {
        return Err(ApiError::validation(format!(
            "Unsupported project manifest format/version: {} v{}",
            manifest.format, manifest.format_version
        )));
    }

    let timestamp = now();
    let style_preset_id = match manifest.project.style_preset_id.as_deref() {
        Some(style_id) => connection
            .query_row(
                "SELECT id FROM style_presets WHERE id = ?1",
                params![style_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
        None => None,
    };
    let platform_preset_id = match manifest.project.platform_preset_id.as_deref() {
        Some(platform_id) => connection
            .query_row(
                "SELECT id FROM platform_presets WHERE id = ?1",
                params![platform_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
        None => None,
    };
    let animation_preset_id = match manifest.project.animation_preset_id.as_deref() {
        Some(preset_id) => connection
            .query_row(
                "SELECT id FROM animation_presets WHERE id = ?1",
                params![preset_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
        None => None,
    };
    let mut project = Project {
        id: Uuid::new_v4().to_string(),
        name: validate_project_name(&manifest.project.name)?,
        description: manifest.project.description.clone(),
        language: validate_language(&manifest.project.language)?,
        source_text: manifest.project.source_text.clone(),
        style_preset_id,
        platform_preset_id,
        voice_profile_id: None,
        provider_id: None,
        tone: manifest.project.tone.clone(),
        era: manifest.project.era.clone(),
        palette: manifest.project.palette.clone(),
        animation_preset_id,
        created_at: timestamp.clone(),
        updated_at: timestamp,
        is_archived: false,
    };

    let project_dir = paths.project_dir(&project.id);
    fs::create_dir_all(&project_dir)?;
    let extraction_result = (|| -> ApiResult<()> {
        let mut total_extracted: u64 = 0;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let Some(enclosed) = entry.enclosed_name() else {
                return Err(ApiError::validation("Archive contains an unsafe path"));
            };
            let relative = safe_archive_path(&enclosed.to_string_lossy())?;
            if relative == Path::new("manifest.json") {
                continue;
            }
            let is_under_media = matches!(
                relative.components().next(),
                Some(Component::Normal(first)) if first == "media"
            );
            if !is_under_media {
                return Err(ApiError::validation(format!(
                    "Entrée d'archive non autorisée: {}",
                    relative.display()
                )));
            }
            if let Some(mode) = entry.unix_mode() {
                if mode & 0o170000 == 0o120000 {
                    return Err(ApiError::validation(
                        "Les liens symboliques d'archive sont interdits",
                    ));
                }
            }
            let target = project_dir.join(&relative);
            if entry.is_dir() {
                fs::create_dir_all(&target)?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut output = File::create(&target)?;
                let mut entry_bytes: u64 = 0;
                let mut buffer = [0u8; 64 * 1024];
                loop {
                    let read = entry.read(&mut buffer)?;
                    if read == 0 {
                        break;
                    }
                    entry_bytes = entry_bytes.saturating_add(read as u64);
                    total_extracted = total_extracted.saturating_add(read as u64);
                    if entry_bytes > MAX_ARCHIVE_ENTRY_BYTES {
                        return Err(ApiError::validation(
                            "Fichier d'archive trop volumineux (max 200 Mo)",
                        ));
                    }
                    if total_extracted > MAX_ARCHIVE_TOTAL_BYTES {
                        return Err(ApiError::validation(
                            "Archive décompressée trop volumineuse (max 500 Mo)",
                        ));
                    }
                    output.write_all(&buffer[..read])?;
                }
            }
        }
        ensure_project_tree(paths, &project.id)?;
        Ok(())
    })();

    if let Err(error) = extraction_result {
        let _ = fs::remove_dir_all(&project_dir);
        return Err(error);
    }

    let insert_result = (|| -> ApiResult<()> {
        connection.execute(
            INSERT_PROJECT_SQL,
            params![
                project.id,
                project.name,
                project.description,
                project.language,
                project.source_text,
                project.style_preset_id,
                project.platform_preset_id,
                project.voice_profile_id,
                project.provider_id,
                project.tone,
                project.era,
                project.palette,
                project.animation_preset_id,
                project.created_at,
                project.updated_at,
                i64::from(project.is_archived)
            ],
        )?;
        let remapped_voice = insert_project_data(
            connection,
            &project.id,
            &manifest.data,
            manifest.project.voice_profile_id.as_deref(),
        )?;
        project.voice_profile_id = remapped_voice;
        if let Some(voice_profile_id) = &project.voice_profile_id {
            connection.execute(
                "UPDATE projects SET voice_profile_id = ?1 WHERE id = ?2",
                params![voice_profile_id, project.id],
            )?;
        }
        write_manifest(connection, paths, &project)?;
        Ok(())
    })();

    if let Err(error) = insert_result {
        let _ = connection.execute("DELETE FROM projects WHERE id = ?1", params![project.id]);
        let _ = fs::remove_dir_all(&project_dir);
        return Err(error);
    }

    Ok(project)
}

pub fn cleanup_orphans(connection: &Connection, paths: &StoragePaths) -> ApiResult<CleanupReport> {
    let mut report = CleanupReport {
        removed_project_dirs: Vec::new(),
        removed_files: Vec::new(),
    };

    let mut known_projects = HashSet::new();
    {
        let mut statement = connection.prepare("SELECT id FROM projects")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            known_projects.insert(row?);
        }
    }

    if paths.projects_dir.exists() {
        for entry in fs::read_dir(&paths.projects_dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !known_projects.contains(&name) {
                fs::remove_dir_all(entry.path())?;
                report.removed_project_dirs.push(name);
            }
        }
    }

    for project_id in &known_projects {
        let project_dir = paths.project_dir(project_id);
        let mut referenced = HashSet::new();
        {
            let mut statement =
                connection.prepare("SELECT relative_path FROM assets WHERE project_id = ?1")?;
            let rows = statement.query_map(params![project_id], |row| row.get::<_, String>(0))?;
            for row in rows {
                referenced.insert(row?.replace('\\', "/"));
            }
        }
        let media_dir = project_dir.join("media");
        if !media_dir.exists() {
            continue;
        }
        let mut files = Vec::new();
        collect_files(&media_dir, &mut files)?;
        for file in files {
            let relative = file
                .strip_prefix(&project_dir)
                .map_err(|_| ApiError::internal("Failed to compute project relative path"))?
                .to_string_lossy()
                .replace('\\', "/");
            if !referenced.contains(&relative) {
                fs::remove_file(&file)?;
                report
                    .removed_files
                    .push(format!("{project_id}/{relative}"));
            }
        }
    }

    Ok(report)
}

fn collect_files(dir: &Path, output: &mut Vec<PathBuf>) -> ApiResult<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_files(&path, output)?;
        } else if entry.file_type()?.is_file() {
            output.push(path);
        }
    }
    Ok(())
}

pub fn read_setting(connection: &Connection, key: &str) -> ApiResult<Option<String>> {
    let value = connection
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value)
}

pub fn write_setting(connection: &Connection, key: &str, value: &str) -> ApiResult<()> {
    connection.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now()],
    )?;
    Ok(())
}

pub fn delete_setting(connection: &Connection, key: &str) -> ApiResult<()> {
    connection.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
    Ok(())
}

#[cfg(test)]
pub fn manifest_path(paths: &StoragePaths, project_id: &str) -> PathBuf {
    paths.project_dir(project_id).join("manifest.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Connection, StoragePaths) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        (dir, connection, paths)
    }

    #[test]
    fn project_crud_duplicate_export_import_delete() {
        let (dir, connection, paths) = setup();

        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "  Conte test  ".into(),
                description: Some("desc".into()),
                language: None,
                source_text: Some("Il était une fois".into()),
            },
        )
        .unwrap();
        assert_eq!(project.name, "Conte test");
        assert_eq!(project.language, "fr");
        assert!(paths.project_dir(&project.id).join("media/img").is_dir());
        assert!(manifest_path(&paths, &project.id).is_file());

        let updated = update_project(
            &connection,
            &paths,
            &project.id,
            UpdateProjectInput {
                name: Some("Conte modifié".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.name, "Conte modifié");

        fs::write(
            paths.project_dir(&project.id).join("media/img/a.png"),
            b"image",
        )
        .unwrap();
        let duplicate = duplicate_project(&connection, &paths, &project.id).unwrap();
        assert_eq!(duplicate.name, "Conte modifié (copie)");
        assert_eq!(
            fs::read(paths.project_dir(&duplicate.id).join("media/img/a.png")).unwrap(),
            b"image"
        );

        let archive = dir.path().join("export.zip");
        let archive_str = archive.to_string_lossy().to_string();
        export_project_zip(&connection, &paths, &project.id, &archive_str).unwrap();
        assert!(archive.is_file());

        let imported = import_project_zip(&connection, &paths, &archive_str).unwrap();
        assert_ne!(imported.id, project.id);
        assert_eq!(imported.name, "Conte modifié");
        assert_eq!(
            fs::read(paths.project_dir(&imported.id).join("media/img/a.png")).unwrap(),
            b"image"
        );

        assert_eq!(list_projects(&connection).unwrap().len(), 3);
        delete_project(&connection, &paths, &duplicate.id).unwrap();
        assert!(!paths.project_dir(&duplicate.id).exists());
        assert_eq!(
            get_project(&connection, &duplicate.id).unwrap_err().code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn project_overview_archive_and_wizard_references() {
        let (_dir, connection, paths) = setup();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Conte dashboard".into(),
                source_text: Some("Il était une fois un long conte.".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let style_id: String = connection
            .query_row(
                "SELECT id FROM style_presets WHERE is_builtin = 1 ORDER BY created_at LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let voice_id: String = connection
            .query_row(
                "SELECT id FROM voice_profiles WHERE project_id IS NULL ORDER BY name LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let updated = update_project(
            &connection,
            &paths,
            &project.id,
            UpdateProjectInput {
                style_preset_id: Some(style_id.clone()),
                platform_preset_id: Some("platform-tiktok".into()),
                voice_profile_id: Some(voice_id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.style_preset_id.as_deref(), Some(style_id.as_str()));
        assert_eq!(
            updated.platform_preset_id.as_deref(),
            Some("platform-tiktok")
        );
        assert_eq!(updated.voice_profile_id.as_deref(), Some(voice_id.as_str()));

        let overviews = list_projects_overview(&connection).unwrap();
        assert_eq!(overviews.len(), 1);
        assert_eq!(overviews[0].status_code, "script_pending");
        assert_eq!(overviews[0].platform_names, vec!["TikTok".to_string()]);

        let archived = set_project_archived(&connection, &paths, &project.id, true).unwrap();
        assert!(archived.is_archived);
        let reloaded = get_project(&connection, &project.id).unwrap();
        assert!(reloaded.is_archived);
        let archived_overview = list_projects_overview(&connection).unwrap();
        assert!(archived_overview[0].project.is_archived);

        let missing = update_project(
            &connection,
            &paths,
            &project.id,
            UpdateProjectInput {
                style_preset_id: Some("missing".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(missing.code, "NOT_FOUND");
    }

    #[test]
    fn validates_project_inputs() {
        let (_dir, connection, paths) = setup();
        let error = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "   ".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "VALIDATION_ERROR");
    }

    #[test]
    fn cleanup_removes_orphan_dirs_and_unreferenced_media() {
        let (_dir, connection, paths) = setup();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Projet".into(),
                ..Default::default()
            },
        )
        .unwrap();

        let orphan_dir = paths.projects_dir.join("orphan-id");
        fs::create_dir_all(&orphan_dir).unwrap();
        fs::write(orphan_dir.join("x.txt"), b"x").unwrap();
        fs::write(
            paths
                .project_dir(&project.id)
                .join("media/audio/orphan.wav"),
            b"wav",
        )
        .unwrap();

        let report = cleanup_orphans(&connection, &paths).unwrap();
        assert_eq!(report.removed_project_dirs, vec!["orphan-id"]);
        assert_eq!(
            report.removed_files,
            vec![format!("{}/media/audio/orphan.wav", project.id)]
        );
        assert!(!orphan_dir.exists());
    }

    #[test]
    fn state_survives_reopen() {
        let (dir, connection, paths) = setup();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Persistant".into(),
                ..Default::default()
            },
        )
        .unwrap();
        drop(connection);

        let reopened = open_database(&dir.path().join("app-data/story-creator.db")).unwrap();
        let loaded = get_project(&reopened, &project.id).unwrap();
        assert_eq!(loaded.name, "Persistant");
    }

    #[test]
    fn duplicate_and_export_import_copy_nested_project_data_with_new_ids() {
        let (dir, connection, paths) = setup();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Conte complet".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO voice_profiles (id, project_id, name, language, created_at, updated_at) VALUES ('vp-1', ?1, 'Voix FR', 'fr', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode 1', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO locations (id, project_id, name, description, created_at, updated_at) VALUES ('loc-1', ?1, 'Village', 'Au bord du fleuve', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO characters (id, project_id, name, voice_profile_id, created_at, updated_at) VALUES ('char-1', ?1, 'Héros', 'vp-1', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, created_at, updated_at) VALUES ('asset-1', ?1, 'ep-1', 'audio', 'media/audio/ep-01.wav', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO scenes (id, episode_id, position, title, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène 1', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO lines (id, episode_id, scene_id, position, text, speaker_character_id, audio_asset_id, created_at, updated_at) VALUES ('line-1', 'ep-1', 'sc-1', 1, 'Bonjour', 'char-1', 'asset-1', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE projects SET voice_profile_id = 'vp-1' WHERE id = ?1",
                params![project.id],
            )
            .unwrap();
        write_manifest_for_test(&connection, &paths, &project.id);

        let duplicate = duplicate_project(&connection, &paths, &project.id).unwrap();
        assert_ne!(duplicate.voice_profile_id.as_deref(), Some("vp-1"));
        let duplicate_data = query_project_data(&connection, &duplicate.id).unwrap();
        assert_eq!(duplicate_data.episodes.len(), 1);
        assert_eq!(duplicate_data.locations.len(), 1);
        assert_eq!(duplicate_data.scenes.len(), 1);
        assert_eq!(duplicate_data.lines.len(), 1);
        assert_eq!(duplicate_data.voice_profiles.len(), 1);
        assert_ne!(json_string(&duplicate_data.episodes[0], "id"), "ep-1");
        assert_eq!(
            json_optional_string(&duplicate_data.lines[0], "audioAssetId"),
            json_optional_string(&duplicate_data.assets[0], "id")
        );

        let archive = dir.path().join("nested.zip");
        let archive_str = archive.to_string_lossy().to_string();
        export_project_zip(&connection, &paths, &duplicate.id, &archive_str).unwrap();
        let imported = import_project_zip(&connection, &paths, &archive_str).unwrap();
        let imported_data = query_project_data(&connection, &imported.id).unwrap();
        assert_eq!(imported_data.episodes.len(), 1);
        assert_eq!(imported_data.locations.len(), 1);
        assert_eq!(imported_data.characters.len(), 1);
        assert_eq!(imported_data.lines.len(), 1);
        assert!(imported.voice_profile_id.is_some());
        assert_eq!(
            json_optional_string(&imported_data.lines[0], "speakerCharacterId"),
            json_optional_string(&imported_data.characters[0], "id")
        );
    }

    fn write_manifest_for_test(connection: &Connection, paths: &StoragePaths, project_id: &str) {
        let project = get_project(connection, project_id).unwrap();
        write_manifest(connection, paths, &project).unwrap();
    }

    #[test]
    fn rejects_path_traversal_in_archive() {
        assert!(safe_archive_path("../evil").is_err());
        assert!(safe_archive_path("media/../../evil").is_err());
        assert_eq!(
            safe_archive_path("media/img/a.png").unwrap(),
            PathBuf::from("media/img/a.png")
        );
    }
}

#[cfg(test)]
mod archive_security_tests {
    use super::*;
    use crate::db::open_database;
    use tempfile::tempdir;

    #[test]
    fn manifest_is_versioned_and_rewritten_on_update() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Manifest".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let manifest_path = paths.project_dir(&project.id).join("manifest.json");
        let manifest: ProjectManifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert_eq!(manifest.format, MANIFEST_FORMAT);
        assert_eq!(manifest.format_version, MANIFEST_VERSION);
        assert_eq!(manifest.project.name, "Manifest");
        assert!(!manifest_path.with_extension("json.tmp").exists());

        update_project(
            &connection,
            &paths,
            &project.id,
            UpdateProjectInput {
                name: Some("Manifest modifié".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let manifest: ProjectManifest =
            serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
        assert_eq!(manifest.project.name, "Manifest modifié");
    }

    #[test]
    fn rejects_unsafe_or_non_media_archive_entries_without_writing() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Source".into(),
                ..Default::default()
            },
        )
        .unwrap();
        export_project_zip(
            &connection,
            &paths,
            &project.id,
            dir.path().join("source.zip").to_str().unwrap(),
        )
        .unwrap();
        let manifest_bytes =
            fs::read(paths.project_dir(&project.id).join("manifest.json")).unwrap();

        for (name, entry) in [("traversal", "../evil.txt"), ("non-media", "out/evil.txt")] {
            let archive_path = dir.path().join(format!("{name}.zip"));
            let file = File::create(&archive_path).unwrap();
            let mut zip = ZipWriter::new(file);
            zip.start_file("manifest.json", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&manifest_bytes).unwrap();
            zip.start_file(entry, SimpleFileOptions::default()).unwrap();
            zip.write_all(b"evil").unwrap();
            zip.finish().unwrap();

            let error = import_project_zip(&connection, &paths, archive_path.to_str().unwrap())
                .unwrap_err();
            assert_eq!(error.code, "VALIDATION_ERROR");
        }
        assert!(!dir.path().join("evil.txt").exists());
        assert!(!paths.project_dir(&project.id).join("out/evil.txt").exists());
        assert_eq!(list_projects(&connection).unwrap().len(), 1);
    }
}
