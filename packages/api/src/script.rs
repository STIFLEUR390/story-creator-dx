use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::bible;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    CreateLineInput, CreateSceneInput, JsonSchemaSpec, ProviderTextRequest, RegenerateLineInput,
    ScriptEpisode, ScriptLine, ScriptManifest, ScriptScene, ScriptSplitInput, UpdateEpisodeInput,
    UpdateLineInput, UpdateSceneInput,
};
use crate::platform;
use crate::presets;
use crate::providers;
use crate::storage::{self, StoragePaths};
use crate::storyboard;

fn now() -> String {
    Utc::now().to_rfc3339()
}

pub fn estimate_duration_ms(text: &str) -> i64 {
    let words = text.split_whitespace().count().max(1) as i64;
    (words * 600).max(600)
}

struct NormalizedLine {
    text: String,
    speaker_character_id: Option<String>,
    duration_ms: i64,
}

struct NormalizedScene {
    title: String,
    description: String,
    lines: Vec<NormalizedLine>,
}

struct NormalizedEpisode {
    title: String,
    summary: Option<String>,
    scenes: Vec<NormalizedScene>,
}

fn scene_duration_ms(scene: &NormalizedScene) -> i64 {
    scene.lines.iter().map(|line| line.duration_ms).sum()
}

/// Cut a scene longer than `max_ms` into consecutive scenes sharing its
/// title and description.
fn split_scene_at_max_duration(scene: NormalizedScene, max_ms: i64) -> Vec<NormalizedScene> {
    if scene_duration_ms(&scene) <= max_ms {
        return vec![scene];
    }
    let mut parts = Vec::new();
    let mut lines: Vec<NormalizedLine> = Vec::new();
    let mut total = 0i64;
    for line in scene.lines {
        if !lines.is_empty() && total + line.duration_ms > max_ms {
            parts.push(NormalizedScene {
                title: scene.title.clone(),
                description: scene.description.clone(),
                lines: std::mem::take(&mut lines),
            });
            total = 0;
        }
        total += line.duration_ms;
        lines.push(line);
    }
    if !lines.is_empty() {
        parts.push(NormalizedScene {
            title: scene.title.clone(),
            description: scene.description.clone(),
            lines,
        });
    }
    parts
}

/// Cut every episode into parts of at most `max_ms` at scene boundaries (or
/// inside a scene when it alone is too long). Parts are numbered when an
/// episode is cut. Short trailing parts are kept as-is.
fn split_long_episodes(episodes: Vec<NormalizedEpisode>, max_ms: i64) -> Vec<NormalizedEpisode> {
    let mut result = Vec::new();
    for episode in episodes {
        let mut groups: Vec<Vec<NormalizedScene>> = vec![Vec::new()];
        let mut total = 0i64;
        for scene in episode.scenes {
            for part in split_scene_at_max_duration(scene, max_ms) {
                let part_ms = scene_duration_ms(&part);
                if !groups.last().unwrap().is_empty() && total + part_ms > max_ms {
                    groups.push(Vec::new());
                    total = 0;
                }
                total += part_ms;
                groups.last_mut().unwrap().push(part);
            }
        }
        let parts = groups.len();
        for (index, scenes) in groups.into_iter().enumerate() {
            result.push(NormalizedEpisode {
                title: if parts == 1 {
                    episode.title.clone()
                } else {
                    format!("{} (partie {})", episode.title, index + 1)
                },
                summary: episode.summary.clone(),
                scenes,
            });
        }
    }
    result
}

fn validate_text(value: &str, label: &str, max: usize) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation(format!(
            "{label} ne peut pas être vide"
        )));
    }
    if trimmed.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} ne peut pas dépasser {max} caractères"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_optional(value: Option<String>, label: &str, max: usize) -> ApiResult<Option<String>> {
    match value {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.chars().count() > max {
                return Err(ApiError::validation(format!(
                    "{label} ne peut pas dépasser {max} caractères"
                )));
            }
            Ok(if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            })
        }
        None => Ok(None),
    }
}

fn line_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ScriptLine> {
    let text: String = row.get(4)?;
    let duration: Option<i64> = row.get(8)?;
    Ok(ScriptLine {
        id: row.get(0)?,
        episode_id: row.get(1)?,
        scene_id: row.get(2)?,
        position: row.get(3)?,
        duration_ms: duration.unwrap_or_else(|| estimate_duration_ms(&text)),
        text,
        speaker_character_id: row.get(5)?,
        speaker_name: row.get(6)?,
        audio_asset_id: row.get(7)?,
        audio_path: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

const LINE_SELECT: &str = "SELECT l.id, l.episode_id, l.scene_id, l.position, l.text, l.speaker_character_id, c.name, l.audio_asset_id, l.duration_ms, a.relative_path, l.created_at, l.updated_at FROM lines l LEFT JOIN characters c ON l.speaker_character_id = c.id LEFT JOIN assets a ON l.audio_asset_id = a.id";

fn load_episode_lines(connection: &Connection, episode_id: &str) -> ApiResult<Vec<ScriptLine>> {
    let sql =
        format!("{LINE_SELECT} WHERE l.episode_id = ?1 ORDER BY l.position ASC, l.created_at ASC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![episode_id], line_from_row)?;
    let mut lines = Vec::new();
    for row in rows {
        lines.push(row?);
    }
    Ok(lines)
}

pub fn script_get(connection: &Connection, project_id: &str) -> ApiResult<ScriptManifest> {
    storage::get_project(connection, project_id)?;
    let mut episodes = Vec::new();
    {
        let mut statement = connection.prepare(
            "SELECT id, project_id, number, title, summary, estimated_duration_ms, created_at, updated_at FROM episodes WHERE project_id = ?1 ORDER BY number ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<i64>>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
            ))
        })?;
        for row in rows {
            let (id, project_id, number, title, summary, estimated, created_at, updated_at) = row?;
            let lines = load_episode_lines(connection, &id)?;
            let mut scenes = Vec::new();
            {
                let mut scene_statement = connection.prepare(
                    "SELECT id, episode_id, position, title, description, image_prompt, created_at, updated_at FROM scenes WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
                )?;
                let scene_rows = scene_statement.query_map(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                    ))
                })?;
                for scene_row in scene_rows {
                    let (
                        scene_id,
                        scene_episode_id,
                        position,
                        scene_title,
                        description,
                        image_prompt,
                        scene_created,
                        scene_updated,
                    ) = scene_row?;
                    let scene_lines: Vec<ScriptLine> = lines
                        .iter()
                        .filter(|line| line.scene_id.as_deref() == Some(scene_id.as_str()))
                        .cloned()
                        .collect();
                    scenes.push(ScriptScene {
                        id: scene_id,
                        episode_id: scene_episode_id,
                        position,
                        title: scene_title,
                        description,
                        image_prompt,
                        lines: scene_lines,
                        created_at: scene_created,
                        updated_at: scene_updated,
                    });
                }
            }
            let computed_duration: i64 = lines.iter().map(|line| line.duration_ms).sum();
            episodes.push(ScriptEpisode {
                id,
                project_id,
                number,
                title,
                summary,
                estimated_duration_ms: estimated.unwrap_or(computed_duration),
                scenes,
                created_at,
                updated_at,
            });
        }
    }
    Ok(ScriptManifest {
        project_id: project_id.to_string(),
        episodes,
    })
}

fn get_episode_project(connection: &Connection, episode_id: &str) -> ApiResult<String> {
    connection
        .query_row(
            "SELECT project_id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))
}

fn get_scene_project(connection: &Connection, scene_id: &str) -> ApiResult<(String, String)> {
    connection
        .query_row(
            "SELECT e.project_id, e.id FROM scenes s JOIN episodes e ON s.episode_id = e.id WHERE s.id = ?1",
            params![scene_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Scene '{scene_id}' not found")))
}

fn get_line_project(connection: &Connection, line_id: &str) -> ApiResult<(String, String)> {
    connection
        .query_row(
            "SELECT e.project_id, e.id FROM lines l JOIN episodes e ON l.episode_id = e.id WHERE l.id = ?1",
            params![line_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Line '{line_id}' not found")))
}

fn validate_scene_belongs_to_episode(
    connection: &Connection,
    episode_id: &str,
    scene_id: &str,
) -> ApiResult<()> {
    let found: Option<String> = connection
        .query_row(
            "SELECT id FROM scenes WHERE id = ?1 AND episode_id = ?2",
            params![scene_id, episode_id],
            |row| row.get(0),
        )
        .optional()?;
    if found.is_none() {
        return Err(ApiError::validation(format!(
            "La scène '{scene_id}' n'appartient pas à l'épisode '{episode_id}'"
        )));
    }
    Ok(())
}

fn validate_speaker(connection: &Connection, project_id: &str, speaker_id: &str) -> ApiResult<()> {
    let found: Option<String> = connection
        .query_row(
            "SELECT id FROM characters WHERE id = ?1 AND project_id = ?2",
            params![speaker_id, project_id],
            |row| row.get(0),
        )
        .optional()?;
    if found.is_none() {
        return Err(ApiError::validation(format!(
            "Le personnage '{speaker_id}' n'appartient pas au projet '{project_id}'"
        )));
    }
    Ok(())
}

fn renumber_scenes(connection: &Connection, episode_id: &str) -> ApiResult<()> {
    let ids: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT id FROM scenes WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![episode_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    for (index, id) in ids.iter().enumerate() {
        connection.execute(
            "UPDATE scenes SET position = ?1 WHERE id = ?2",
            params![(index + 1) as i64, id],
        )?;
    }
    Ok(())
}

fn renumber_lines(connection: &Connection, episode_id: &str) -> ApiResult<()> {
    let ids: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT id FROM lines WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![episode_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    for (index, id) in ids.iter().enumerate() {
        connection.execute(
            "UPDATE lines SET position = ?1 WHERE id = ?2",
            params![(index + 1) as i64, id],
        )?;
    }
    Ok(())
}

pub fn recalc_episode_duration(connection: &Connection, episode_id: &str) -> ApiResult<i64> {
    let mut statement =
        connection.prepare("SELECT text, duration_ms FROM lines WHERE episode_id = ?1")?;
    let rows = statement.query_map(params![episode_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
    })?;
    let mut total = 0i64;
    for row in rows {
        let (text, duration) = row?;
        total += duration.unwrap_or_else(|| estimate_duration_ms(&text));
    }
    let timestamp = now();
    connection.execute(
        "UPDATE episodes SET estimated_duration_ms = ?1, updated_at = ?2 WHERE id = ?3",
        params![total, timestamp, episode_id],
    )?;
    Ok(total)
}

fn sync_and_return(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
) -> ApiResult<ScriptManifest> {
    storage::sync_project_manifest(connection, paths, project_id)?;
    script_get(connection, project_id)
}

// ---------------------------------------------------------------------------
// LLM split
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct DraftScript {
    episodes: Vec<DraftEpisode>,
}

#[derive(Debug, Deserialize)]
struct DraftEpisode {
    title: String,
    #[serde(default)]
    summary: Option<String>,
    scenes: Vec<DraftScene>,
}

#[derive(Debug, Deserialize)]
struct DraftScene {
    title: String,
    #[serde(default)]
    description: Option<String>,
    lines: Vec<DraftLine>,
}

#[derive(Debug, Deserialize)]
struct DraftLine {
    text: String,
    #[serde(default)]
    speaker: Option<String>,
}

struct BibleContext {
    characters: Vec<crate::models::Character>,
    locations: Vec<crate::models::Location>,
}

fn build_system_prompt(
    project: &crate::models::Project,
    style_name: &str,
    style_prefix: &str,
    style_suffix: &str,
    bible_context: &BibleContext,
    target_episodes: usize,
) -> String {
    let mut sections = vec![format!(
        "Tu es scénariste de contes oraux en français. Découpe le récit fourni en {target_episodes} épisode(s) cohérent(s), chacun adapté à une vidéo verticale de 55 à 90 secondes (environ 100 mots par minute, soit 15 à 21 lignes courtes par épisode, une phrase par ligne). Chaque épisode contient 2 à 4 scènes. Raconte au présent de narration, dans un style oral vivant, sans trahir l'histoire, sans ajouter de commentaire méta et sans texte hors JSON."
    )];
    sections.push(format!(
        "Langue : {}. Ton narratif : {}. Époque : {}. Palette : {}.",
        project.language,
        project.tone.as_deref().unwrap_or("chaleureux et immersif"),
        project.era.as_deref().unwrap_or("à déduire du récit"),
        project
            .palette
            .as_deref()
            .unwrap_or("cohérente avec le style")
    ));
    sections.push(format!(
        "Style visuel « {style_name} » : {style_prefix}. Contraintes visuelles : {style_suffix}."
    ));
    if !bible_context.characters.is_empty() {
        sections.push(format!(
            "Bible — personnages (à réutiliser tels quels) :\n{}",
            bible_context
                .characters
                .iter()
                .map(|character| format!(
                    "- {} : {} (marqueurs visuels : {})",
                    character.name,
                    character.description.as_deref().unwrap_or(""),
                    character.visual_markers.as_deref().unwrap_or("")
                ))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if !bible_context.locations.is_empty() {
        sections.push(format!(
            "Bible — lieux (à réutiliser tels quels) :\n{}",
            bible_context
                .locations
                .iter()
                .map(|location| format!(
                    "- {} : {} (marqueurs visuels : {})",
                    location.name,
                    location.description.as_deref().unwrap_or(""),
                    location.visual_markers.as_deref().unwrap_or("")
                ))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    sections.join("\n\n")
}

fn script_json_schema() -> JsonSchemaSpec {
    JsonSchemaSpec {
        name: "script_split".into(),
        description: Some(
            "Épisodes d'un conte oral français avec scènes et lignes de narration.".into(),
        ),
        schema: json!({
            "type": "object",
            "properties": {
                "episodes": {
                    "type": "array",
                    "minItems": 1,
                    "items": {
                        "type": "object",
                        "properties": {
                            "title": {"type": "string"},
                            "summary": {"type": "string"},
                            "scenes": {
                                "type": "array",
                                "minItems": 1,
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "title": {"type": "string"},
                                        "description": {"type": "string"},
                                        "lines": {
                                            "type": "array",
                                            "minItems": 1,
                                            "items": {
                                                "type": "object",
                                                "properties": {
                                                    "text": {"type": "string"},
                                                    "speaker": {"type": "string"}
                                                },
                                                "required": ["text"],
                                                "additionalProperties": false
                                            }
                                        }
                                    },
                                    "required": ["title", "description", "lines"],
                                    "additionalProperties": false
                                }
                            }
                        },
                        "required": ["title", "summary", "scenes"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["episodes"],
            "additionalProperties": false
        }),
    }
}

pub async fn split_text(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    input: ScriptSplitInput,
) -> ApiResult<ScriptManifest> {
    let (project, style, bible_context, source_text, max_episode_ms) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        let project = storage::get_project(&connection, &input.project_id)?;
        // Platform limit (e.g. 90 s for the builtin 9:16 presets).
        let max_episode_ms = project
            .platform_preset_id
            .as_deref()
            .and_then(|id| platform::get_platform(&connection, id).ok())
            .map(|preset| preset.max_duration_s * 1000)
            .unwrap_or(90_000);
        let source_text = match input.text.as_deref() {
            Some(text) if !text.trim().is_empty() => text.trim().to_string(),
            _ => project
                .source_text
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned)
                .ok_or_else(|| {
                    ApiError::validation(
                        "Aucun texte source : renseignez sourceText sur le projet ou fournissez text",
                    )
                })?,
        };
        if source_text.chars().count() > 200_000 {
            return Err(ApiError::validation("Le texte source est trop long"));
        }
        let style_id = project
            .style_preset_id
            .clone()
            .or_else(|| {
                connection
                    .query_row(
                        "SELECT id FROM style_presets WHERE is_builtin = 1 ORDER BY created_at ASC LIMIT 1",
                        [],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .ok()
                    .flatten()
            })
            .ok_or_else(|| ApiError::not_found("Aucun preset de style disponible"))?;
        let style = presets::get_style(&connection, &style_id)?;
        let bible_context = BibleContext {
            characters: bible::list_characters(&connection, &input.project_id)?,
            locations: presets::list_locations(&connection, Some(&input.project_id))?,
        };
        (project, style, bible_context, source_text, max_episode_ms)
    };

    let words = source_text.split_whitespace().count();
    let target_episodes = ((words as f64 / 300.0).round() as usize).clamp(1, 20);
    let system = build_system_prompt(
        &project,
        &style.name,
        &style.prompt_prefix,
        &style.prompt_suffix,
        &bible_context,
        target_episodes,
    );

    let response = providers::generate_text(
        Arc::clone(&db),
        ProviderTextRequest {
            project_id: Some(input.project_id.clone()),
            provider_id: input.provider_id,
            model: input.model,
            system: Some(system),
            prompt: source_text.clone(),
            json_schema: Some(script_json_schema()),
            temperature: Some(0.3),
            max_tokens: Some(8192),
        },
    )
    .await?;

    let json_value = match response.json {
        Some(value) => value,
        None => serde_json::from_str::<Value>(&response.text).map_err(|error| {
            ApiError::validation(format!("Sortie JSON du scénario invalide: {error}"))
        })?,
    };
    let draft: DraftScript = serde_json::from_value(json_value).map_err(|error| {
        ApiError::validation(format!("Structure du scénario invalide: {error}"))
    })?;
    if draft.episodes.is_empty() || draft.episodes.len() > 30 {
        return Err(ApiError::validation(
            "Le scénario doit contenir entre 1 et 30 épisodes",
        ));
    }

    let mut connection = db
        .lock()
        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
    let timestamp = now();

    let mut normalized_episodes = Vec::new();
    for episode in draft.episodes {
        let title = validate_text(&episode.title, "Le titre d'épisode", 200)?;
        let summary = validate_optional(episode.summary, "Le résumé d'épisode", 2000)?;
        if episode.scenes.is_empty() {
            return Err(ApiError::validation(format!(
                "L'épisode '{title}' ne contient aucune scène"
            )));
        }
        let mut scenes = Vec::new();
        for scene in episode.scenes {
            let scene_title = validate_text(&scene.title, "Le titre de scène", 200)?;
            let description = scene
                .description
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| scene_title.clone());
            if scene.lines.is_empty() {
                return Err(ApiError::validation(format!(
                    "La scène '{scene_title}' ne contient aucune ligne"
                )));
            }
            let mut lines = Vec::new();
            for line in scene.lines {
                let text = line.text.trim().to_string();
                if text.is_empty() {
                    continue;
                }
                if text.chars().count() > 2000 {
                    return Err(ApiError::validation("Ligne de narration trop longue"));
                }
                let speaker_character_id = line.speaker.as_deref().and_then(|speaker| {
                    bible_context
                        .characters
                        .iter()
                        .find(|character| character.name.eq_ignore_ascii_case(speaker.trim()))
                        .map(|character| character.id.clone())
                });
                let duration_ms = estimate_duration_ms(&text);
                lines.push(NormalizedLine {
                    text,
                    speaker_character_id,
                    duration_ms,
                });
            }
            if lines.is_empty() {
                return Err(ApiError::validation(format!(
                    "La scène '{scene_title}' ne contient aucune ligne valide"
                )));
            }
            scenes.push(NormalizedScene {
                title: scene_title,
                description,
                lines,
            });
        }
        normalized_episodes.push(NormalizedEpisode {
            title,
            summary,
            scenes,
        });
    }

    let normalized_episodes = split_long_episodes(normalized_episodes, max_episode_ms);

    let transaction = connection.transaction()?;
    transaction.execute(
        "DELETE FROM episodes WHERE project_id = ?1",
        params![input.project_id],
    )?;
    let mut line_position = 1i64;
    for (episode_index, episode) in normalized_episodes.iter().enumerate() {
        let episode_id = Uuid::new_v4().to_string();
        let episode_duration: i64 = episode
            .scenes
            .iter()
            .flat_map(|scene| scene.lines.iter())
            .map(|line| line.duration_ms)
            .sum();
        transaction.execute(
            "INSERT INTO episodes (id, project_id, number, title, summary, estimated_duration_ms, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                episode_id,
                input.project_id,
                (episode_index + 1) as i64,
                episode.title,
                episode.summary,
                episode_duration,
                timestamp
            ],
        )?;
        for (scene_index, scene) in episode.scenes.iter().enumerate() {
            let scene_id = Uuid::new_v4().to_string();
            transaction.execute(
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    scene_id,
                    episode_id,
                    (scene_index + 1) as i64,
                    scene.title,
                    scene.description,
                    timestamp
                ],
            )?;
            for line in &scene.lines {
                let line_id = Uuid::new_v4().to_string();
                transaction.execute(
                    "INSERT INTO lines (id, episode_id, scene_id, position, text, speaker_character_id, audio_asset_id, duration_ms, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?8)",
                    params![
                        line_id,
                        episode_id,
                        scene_id,
                        line_position,
                        line.text,
                        line.speaker_character_id,
                        line.duration_ms,
                        timestamp
                    ],
                )?;
                line_position += 1;
            }
        }
    }
    transaction.execute(
        "UPDATE projects SET source_text = ?1, updated_at = ?2 WHERE id = ?3",
        params![source_text, timestamp, input.project_id],
    )?;
    transaction.commit()?;
    drop(connection);

    prompts_refresh_and_sync(&db, paths, &input.project_id)?;
    let connection = db
        .lock()
        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
    script_get(&connection, &input.project_id)
}

fn prompts_refresh_and_sync(
    db: &Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    project_id: &str,
) -> ApiResult<()> {
    let connection = db
        .lock()
        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
    crate::prompts::refresh_project_storyboard_prompts(&connection, project_id)?;
    storage::sync_project_manifest(&connection, paths, project_id)
}

// ---------------------------------------------------------------------------
// Manual editing
// ---------------------------------------------------------------------------

pub fn update_episode(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    input: UpdateEpisodeInput,
) -> ApiResult<ScriptManifest> {
    let project_id = get_episode_project(connection, id)?;
    let current: (String, Option<String>) = connection
        .query_row(
            "SELECT title, summary FROM episodes WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{id}' not found")))?;
    let title = match input.title {
        Some(value) => validate_text(&value, "Le titre d'épisode", 200)?,
        None => current.0,
    };
    let summary = match input.summary {
        Some(value) => validate_optional(Some(value), "Le résumé d'épisode", 2000)?,
        None => current.1,
    };
    connection.execute(
        "UPDATE episodes SET title = ?1, summary = ?2, updated_at = ?3 WHERE id = ?4",
        params![title, summary, now(), id],
    )?;
    sync_and_return(connection, paths, &project_id)
}

pub fn create_scene(
    connection: &Connection,
    paths: &StoragePaths,
    input: CreateSceneInput,
) -> ApiResult<ScriptManifest> {
    let project_id = get_episode_project(connection, &input.episode_id)?;
    let title = validate_text(&input.title, "Le titre de scène", 200)?;
    let description = validate_optional(input.description, "La description", 4000)?;
    let position: i64 = connection.query_row(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM scenes WHERE episode_id = ?1",
        params![input.episode_id],
        |row| row.get(0),
    )?;
    let timestamp = now();
    connection.execute(
        "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![
            Uuid::new_v4().to_string(),
            input.episode_id,
            position,
            title,
            description,
            timestamp
        ],
    )?;
    connection.execute(
        "UPDATE episodes SET updated_at = ?1 WHERE id = ?2",
        params![timestamp, input.episode_id],
    )?;
    crate::prompts::refresh_project_storyboard_prompts(connection, &project_id)?;
    sync_and_return(connection, paths, &project_id)
}

pub fn update_scene(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    input: UpdateSceneInput,
) -> ApiResult<ScriptManifest> {
    let (project_id, _episode_id) = get_scene_project(connection, id)?;
    let current: (String, Option<String>) = connection
        .query_row(
            "SELECT title, description FROM scenes WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Scene '{id}' not found")))?;
    let title = match input.title {
        Some(value) => validate_text(&value, "Le titre de scène", 200)?,
        None => current.0,
    };
    let description = match input.description {
        Some(value) => validate_optional(Some(value), "La description", 4000)?,
        None => current.1,
    };
    connection.execute(
        "UPDATE scenes SET title = ?1, description = ?2, updated_at = ?3 WHERE id = ?4",
        params![title, description, now(), id],
    )?;
    storyboard::recompute_scene_shots(connection, id)?;
    sync_and_return(connection, paths, &project_id)
}

pub fn delete_scene(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
) -> ApiResult<ScriptManifest> {
    let (project_id, episode_id) = get_scene_project(connection, id)?;
    connection.execute("DELETE FROM lines WHERE scene_id = ?1", params![id])?;
    connection.execute(
        "DELETE FROM storyboard_shots WHERE scene_id = ?1",
        params![id],
    )?;
    connection.execute("DELETE FROM scenes WHERE id = ?1", params![id])?;
    renumber_scenes(connection, &episode_id)?;
    recalc_episode_duration(connection, &episode_id)?;
    sync_and_return(connection, paths, &project_id)
}

pub fn reorder_scenes(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    ordered_ids: &[String],
) -> ApiResult<ScriptManifest> {
    let project_id = get_episode_project(connection, episode_id)?;
    let existing: Vec<String> = {
        let mut statement = connection.prepare("SELECT id FROM scenes WHERE episode_id = ?1")?;
        let rows = statement.query_map(params![episode_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    if existing.len() != ordered_ids.len()
        || existing.iter().any(|id| !ordered_ids.contains(id))
        || ordered_ids.iter().any(|id| !existing.contains(id))
    {
        return Err(ApiError::validation(
            "La liste ordonnée doit contenir exactement toutes les scènes de l'épisode",
        ));
    }
    for (index, id) in ordered_ids.iter().enumerate() {
        connection.execute(
            "UPDATE scenes SET position = ?1, updated_at = ?2 WHERE id = ?3",
            params![(index + 1) as i64, now(), id],
        )?;
    }
    connection.execute(
        "UPDATE episodes SET updated_at = ?1 WHERE id = ?2",
        params![now(), episode_id],
    )?;
    sync_and_return(connection, paths, &project_id)
}

pub fn create_line(
    connection: &Connection,
    paths: &StoragePaths,
    input: CreateLineInput,
) -> ApiResult<ScriptManifest> {
    let project_id = get_episode_project(connection, &input.episode_id)?;
    let text = validate_text(&input.text, "Le texte de la ligne", 2000)?;
    let scene_id = match input
        .scene_id
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(scene_id) => {
            validate_scene_belongs_to_episode(connection, &input.episode_id, scene_id)?;
            Some(scene_id.to_string())
        }
        None => connection
            .query_row(
                "SELECT id FROM scenes WHERE episode_id = ?1 ORDER BY position ASC LIMIT 1",
                params![input.episode_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
    };
    let speaker = input
        .speaker_character_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(speaker) = speaker {
        validate_speaker(connection, &project_id, speaker)?;
    }
    let position: i64 = connection.query_row(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM lines WHERE episode_id = ?1",
        params![input.episode_id],
        |row| row.get(0),
    )?;
    let timestamp = now();
    let new_id = Uuid::new_v4().to_string();
    connection.execute(
        "INSERT INTO lines (id, episode_id, scene_id, position, text, speaker_character_id, audio_asset_id, duration_ms, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?8)",
        params![
            new_id,
            input.episode_id,
            scene_id,
            position,
            text,
            speaker,
            estimate_duration_ms(&text),
            timestamp
        ],
    )?;
    recalc_episode_duration(connection, &input.episode_id)?;
    if let Some(scene_id) = scene_id {
        storyboard::recompute_scene_shots(connection, &scene_id)?;
    }
    sync_and_return(connection, paths, &project_id)
}

pub fn update_line(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    input: UpdateLineInput,
) -> ApiResult<ScriptManifest> {
    let (project_id, episode_id) = get_line_project(connection, id)?;
    let current: (String, Option<String>, Option<i64>) = connection
        .query_row(
            "SELECT text, scene_id, duration_ms FROM lines WHERE id = ?1",
            params![id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Line '{id}' not found")))?;
    let text = match input.text {
        Some(value) => validate_text(&value, "Le texte de la ligne", 2000)?,
        None => current.0.clone(),
    };
    let text_changed = text != current.0;
    let scene_id = match input.scene_id {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                validate_scene_belongs_to_episode(connection, &episode_id, trimmed)?;
                Some(trimmed.to_string())
            }
        }
        None => current.1.clone(),
    };
    let speaker = match input.speaker_character_id {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                validate_speaker(connection, &project_id, trimmed)?;
                Some(trimmed.to_string())
            }
        }
        None => connection
            .query_row(
                "SELECT speaker_character_id FROM lines WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .flatten(),
    };
    let duration = if text_changed {
        estimate_duration_ms(&text)
    } else {
        current.2.unwrap_or_else(|| estimate_duration_ms(&text))
    };
    let timestamp = now();
    if text_changed {
        connection.execute(
            "UPDATE lines SET text = ?1, scene_id = ?2, speaker_character_id = ?3, audio_asset_id = NULL, duration_ms = ?4, updated_at = ?5 WHERE id = ?6",
            params![text, scene_id, speaker, duration, timestamp, id],
        )?;
    } else {
        connection.execute(
            "UPDATE lines SET scene_id = ?1, speaker_character_id = ?2, updated_at = ?3 WHERE id = ?4",
            params![scene_id, speaker, timestamp, id],
        )?;
    }
    connection.execute(
        "UPDATE episodes SET updated_at = ?1 WHERE id = ?2",
        params![timestamp, episode_id],
    )?;
    recalc_episode_duration(connection, &episode_id)?;
    if let Some(scene_id) = &scene_id {
        storyboard::recompute_scene_shots(connection, scene_id)?;
    }
    if let Some(previous_scene) = current.1.as_deref() {
        if Some(previous_scene) != scene_id.as_deref() {
            storyboard::recompute_scene_shots(connection, previous_scene)?;
        }
    }
    sync_and_return(connection, paths, &project_id)
}

pub fn delete_line(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
) -> ApiResult<ScriptManifest> {
    let (project_id, episode_id) = get_line_project(connection, id)?;
    let scene_id: Option<String> = connection
        .query_row(
            "SELECT scene_id FROM lines WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    connection.execute("DELETE FROM lines WHERE id = ?1", params![id])?;
    renumber_lines(connection, &episode_id)?;
    recalc_episode_duration(connection, &episode_id)?;
    if let Some(scene_id) = scene_id {
        storyboard::recompute_scene_shots(connection, &scene_id)?;
    }
    sync_and_return(connection, paths, &project_id)
}

pub fn reorder_lines(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    ordered_ids: &[String],
) -> ApiResult<ScriptManifest> {
    let project_id = get_episode_project(connection, episode_id)?;
    let existing: Vec<String> = {
        let mut statement = connection.prepare("SELECT id FROM lines WHERE episode_id = ?1")?;
        let rows = statement.query_map(params![episode_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    if existing.len() != ordered_ids.len()
        || existing.iter().any(|id| !ordered_ids.contains(id))
        || ordered_ids.iter().any(|id| !existing.contains(id))
    {
        return Err(ApiError::validation(
            "La liste ordonnée doit contenir exactement toutes les lignes de l'épisode",
        ));
    }
    for (index, id) in ordered_ids.iter().enumerate() {
        connection.execute(
            "UPDATE lines SET position = ?1, updated_at = ?2 WHERE id = ?3",
            params![(index + 1) as i64, now(), id],
        )?;
    }
    connection.execute(
        "UPDATE episodes SET updated_at = ?1 WHERE id = ?2",
        params![now(), episode_id],
    )?;
    sync_and_return(connection, paths, &project_id)
}

pub fn reorder_episodes(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    ordered_ids: &[String],
) -> ApiResult<ScriptManifest> {
    storage::get_project(connection, project_id)?;
    let existing: Vec<String> = {
        let mut statement = connection.prepare("SELECT id FROM episodes WHERE project_id = ?1")?;
        let rows = statement.query_map(params![project_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    if existing.len() != ordered_ids.len() || existing.iter().any(|id| !ordered_ids.contains(id)) {
        return Err(ApiError::validation(
            "La liste ordonnée doit contenir exactement tous les épisodes du projet",
        ));
    }
    for (index, id) in ordered_ids.iter().enumerate() {
        connection.execute(
            "UPDATE episodes SET number = ?1, updated_at = ?2 WHERE id = ?3",
            params![(index + 1) as i64, now(), id],
        )?;
    }
    sync_and_return(connection, paths, project_id)
}

pub async fn regenerate_line(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    line_id: &str,
    input: RegenerateLineInput,
) -> ApiResult<ScriptManifest> {
    let (project_id, episode_id, current_text, scene_id, previous_text, next_text, system) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        let (project_id, episode_id) = get_line_project(&connection, line_id)?;
        let (scene_id, position, current_text): (Option<String>, i64, String) = connection
            .query_row(
                "SELECT scene_id, position, text FROM lines WHERE id = ?1",
                params![line_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| ApiError::not_found(format!("Line '{line_id}' not found")))?;
        let previous_text: Option<String> = connection
            .query_row(
                "SELECT text FROM lines WHERE episode_id = ?1 AND position < ?2 ORDER BY position DESC LIMIT 1",
                params![episode_id, position],
                |row| row.get(0),
            )
            .optional()?;
        let next_text: Option<String> = connection
            .query_row(
                "SELECT text FROM lines WHERE episode_id = ?1 AND position > ?2 ORDER BY position ASC LIMIT 1",
                params![episode_id, position],
                |row| row.get(0),
            )
            .optional()?;
        let project = storage::get_project(&connection, &project_id)?;
        let style_id = project
            .style_preset_id
            .clone()
            .or_else(|| {
                connection
                    .query_row(
                        "SELECT id FROM style_presets WHERE is_builtin = 1 ORDER BY created_at ASC LIMIT 1",
                        [],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .ok()
                    .flatten()
            })
            .ok_or_else(|| ApiError::not_found("Aucun preset de style disponible"))?;
        let style = presets::get_style(&connection, &style_id)?;
        let characters = bible::list_characters(&connection, &project_id)?;
        let locations = presets::list_locations(&connection, Some(&project_id))?;
        let mut system = format!(
            "Tu es scénariste de contes oraux en français. Réécris UNE seule ligne de narration, courte (une phrase), au présent, dans un style oral, fidèle à l'histoire et cohérente avec le contexte. Réponds uniquement par le texte de la nouvelle ligne, sans guillemets ni commentaire. Langue : {}. Ton : {}. Époque : {}. Palette : {}. Style visuel : {} — {}.",
            project.language,
            project.tone.as_deref().unwrap_or("chaleureux"),
            project.era.as_deref().unwrap_or("conte"),
            project.palette.as_deref().unwrap_or("cohérente"),
            style.name,
            style.prompt_prefix
        );
        if !characters.is_empty() {
            system.push_str(&format!(
                "\nPersonnages : {}",
                characters
                    .iter()
                    .map(|c| format!("{} ({})", c.name, c.visual_markers.as_deref().unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        if !locations.is_empty() {
            system.push_str(&format!(
                "\nLieux : {}",
                locations
                    .iter()
                    .map(|l| format!("{} ({})", l.name, l.description.as_deref().unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        (
            project_id,
            episode_id,
            current_text,
            scene_id,
            previous_text,
            next_text,
            system,
        )
    };

    let mut prompt = format!("Ligne actuelle :\n{current_text}\n");
    if let Some(previous) = previous_text {
        prompt.push_str(&format!("\nLigne précédente :\n{previous}\n"));
    }
    if let Some(next) = next_text {
        prompt.push_str(&format!("\nLigne suivante :\n{next}\n"));
    }
    if let Some(instructions) = input
        .instructions
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        prompt.push_str(&format!("\nConsigne supplémentaire : {instructions}\n"));
    }

    let response = providers::generate_text(
        Arc::clone(&db),
        ProviderTextRequest {
            project_id: Some(project_id.clone()),
            provider_id: input.provider_id,
            model: input.model,
            system: Some(system),
            prompt,
            json_schema: None,
            temperature: Some(0.7),
            max_tokens: Some(300),
        },
    )
    .await?;

    let new_text = response.text.trim().trim_matches('"').trim().to_string();
    if new_text.is_empty() || new_text.chars().count() > 2000 {
        return Err(ApiError::validation(
            "La ligne régénérée est vide ou trop longue",
        ));
    }

    let connection = db
        .lock()
        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
    connection.execute(
        "UPDATE lines SET text = ?1, audio_asset_id = NULL, duration_ms = ?2, updated_at = ?3 WHERE id = ?4",
        params![new_text, estimate_duration_ms(&new_text), now(), line_id],
    )?;
    connection.execute(
        "UPDATE episodes SET updated_at = ?1 WHERE id = ?2",
        params![now(), episode_id],
    )?;
    recalc_episode_duration(&connection, &episode_id)?;
    if let Some(scene_id) = scene_id {
        storyboard::recompute_scene_shots(&connection, &scene_id)?;
    }
    sync_and_return(&connection, paths, &project_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProjectInput, UpdateProjectBibleInput};
    use crate::secrets::env_var_name;
    use crate::storage::create_project;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    fn normalized_line(duration_ms: i64) -> NormalizedLine {
        NormalizedLine {
            text: "ligne".into(),
            speaker_character_id: None,
            duration_ms,
        }
    }

    fn normalized_scene(durations: &[i64]) -> NormalizedScene {
        NormalizedScene {
            title: "Scène".into(),
            description: "Description".into(),
            lines: durations.iter().map(|ms| normalized_line(*ms)).collect(),
        }
    }

    #[test]
    fn split_long_episodes_cuts_at_scene_boundaries() {
        let episodes = vec![NormalizedEpisode {
            title: "Conte".into(),
            summary: Some("Résumé".into()),
            scenes: vec![
                normalized_scene(&[40_000]),
                normalized_scene(&[40_000]),
                normalized_scene(&[40_000]),
            ],
        }];
        let split = split_long_episodes(episodes, 90_000);
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].title, "Conte (partie 1)");
        assert_eq!(split[1].title, "Conte (partie 2)");
        assert_eq!(split[0].scenes.len(), 2);
        assert_eq!(split[1].scenes.len(), 1);
        assert!(split.iter().all(|episode| {
            episode.scenes.iter().map(scene_duration_ms).sum::<i64>() <= 90_000
        }));
    }

    #[test]
    fn split_long_episodes_cuts_inside_an_oversized_scene() {
        let episodes = vec![NormalizedEpisode {
            title: "Conte".into(),
            summary: None,
            scenes: vec![normalized_scene(&[60_000, 20_000, 40_000])],
        }];
        let split = split_long_episodes(episodes, 90_000);
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].scenes[0].lines.len(), 2);
        assert_eq!(split[1].scenes[0].lines.len(), 1);
        assert_eq!(split[0].scenes[0].title, "Scène");
    }

    struct MockServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        last_body: Arc<Mutex<Value>>,
    }

    impl MockServer {
        fn start(body_handler: Arc<dyn Fn(&Value) -> String + Send + Sync>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let last_body = Arc::new(Mutex::new(json!({})));
            let stop_ref = Arc::clone(&stop);
            let last_ref = Arc::clone(&last_body);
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
                                        if let Some(pos) =
                                            buffer.windows(4).position(|w| w == b"\r\n\r\n")
                                        {
                                            header_end = Some(pos + 4);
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
                                        .and_then(|v| v.trim().parse().ok())
                                })
                                .unwrap_or(0);
                            while buffer.len() < header_end + content_length {
                                match stream.read(&mut chunk) {
                                    Ok(0) => break,
                                    Ok(read) => buffer.extend_from_slice(&chunk[..read]),
                                    Err(_) => break,
                                }
                            }
                            let body_text =
                                String::from_utf8_lossy(&buffer[header_end..]).to_string();
                            let payload: Value =
                                serde_json::from_str(&body_text).unwrap_or_else(|_| json!({}));
                            *last_ref.lock().unwrap() = payload.clone();
                            let content = body_handler(&payload);
                            let response = json!({
                                "id": "chatcmpl-script",
                                "object": "chat.completion",
                                "created": 1,
                                "model": "auto",
                                "choices": [{
                                    "index": 0,
                                    "message": {"role": "assistant", "content": content},
                                    "finish_reason": "stop"
                                }],
                                "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}
                            })
                            .to_string();
                            let head = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                response.len()
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(response.as_bytes());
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

    fn setup_with_provider(
        server_url: &str,
        provider_id: &str,
    ) -> (tempfile::TempDir, Arc<Mutex<Connection>>, StoragePaths) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let var = env_var_name(provider_id);
        unsafe {
            std::env::set_var(&var, "test-key");
        }
        providers::create_provider(
            &connection,
            crate::models::CreateProviderInput {
                id: Some(provider_id.into()),
                name: "Script LLM".into(),
                base_url: server_url.into(),
                priority: Some(1),
                models: Some(crate::models::ProviderModels {
                    text: vec!["auto".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        (dir, Arc::new(Mutex::new(connection)), paths)
    }

    fn six_episodes_json() -> String {
        let episodes: Vec<Value> = (1..=6)
            .map(|index| {
                json!({
                    "title": format!("Épisode {index}"),
                    "summary": format!("Résumé {index}"),
                    "scenes": [
                        {
                            "title": "Scène d'ouverture",
                            "description": "Awa marche vers le baobab au coucher du soleil.",
                            "lines": [
                                {"text": format!("Ligne {} de l'épisode {index}.", index * 2 - 1), "speaker": "Awa"},
                                {"text": format!("Ligne {} de l'épisode {index}.", index * 2)}
                            ]
                        }
                    ]
                })
            })
            .collect();
        json!({ "episodes": episodes }).to_string()
    }

    #[tokio::test]
    async fn splits_long_story_into_six_editable_episodes_using_bible_prompt() {
        let server = MockServer::start(Arc::new(|_payload| six_episodes_json()));
        let (_dir, db, paths) = setup_with_provider(&server.base_url, "script-test-split");
        let source_text = vec!["mot"; 1800].join(" ");
        let project = {
            let connection = db.lock().unwrap();
            let project = create_project(
                &connection,
                &paths,
                CreateProjectInput {
                    name: "Conte 1800".into(),
                    source_text: Some(source_text.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
            bible::create_character(
                &connection,
                &paths,
                crate::models::CreateCharacterInput {
                    project_id: project.id.clone(),
                    name: "Awa".into(),
                    description: Some("Jeune fille curieuse".into()),
                    visual_markers: Some("pagne indigo".into()),
                    ..Default::default()
                },
            )
            .unwrap();
            bible::update_project_bible(
                &connection,
                &paths,
                &project.id,
                UpdateProjectBibleInput {
                    tone: Some("Chaleureux".into()),
                    era: Some("Afrique précoloniale".into()),
                    palette: Some("or et indigo".into()),
                    style_preset_id: None,
                },
            )
            .unwrap();
            project
        };
        let manifest = split_text(
            Arc::clone(&db),
            &paths,
            ScriptSplitInput {
                project_id: project.id.clone(),
                provider_id: Some("script-test-split".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(manifest.episodes.len(), 6);
        assert_eq!(manifest.episodes[0].scenes.len(), 1);
        assert_eq!(manifest.episodes[0].scenes[0].lines.len(), 2);
        assert_eq!(
            manifest.episodes[0].scenes[0].lines[0]
                .speaker_name
                .as_deref(),
            Some("Awa")
        );
        assert!(manifest.episodes[0].estimated_duration_ms > 0);

        let payload = server.last_body.lock().unwrap().clone();
        let messages = payload["messages"].as_array().unwrap();
        let joined = messages
            .iter()
            .map(|m| m["content"].as_str().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("6 épisode"));
        assert!(joined.contains("Awa"));
        assert!(joined.contains("Afrique précoloniale"));
        assert!(payload.get("response_format").is_some());

        // Manual editing + manifest sync.
        let connection = db.lock().unwrap();
        let episode = &manifest.episodes[0];
        let scene = &episode.scenes[0];
        let updated = update_line(
            &connection,
            &paths,
            &scene.lines[0].id,
            UpdateLineInput {
                text: Some("Awa avance doucement vers le baobab.".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            updated.episodes[0].scenes[0].lines[0].text,
            "Awa avance doucement vers le baobab."
        );
        let manifest_json =
            std::fs::read_to_string(paths.project_dir(&project.id).join("manifest.json")).unwrap();
        assert!(manifest_json.contains("Awa avance doucement vers le baobab."));

        let created_scene = create_scene(
            &connection,
            &paths,
            CreateSceneInput {
                episode_id: episode.id.clone(),
                title: "Scène ajoutée".into(),
                description: Some("La nuit tombe.".into()),
            },
        )
        .unwrap();
        assert_eq!(created_scene.episodes[0].scenes.len(), 2);
        let scene_ids: Vec<String> = created_scene.episodes[0]
            .scenes
            .iter()
            .map(|scene| scene.id.clone())
            .collect();
        let reordered = reorder_scenes(
            &connection,
            &paths,
            &episode.id,
            &[scene_ids[1].clone(), scene_ids[0].clone()],
        )
        .unwrap();
        assert_eq!(reordered.episodes[0].scenes[0].title, "Scène ajoutée");

        let line_ids: Vec<String> = reordered.episodes[0]
            .scenes
            .iter()
            .flat_map(|scene| scene.lines.iter().map(|line| line.id.clone()))
            .collect();
        let reversed: Vec<String> = line_ids.iter().rev().cloned().collect();
        let reordered_lines = reorder_lines(&connection, &paths, &episode.id, &reversed).unwrap();
        assert_eq!(
            reordered_lines.episodes[0]
                .scenes
                .iter()
                .flat_map(|scene| scene.lines.iter())
                .map(|line| line.id.clone())
                .collect::<Vec<_>>(),
            reversed
        );

        delete_line(&connection, &paths, &reversed[0]).unwrap();
        delete_scene(&connection, &paths, &scene_ids[1]).unwrap();
        unsafe {
            std::env::remove_var(env_var_name("script-test-split"));
        }
    }

    #[tokio::test]
    #[ignore = "requires a real FreeLLMAPI key in STORY_CREATOR_API_KEY_FREELLMAPI"]
    async fn real_freellmapi_script_split_smoke_test() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Conte réel".into(),
                source_text: Some(
                    "Un matin, Awa découvre un baobab qui parle au bord du fleuve. Le baobab lui demande de retrouver trois graines d'or volées par le vent. Awa traverse la savane, aide un vieux pêcheur et retrouve les graines dans la case du chef. Elle les rend au baobab, qui fait tomber une pluie douce sur tout le village. Les habitants dansent jusqu'au soir et promettent de protéger l'arbre pour toujours.".into(),
                ),
                ..Default::default()
            },
        )
        .unwrap();
        bible::create_character(
            &connection,
            &paths,
            crate::models::CreateCharacterInput {
                project_id: project.id.clone(),
                name: "Awa".into(),
                description: Some("Jeune fille curieuse".into()),
                visual_markers: Some("pagne indigo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        bible::update_project_bible(
            &connection,
            &paths,
            &project.id,
            UpdateProjectBibleInput {
                tone: Some("Conte oral chaleureux".into()),
                era: Some("Afrique précoloniale".into()),
                palette: Some("or et indigo".into()),
                style_preset_id: Some("style-african-cinematic".into()),
            },
        )
        .unwrap();
        let db = Arc::new(Mutex::new(connection));
        let manifest = split_text(
            Arc::clone(&db),
            &paths,
            ScriptSplitInput {
                project_id: project.id.clone(),
                provider_id: Some("freellmapi".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(!manifest.episodes.is_empty());
        assert!(!manifest.episodes[0].scenes.is_empty());
        assert!(!manifest.episodes[0].scenes[0].lines.is_empty());
        assert!(manifest.episodes[0].estimated_duration_ms > 0);
        let connection = db.lock().unwrap();
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM episodes WHERE project_id = ?1",
                params![project.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count as usize, manifest.episodes.len());
        let manifest_json =
            std::fs::read_to_string(paths.project_dir(&project.id).join("manifest.json")).unwrap();
        assert!(manifest_json.contains(&manifest.episodes[0].title));
    }

    #[tokio::test]
    async fn regenerates_single_line_with_llm() {
        let server = MockServer::start(Arc::new(|_payload| {
            "\"Awa contemple le fleuve silencieux.\"".to_string()
        }));
        let (_dir, db, paths) = setup_with_provider(&server.base_url, "script-test-regen");
        let project = {
            let connection = db.lock().unwrap();
            let project = create_project(
                &connection,
                &paths,
                CreateProjectInput {
                    name: "Régénération".into(),
                    ..Default::default()
                },
            )
            .unwrap();
            let timestamp = now();
            connection
                .execute(
                    "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-r', ?1, 1, 'Épisode', ?2, ?2)",
                    params![project.id, timestamp],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-r', 'ep-r', 1, 'Scène', 'Awa au fleuve', ?1, ?1)",
                    params![timestamp],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-r', 'ep-r', 'sc-r', 1, 'Awa regarde le fleuve.', 3000, ?1, ?1)",
                    params![timestamp],
                )
                .unwrap();
            project
        };
        let manifest = regenerate_line(
            Arc::clone(&db),
            &paths,
            "li-r",
            RegenerateLineInput {
                provider_id: Some("script-test-regen".into()),
                instructions: Some("Plus poétique".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            manifest.episodes[0].scenes[0].lines[0].text,
            "Awa contemple le fleuve silencieux."
        );
        let payload = server.last_body.lock().unwrap().clone();
        let prompt = payload["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(prompt.contains("Awa regarde le fleuve."));
        assert!(prompt.contains("Plus poétique"));
        unsafe {
            std::env::remove_var(env_var_name("script-test-regen"));
        }
        let _ = project;
    }
}
