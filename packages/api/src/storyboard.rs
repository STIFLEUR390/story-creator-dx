use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::ai_http::DEFAULT_RETRY_BASE_MS;
use crate::error::{ApiError, ApiResult};
use crate::images;
use crate::models::{
    ImageBatchInput, PromptBuildInput, RegenerateShotImageInput, StoryboardResult, StoryboardShot,
    UpdateShotInput,
};
use crate::prompts::{self, hash_prompt};
use crate::script::estimate_duration_ms;
use crate::storage::{self, StoragePaths};

const SHOT_MS: f64 = 3600.0;
type ShotInsert = (
    String,
    String,
    String,
    i64,
    i64,
    i64,
    String,
    String,
    String,
);

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn shot_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoryboardShot> {
    let image_asset_id: Option<String> = row.get(11)?;
    let prompt_hash: String = row.get(10)?;
    let image_generated_prompt_hash: Option<String> = row.get(13)?;
    Ok(StoryboardShot {
        id: row.get(0)?,
        episode_id: row.get(1)?,
        scene_id: row.get(2)?,
        scene_title: row.get(3)?,
        position: row.get(4)?,
        start_ms: row.get(5)?,
        end_ms: row.get(6)?,
        duration_ms: row.get(7)?,
        description: row.get(8)?,
        prompt: row.get(9)?,
        prompt_hash: prompt_hash.clone(),
        image_asset_id: image_asset_id.clone(),
        image_path: row.get(12)?,
        needs_regeneration: image_asset_id.is_some()
            && image_generated_prompt_hash.as_deref() != Some(prompt_hash.as_str()),
        image_generated_prompt_hash,
        crop_focus_x: row.get(14)?,
        crop_focus_y: row.get(15)?,
        review_status: row.get(16)?,
        review_flags: serde_json::from_str(&row.get::<_, String>(17)?).unwrap_or_default(),
        created_at: row.get(18)?,
        updated_at: row.get(19)?,
    })
}

const SHOT_SELECT: &str = "SELECT s.id, s.episode_id, s.scene_id, sc.title, s.position, s.start_ms, s.end_ms, s.duration_ms, s.description, s.prompt, s.prompt_hash, s.image_asset_id, a.relative_path, s.image_generated_prompt_hash, s.crop_focus_x, s.crop_focus_y, s.review_status, s.review_flags_json, s.created_at, s.updated_at FROM storyboard_shots s LEFT JOIN scenes sc ON s.scene_id = sc.id LEFT JOIN assets a ON s.image_asset_id = a.id";

pub fn canonical_shot_image_relative(episode_number: i64, shot_position: i64) -> String {
    format!("media/img/{episode_number:02}-{shot_position:02}.png")
}

fn episode_project(connection: &Connection, episode_id: &str) -> ApiResult<String> {
    connection
        .query_row(
            "SELECT project_id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))
}

pub fn get_storyboard(connection: &Connection, episode_id: &str) -> ApiResult<StoryboardResult> {
    episode_project(connection, episode_id)?;
    let sql =
        format!("{SHOT_SELECT} WHERE s.episode_id = ?1 ORDER BY s.position ASC, s.created_at ASC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![episode_id], shot_from_row)?;
    let mut shots = Vec::new();
    for row in rows {
        shots.push(row?);
    }
    let total_duration_ms = shots.iter().map(|shot| shot.duration_ms).sum();
    Ok(StoryboardResult {
        episode_id: episode_id.to_string(),
        total_duration_ms,
        image_count: shots.len(),
        shots,
    })
}

fn get_shot(connection: &Connection, shot_id: &str) -> ApiResult<StoryboardShot> {
    let sql = format!("{SHOT_SELECT} WHERE s.id = ?1");
    connection
        .query_row(&sql, params![shot_id], shot_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Shot '{shot_id}' not found")))
}

struct SceneInput {
    id: String,
    description: String,
    duration_ms: i64,
    lines: Vec<SceneLine>,
}

struct SceneLine {
    text: String,
    start_ms: i64,
    end_ms: i64,
}

fn episode_scenes_with_lines(
    connection: &Connection,
    episode_id: &str,
) -> ApiResult<Vec<SceneInput>> {
    let mut scenes: Vec<(String, String, String)> = {
        let mut statement = connection.prepare(
            "SELECT id, title, COALESCE(NULLIF(description, ''), title) FROM scenes WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![episode_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    if scenes.is_empty() {
        return Err(ApiError::validation(
            "L'épisode ne contient aucune scène : générez ou ajoutez des scènes avant le storyboard",
        ));
    }
    let lines: Vec<(String, Option<String>, Option<i64>)> = {
        let mut statement = connection.prepare(
            "SELECT text, scene_id, duration_ms FROM lines WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![episode_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    if lines.is_empty() {
        return Err(ApiError::validation(
            "L'épisode ne contient aucune ligne de narration",
        ));
    }
    let first_scene_id = scenes[0].0.clone();
    let mut scene_lines: Vec<Vec<(String, i64)>> = vec![Vec::new(); scenes.len()];
    for (text, scene_id, duration_ms) in lines {
        let target_scene = scene_id.as_deref().unwrap_or(&first_scene_id);
        let index = scenes
            .iter()
            .position(|(id, ..)| id == target_scene)
            .unwrap_or(0);
        let duration = duration_ms
            .unwrap_or_else(|| estimate_duration_ms(&text))
            .max(1);
        scene_lines[index].push((text, duration));
    }
    let mut result = Vec::new();
    for (index, (id, _title, description)) in scenes.drain(..).enumerate() {
        let mut cursor = 0i64;
        let mut lines = Vec::new();
        for (text, duration) in scene_lines[index].drain(..) {
            let start = cursor;
            let end = cursor + duration;
            cursor = end;
            lines.push(SceneLine {
                text,
                start_ms: start,
                end_ms: end,
            });
        }
        let duration_ms = cursor;
        result.push(SceneInput {
            id,
            description,
            duration_ms,
            lines,
        });
    }
    Ok(result)
}

fn allocate_counts(scenes: &[SceneInput], total_images: usize) -> Vec<usize> {
    let scene_count = scenes.len();
    let mut counts = vec![0usize; scene_count];
    if total_images == 0 || scene_count == 0 {
        return counts;
    }
    let total_duration: i64 = scenes.iter().map(|scene| scene.duration_ms.max(1)).sum();
    if total_images <= scene_count {
        let mut order: Vec<usize> = (0..scene_count).collect();
        order.sort_by(|&a, &b| {
            scenes[b]
                .duration_ms
                .cmp(&scenes[a].duration_ms)
                .then(a.cmp(&b))
        });
        for index in order.into_iter().take(total_images) {
            counts[index] = 1;
        }
        return counts;
    }
    for count in counts.iter_mut() {
        *count = 1;
    }
    let remaining = total_images - scene_count;
    let mut remainders: Vec<(usize, f64)> = Vec::new();
    let mut distributed = 0usize;
    for (index, scene) in scenes.iter().enumerate() {
        let quota = remaining as f64 * scene.duration_ms.max(1) as f64 / total_duration as f64;
        let extra = quota.floor() as usize;
        counts[index] += extra;
        distributed += extra;
        remainders.push((index, quota - extra as f64));
    }
    remainders.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    let mut leftover = remaining - distributed;
    let mut cursor = 0;
    while leftover > 0 {
        counts[remainders[cursor % scene_count].0] += 1;
        leftover -= 1;
        cursor += 1;
    }
    counts
}

fn shot_window(scene_duration: i64, shot_count: usize, shot_index: usize) -> (i64, i64) {
    let start = ((shot_index as i64) * scene_duration) / (shot_count as i64).max(1);
    let end = if shot_index + 1 == shot_count {
        scene_duration
    } else {
        (((shot_index + 1) as i64) * scene_duration) / (shot_count as i64).max(1)
    };
    (start, end.max(start))
}

fn shot_description(scene: &SceneInput, shot_count: usize, shot_index: usize) -> String {
    let (start, end) = shot_window(scene.duration_ms.max(1), shot_count, shot_index);
    let excerpt = scene
        .lines
        .iter()
        .filter(|line| line.end_ms > start && line.start_ms < end)
        .map(|line| line.text.trim().to_string())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let excerpt: String = excerpt.chars().take(320).collect();
    let mut description = scene.description.trim().to_string();
    description.push_str(&format!(
        " Plan {}/{} de la scène.",
        shot_index + 1,
        shot_count
    ));
    if !excerpt.is_empty() {
        description.push_str(&format!(" Narration : {excerpt}"));
    }
    description
}

fn build_shot_prompt(
    connection: &Connection,
    project_id: &str,
    description: &str,
) -> ApiResult<String> {
    let project = storage::get_project(connection, project_id)?;
    let style_id = match project.style_preset_id.as_deref() {
        Some(style_id) => Some(style_id.to_string()),
        None => connection
            .query_row(
                "SELECT id FROM style_presets WHERE is_builtin = 1 ORDER BY created_at ASC LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?,
    };
    let result = prompts::build_image_prompt(
        connection,
        PromptBuildInput {
            project_id: project_id.to_string(),
            style_preset_id: style_id,
            description: description.to_string(),
            character_ids: None,
            location_id: None,
            extra_instructions: None,
        },
    )?;
    Ok(result.prompt)
}

pub fn generate_storyboard(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<StoryboardResult> {
    let project_id = episode_project(connection, episode_id)?;
    let scenes = episode_scenes_with_lines(connection, episode_id)?;
    let total_duration: i64 = scenes.iter().map(|scene| scene.duration_ms).sum();
    if total_duration <= 0 {
        return Err(ApiError::validation(
            "Aucune durée audio disponible pour calculer le storyboard",
        ));
    }
    let image_count = ((total_duration as f64) / SHOT_MS).ceil() as usize;
    if image_count == 0 || image_count > 500 {
        return Err(ApiError::validation(format!(
            "Nombre d'images de storyboard invalide: {image_count}"
        )));
    }
    let counts = allocate_counts(&scenes, image_count);
    let timestamp = now();
    let mut scene_cursor = 0i64;
    let mut shot_position = 1i64;
    let mut insert_values: Vec<ShotInsert> = Vec::new();

    for (scene_index, scene) in scenes.iter().enumerate() {
        let count = counts[scene_index];
        let scene_start = scene_cursor;
        scene_cursor += scene.duration_ms;
        for shot_index in 0..count {
            let (relative_start, relative_end) =
                shot_window(scene.duration_ms.max(1), count, shot_index);
            let start_ms = scene_start + relative_start;
            let end_ms = scene_start + relative_end;
            let description = shot_description(scene, count, shot_index);
            let prompt = build_shot_prompt(connection, &project_id, &description)?;
            let prompt_hash = hash_prompt(&prompt);
            insert_values.push((
                Uuid::new_v4().to_string(),
                episode_id.to_string(),
                scene.id.clone(),
                shot_position,
                start_ms,
                end_ms,
                description,
                prompt,
                prompt_hash,
            ));
            shot_position += 1;
        }
    }

    let transaction = connection.unchecked_transaction()?;
    transaction.execute(
        "DELETE FROM storyboard_shots WHERE episode_id = ?1",
        params![episode_id],
    )?;
    for (id, ep_id, scene_id, position, start_ms, end_ms, description, prompt, prompt_hash) in
        insert_values
    {
        transaction.execute(
            "INSERT INTO storyboard_shots (id, episode_id, scene_id, position, start_ms, end_ms, duration_ms, description, prompt, prompt_hash, crop_focus_x, crop_focus_y, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0.5, 0.5, ?11, ?11)",
            params![
                id,
                ep_id,
                scene_id,
                position,
                start_ms,
                end_ms,
                end_ms - start_ms,
                description,
                prompt,
                prompt_hash,
                timestamp
            ],
        )?;
    }
    transaction.commit()?;
    prompts::refresh_project_storyboard_prompts(connection, &project_id)?;
    storage::sync_project_manifest(connection, paths, &project_id)?;
    get_storyboard(connection, episode_id)
}

pub fn recompute_scene_shots(connection: &Connection, scene_id: &str) -> ApiResult<()> {
    let info: Option<(String, String, String, String)> = connection
        .query_row(
            "SELECT e.project_id, e.id, sc.title, COALESCE(NULLIF(sc.description, ''), sc.title) FROM scenes sc JOIN episodes e ON sc.episode_id = e.id WHERE sc.id = ?1",
            params![scene_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((project_id, episode_id, _scene_title, scene_description)) = info else {
        return Ok(());
    };
    let shot_ids: Vec<String> = {
        let mut statement = connection.prepare(
            "SELECT id FROM storyboard_shots WHERE scene_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![scene_id], |row| row.get(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        ids
    };
    if shot_ids.is_empty() {
        return Ok(());
    }
    let scene_lines_raw: Vec<(String, Option<i64>)> = {
        let mut statement = connection.prepare(
            "SELECT text, duration_ms FROM lines WHERE scene_id = ?1 AND episode_id = ?2 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![scene_id, episode_id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    let mut lines = Vec::new();
    let mut cursor = 0i64;
    for (text, duration_ms) in scene_lines_raw {
        let duration = duration_ms
            .unwrap_or_else(|| estimate_duration_ms(&text))
            .max(1);
        lines.push(SceneLine {
            text,
            start_ms: cursor,
            end_ms: cursor + duration,
        });
        cursor += duration;
    }
    let scene = SceneInput {
        id: scene_id.to_string(),
        description: scene_description,
        duration_ms: cursor.max(1),
        lines,
    };
    let timestamp = now();
    let count = shot_ids.len();
    for (index, shot_id) in shot_ids.iter().enumerate() {
        let description = shot_description(&scene, count, index);
        let prompt = build_shot_prompt(connection, &project_id, &description)?;
        let prompt_hash = hash_prompt(&prompt);
        connection.execute(
            "UPDATE storyboard_shots SET description = ?1, prompt = ?2, prompt_hash = ?3, review_status = 'pending', review_flags_json = '[]', updated_at = ?4 WHERE id = ?5",
            params![description, prompt, prompt_hash, timestamp, shot_id],
        )?;
    }
    prompts::refresh_project_storyboard_prompts(connection, &project_id)?;
    Ok(())
}

pub fn update_shot(
    connection: &Connection,
    paths: &StoragePaths,
    shot_id: &str,
    input: UpdateShotInput,
) -> ApiResult<StoryboardResult> {
    let shot = get_shot(connection, shot_id)?;
    let project_id = episode_project(connection, &shot.episode_id)?;
    let description = match input.description {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(ApiError::validation(
                    "La description du plan ne peut pas être vide",
                ));
            }
            if trimmed.chars().count() > 4000 {
                return Err(ApiError::validation(
                    "La description du plan ne peut pas dépasser 4000 caractères",
                ));
            }
            Some(trimmed.to_string())
        }
        None => None,
    };
    let prompt = match input.prompt {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                return Err(ApiError::validation("Le prompt ne peut pas être vide"));
            }
            if trimmed.chars().count() > 8000 {
                return Err(ApiError::validation(
                    "Le prompt ne peut pas dépasser 8000 caractères",
                ));
            }
            Some(trimmed.to_string())
        }
        None => None,
    };
    let crop_x = input.crop_focus_x.unwrap_or(shot.crop_focus_x);
    let crop_y = input.crop_focus_y.unwrap_or(shot.crop_focus_y);
    if !crop_x.is_finite()
        || !(0.0..=1.0).contains(&crop_x)
        || !crop_y.is_finite()
        || !(0.0..=1.0).contains(&crop_y)
    {
        return Err(ApiError::validation(
            "Le focus de recadrage doit être compris entre 0 et 1",
        ));
    }

    let final_description = description.clone().unwrap_or(shot.description.clone());
    let final_prompt = match prompt {
        Some(prompt) => prompt,
        None => {
            if description.is_some() {
                build_shot_prompt(connection, &project_id, &final_description)?
            } else {
                shot.prompt.clone()
            }
        }
    };
    let prompt_hash = hash_prompt(&final_prompt);
    let prompt_or_description_changed =
        final_prompt != shot.prompt || final_description != shot.description;
    if prompt_or_description_changed {
        connection.execute(
            "UPDATE storyboard_shots SET description = ?1, prompt = ?2, prompt_hash = ?3, crop_focus_x = ?4, crop_focus_y = ?5, review_status = 'pending', review_flags_json = '[]', updated_at = ?6 WHERE id = ?7",
            params![
                final_description,
                final_prompt,
                prompt_hash,
                crop_x,
                crop_y,
                now(),
                shot_id
            ],
        )?;
    } else {
        connection.execute(
            "UPDATE storyboard_shots SET description = ?1, prompt = ?2, prompt_hash = ?3, crop_focus_x = ?4, crop_focus_y = ?5, updated_at = ?6 WHERE id = ?7",
            params![
                final_description,
                final_prompt,
                prompt_hash,
                crop_x,
                crop_y,
                now(),
                shot_id
            ],
        )?;
    }
    storage::sync_project_manifest(connection, paths, &project_id)?;
    get_storyboard(connection, &shot.episode_id)
}

pub fn regenerate_shot_prompt(
    connection: &Connection,
    paths: &StoragePaths,
    shot_id: &str,
) -> ApiResult<StoryboardResult> {
    let shot = get_shot(connection, shot_id)?;
    let project_id = episode_project(connection, &shot.episode_id)?;
    let description = if shot.description.trim().is_empty() {
        shot.scene_title
            .clone()
            .unwrap_or_else(|| "Scène".to_string())
    } else {
        shot.description.clone()
    };
    let prompt = build_shot_prompt(connection, &project_id, &description)?;
    let prompt_hash = hash_prompt(&prompt);
    connection.execute(
        "UPDATE storyboard_shots SET description = ?1, prompt = ?2, prompt_hash = ?3, review_status = 'pending', review_flags_json = '[]', updated_at = ?4 WHERE id = ?5",
        params![description, prompt, prompt_hash, now(), shot_id],
    )?;
    storage::sync_project_manifest(connection, paths, &project_id)?;
    get_storyboard(connection, &shot.episode_id)
}

pub async fn regenerate_shot_image(
    db: Arc<Mutex<Connection>>,
    paths: &StoragePaths,
    client: &reqwest::Client,
    shot_id: &str,
    input: RegenerateShotImageInput,
) -> ApiResult<StoryboardResult> {
    let (
        project_id,
        episode_id,
        episode_number,
        shot_position,
        prompt,
        initial_prompt_hash,
        old_asset_id,
    ) = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        let shot = get_shot(&connection, shot_id)?;
        let project_id = episode_project(&connection, &shot.episode_id)?;
        let episode_number: i64 = connection.query_row(
            "SELECT number FROM episodes WHERE id = ?1",
            params![shot.episode_id],
            |row| row.get(0),
        )?;
        (
            project_id,
            shot.episode_id,
            episode_number,
            shot.position,
            shot.prompt,
            shot.prompt_hash,
            shot.image_asset_id,
        )
    };

    let batch = images::generate_images_batch(
        Arc::clone(&db),
        paths,
        client,
        ImageBatchInput {
            project_id: Some(project_id.clone()),
            provider_id: input.provider_id,
            model: input.model,
            prompts: vec![prompt],
            aspect_ratio: Some("9:16".into()),
            resolution: input.resolution.or(Some("1K".into())),
            response_format: Some("b64_json".into()),
            input_references: input.input_references,
        },
        DEFAULT_RETRY_BASE_MS,
    )
    .await?;
    let item = batch
        .items
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::internal("Réponse de génération d'image vide"))?;
    if !item.ok {
        return Err(ApiError::new(
            "IMAGE_GENERATION_FAILED",
            item.error
                .unwrap_or_else(|| "Échec de génération de l'image".to_string()),
        ));
    }
    let image = item
        .result
        .ok_or_else(|| ApiError::internal("Résultat d'image manquant"))?;
    let source_path = PathBuf::from(&image.path);
    let project_dir = paths.project_dir(&project_id);
    let relative_path = canonical_shot_image_relative(episode_number, shot_position);
    let target_path = project_dir.join(&relative_path);
    let connection = db
        .lock()
        .map_err(|_| ApiError::internal("Database lock poisoned"))?;
    let source_is_png = image.mime_type == "image/png";
    crate::binaries::ensure_png_file(&connection, &source_path, &target_path, source_is_png)?;
    let bytes = std::fs::metadata(&target_path)?.len() as i64;

    let timestamp = now();
    let new_asset_id = Uuid::new_v4().to_string();
    let old_relative_path: Option<String> = match old_asset_id.as_deref() {
        Some(asset_id) => connection
            .query_row(
                "SELECT relative_path FROM assets WHERE id = ?1",
                params![asset_id],
                |row| row.get(0),
            )
            .optional()?,
        None => None,
    };
    connection.execute(
        "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, hash, metadata_json, created_at, updated_at) VALUES (?1, ?2, ?3, 'image', ?4, 'image/png', ?5, ?6, ?7, ?8, ?8)",
        params![
            new_asset_id,
            project_id,
            episode_id,
            relative_path,
            bytes,
            image.cache_key,
            serde_json::json!({"shotId": shot_id, "promptHash": initial_prompt_hash}).to_string(),
            timestamp
        ],
    )?;
    connection.execute(
        "UPDATE storyboard_shots SET image_asset_id = ?1, image_generated_prompt_hash = ?2, review_status = 'pending', review_flags_json = '[]', updated_at = ?3 WHERE id = ?4",
        params![new_asset_id, initial_prompt_hash, timestamp, shot_id],
    )?;
    if let Some(old_asset_id) = old_asset_id {
        if old_asset_id != new_asset_id {
            connection.execute("DELETE FROM assets WHERE id = ?1", params![old_asset_id])?;
        }
    }
    if let Some(old_relative) = old_relative_path {
        if old_relative != relative_path && old_relative.starts_with("media/") {
            let old_path = project_dir.join(&old_relative);
            let _ = std::fs::remove_file(old_path);
        }
    }
    storage::sync_project_manifest(&connection, paths, &project_id)?;
    get_storyboard(&connection, &episode_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{
        CreateCharacterInput, CreateLocationInput, CreateProjectInput, ProviderModels,
        UpdateProjectBibleInput,
    };
    use crate::presets;
    use crate::script::estimate_duration_ms;
    use crate::storage::create_project;
    use base64::Engine;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    fn setup_episode() -> (tempfile::TempDir, Connection, StoragePaths, String, String) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Storyboard".into(),
                ..Default::default()
            },
        )
        .unwrap();
        crate::bible::create_character(
            &connection,
            &paths,
            CreateCharacterInput {
                project_id: project.id.clone(),
                name: "Awa".into(),
                description: Some("Jeune fille curieuse".into()),
                visual_markers: Some("pagne indigo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        presets::create_location(
            &connection,
            CreateLocationInput {
                project_id: project.id.clone(),
                name: "Village".into(),
                description: Some("Au bord du fleuve".into()),
                visual_markers: Some("baobab central".into()),
            },
        )
        .unwrap();
        crate::bible::update_project_bible(
            &connection,
            &paths,
            &project.id,
            UpdateProjectBibleInput {
                tone: Some("Chaleureux".into()),
                era: Some("Afrique précoloniale".into()),
                palette: Some("or et indigo".into()),
                style_preset_id: Some("style-african-cinematic".into()),
            },
        )
        .unwrap();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode 1', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        for (index, (scene_id, title, desc, duration)) in [
            ("sc-1", "Scène 1", "Awa marche vers le fleuve.", 4000i64),
            ("sc-2", "Scène 2", "Awa rencontre le sage.", 4000i64),
            ("sc-3", "Scène 3", "Le village célèbre.", 4000i64),
        ]
        .into_iter()
        .enumerate()
        {
            connection
                .execute(
                    "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES (?1, 'ep-1', ?2, ?3, ?4, ?5, ?5)",
                    params![scene_id, (index + 1) as i64, title, desc, timestamp],
                )
                .unwrap();
            for line_index in 0..1 {
                let text = format!("Ligne {line_index} de {scene_id}");
                let dur = if line_index == 0 {
                    duration
                } else {
                    duration / 2
                };
                connection
                    .execute(
                        "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES (?1, 'ep-1', ?2, ?3, ?4, ?5, ?6, ?6)",
                        params![
                            format!("li-{scene_id}-{line_index}"),
                            scene_id,
                            (index * 2 + line_index + 1) as i64,
                            text,
                            dur,
                            timestamp
                        ],
                    )
                    .unwrap();
            }
        }
        connection
            .execute(
                "UPDATE episodes SET estimated_duration_ms = 12000 WHERE id = 'ep-1'",
                [],
            )
            .unwrap();
        (dir, connection, paths, project.id, "ep-1".to_string())
    }

    #[test]
    fn storyboard_respects_audio_duration_mapping_and_bible_prompts() {
        let (_dir, connection, paths, _project_id, episode_id) = setup_episode();
        // Total audio duration = 12000 ms => N = ceil(12000 / 3600) = 4 images.
        let result = generate_storyboard(&connection, &paths, &episode_id).unwrap();
        assert_eq!(result.image_count, 4);
        assert_eq!(result.shots.len(), 4);
        assert_eq!(result.total_duration_ms, 12000);
        let mut cursor = 0;
        for shot in &result.shots {
            assert_eq!(shot.start_ms, cursor);
            cursor = shot.end_ms;
            assert_eq!(shot.end_ms - shot.start_ms, shot.duration_ms);
            assert!(shot.duration_ms > 0);
            assert!(shot.prompt.contains("peinture africaine cinématographique"));
            assert!(shot.prompt.contains("sans texte, sans filigrane"));
            assert!(shot.prompt.contains("Ton narratif : Chaleureux"));
            assert!(shot.prompt.contains("Awa"));
            assert!(shot.prompt.contains("Village"));
            assert!(!shot.needs_regeneration);
        }
        assert_eq!(cursor, 12000);
        assert!(result.shots.iter().all(|shot| shot.scene_id.is_some()));
        let scene_ids: std::collections::HashSet<_> = result
            .shots
            .iter()
            .filter_map(|shot| shot.scene_id.clone())
            .collect();
        assert_eq!(scene_ids.len(), 3);

        let manifest_json =
            std::fs::read_to_string(paths.project_dir(&_project_id).join("manifest.json")).unwrap();
        assert!(manifest_json.contains("storyboardShots") || manifest_json.contains("\"shots\""));
        let _ = estimate_duration_ms("test");
    }

    #[test]
    fn editing_shot_and_bible_updates_prompts_and_flags_images_stale() {
        let (_dir, connection, paths, project_id, episode_id) = setup_episode();
        let result = generate_storyboard(&connection, &paths, &episode_id).unwrap();
        let shot = &result.shots[0];
        // Simulate an image generated for the current prompt hash.
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, created_at, updated_at) VALUES ('asset-1', ?1, ?2, 'image', 'media/img/test.png', ?3, ?3)",
                params![project_id, episode_id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE storyboard_shots SET image_asset_id = 'asset-1', image_generated_prompt_hash = ?1 WHERE id = ?2",
                params![shot.prompt_hash, shot.id],
            )
            .unwrap();
        let fresh = get_storyboard(&connection, &episode_id).unwrap();
        assert!(!fresh.shots[0].needs_regeneration);

        // Editing the character sheet must refresh prompts and flag stale images.
        let character_id: String = connection
            .query_row(
                "SELECT id FROM characters WHERE project_id = ?1",
                params![project_id],
                |row| row.get(0),
            )
            .unwrap();
        crate::bible::update_character(
            &connection,
            &paths,
            &character_id,
            crate::models::UpdateCharacterInput {
                visual_markers: Some("pagne rouge étincelant".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let after_bible = get_storyboard(&connection, &episode_id).unwrap();
        assert!(after_bible.shots[0].needs_regeneration);
        assert!(after_bible.shots[0]
            .prompt
            .contains("pagne rouge étincelant"));

        // Manual prompt edit changes the hash and stays stale.
        let edited = update_shot(
            &connection,
            &paths,
            &shot.id,
            UpdateShotInput {
                prompt: Some("Un prompt personnalisé très précis".into()),
                crop_focus_x: Some(0.25),
                crop_focus_y: Some(0.75),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(edited.shots[0].prompt, "Un prompt personnalisé très précis");
        assert_eq!(edited.shots[0].crop_focus_x, 0.25);
        assert!(edited.shots[0].needs_regeneration);
        let regenerated = regenerate_shot_prompt(&connection, &paths, &shot.id).unwrap();
        assert!(regenerated.shots[0]
            .prompt
            .contains("pagne rouge étincelant"));
        assert_ne!(
            regenerated.shots[0].prompt,
            "Un prompt personnalisé très précis"
        );

        let invalid = update_shot(
            &connection,
            &paths,
            &shot.id,
            UpdateShotInput {
                crop_focus_x: Some(1.5),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "VALIDATION_ERROR");
    }

    struct MockImageServer {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl MockImageServer {
        fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_ref = Arc::clone(&stop);
            let handle = thread::spawn(move || {
                const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 0];
                let encoded = base64::engine::general_purpose::STANDARD.encode(PNG);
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
                                let body = json!({"data": [{"b64_json": encoded}]}).to_string();
                                let head = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(head.as_bytes());
                                let _ = stream.write_all(body.as_bytes());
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

    #[tokio::test]
    async fn regenerates_shot_image_saves_asset_and_is_no_longer_stale() {
        let server = MockImageServer::start();
        let (_dir, connection, paths, project_id, episode_id) = setup_episode();
        let var = crate::secrets::env_var_name("story-image");
        unsafe {
            std::env::set_var(&var, "image-key");
        }
        crate::providers::create_provider(
            &connection,
            crate::models::CreateProviderInput {
                id: Some("story-image".into()),
                name: "Image".into(),
                base_url: server.base_url.clone(),
                models: Some(ProviderModels {
                    image: vec!["image-model".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let result = generate_storyboard(&connection, &paths, &episode_id).unwrap();
        let shot = &result.shots[0];
        let db = Arc::new(Mutex::new(connection));
        let client = reqwest::Client::new();
        let updated = regenerate_shot_image(
            Arc::clone(&db),
            &paths,
            &client,
            &shot.id,
            RegenerateShotImageInput {
                provider_id: Some("story-image".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let image = &updated.shots[0];
        assert!(image.image_asset_id.is_some());
        assert!(!image.needs_regeneration);
        assert!(image
            .image_path
            .as_deref()
            .unwrap()
            .starts_with("media/img/"));
        assert!(image.image_path.as_deref().unwrap().ends_with("-01.png"));
        let connection = db.lock().unwrap();
        let asset_count: i64 = connection
            .query_row(
                "SELECT count(*) FROM assets WHERE project_id = ?1",
                params![project_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(asset_count, 1);
        unsafe {
            std::env::remove_var(&var);
        }
    }
}
