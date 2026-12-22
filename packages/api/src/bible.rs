use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::models::{
    Character, CreateCharacterInput, ProjectBible, UpdateCharacterInput, UpdateProjectBibleInput,
};
use crate::presets;
use crate::prompts;
use crate::storage::{self, StoragePaths};

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn validate_name(value: &str, label: &str, max: usize) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} doit contenir 1 à {max} caractères"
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

fn character_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Character> {
    Ok(Character {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        visual_markers: row.get(4)?,
        voice_profile_id: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

const CHARACTER_COLUMNS: &str =
    "id, project_id, name, description, visual_markers, voice_profile_id, created_at, updated_at";

pub fn list_characters(connection: &Connection, project_id: &str) -> ApiResult<Vec<Character>> {
    storage::get_project(connection, project_id)?;
    let sql = format!(
        "SELECT {CHARACTER_COLUMNS} FROM characters WHERE project_id = ?1 ORDER BY name ASC, created_at ASC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![project_id], character_from_row)?;
    let mut characters = Vec::new();
    for row in rows {
        characters.push(row?);
    }
    Ok(characters)
}

pub fn get_character(connection: &Connection, id: &str) -> ApiResult<Character> {
    let sql = format!("SELECT {CHARACTER_COLUMNS} FROM characters WHERE id = ?1");
    connection
        .query_row(&sql, params![id], character_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Character '{id}' not found")))
}

fn validate_voice_profile(
    connection: &Connection,
    voice_profile_id: Option<&str>,
) -> ApiResult<Option<String>> {
    match voice_profile_id {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                presets::get_voice_profile(connection, trimmed)?;
                Ok(Some(trimmed.to_string()))
            }
        }
        None => Ok(None),
    }
}

pub fn create_character(
    connection: &Connection,
    paths: &StoragePaths,
    input: CreateCharacterInput,
) -> ApiResult<Character> {
    storage::get_project(connection, &input.project_id)?;
    let name = validate_name(&input.name, "Le nom du personnage", 120)?;
    let description = validate_optional(input.description, "La description", 2000)?;
    let visual_markers = validate_optional(input.visual_markers, "Les marqueurs visuels", 2000)?;
    let voice_profile_id = validate_voice_profile(connection, input.voice_profile_id.as_deref())?;
    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    connection.execute(
        "INSERT INTO characters (id, project_id, name, description, visual_markers, voice_profile_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![
            id,
            input.project_id,
            name,
            description,
            visual_markers,
            voice_profile_id,
            timestamp
        ],
    )?;
    prompts::refresh_project_storyboard_prompts(connection, &input.project_id)?;
    storage::sync_project_manifest(connection, paths, &input.project_id)?;
    get_character(connection, &id)
}

pub fn update_character(
    connection: &Connection,
    paths: &StoragePaths,
    id: &str,
    input: UpdateCharacterInput,
) -> ApiResult<Character> {
    let current = get_character(connection, id)?;
    let name = match input.name {
        Some(value) => validate_name(&value, "Le nom du personnage", 120)?,
        None => current.name,
    };
    let description = match input.description {
        Some(value) => validate_optional(Some(value), "La description", 2000)?,
        None => current.description,
    };
    let visual_markers = match input.visual_markers {
        Some(value) => validate_optional(Some(value), "Les marqueurs visuels", 2000)?,
        None => current.visual_markers,
    };
    let voice_profile_id = match input.voice_profile_id {
        Some(value) => validate_voice_profile(connection, Some(&value))?,
        None => current.voice_profile_id,
    };
    connection.execute(
        "UPDATE characters SET name = ?1, description = ?2, visual_markers = ?3, voice_profile_id = ?4, updated_at = ?5 WHERE id = ?6",
        params![
            name,
            description,
            visual_markers,
            voice_profile_id,
            now(),
            id
        ],
    )?;
    prompts::refresh_project_storyboard_prompts(connection, &current.project_id)?;
    storage::sync_project_manifest(connection, paths, &current.project_id)?;
    get_character(connection, id)
}

pub fn delete_character(connection: &Connection, paths: &StoragePaths, id: &str) -> ApiResult<()> {
    let current = get_character(connection, id)?;
    connection.execute("DELETE FROM characters WHERE id = ?1", params![id])?;
    prompts::refresh_project_storyboard_prompts(connection, &current.project_id)?;
    storage::sync_project_manifest(connection, paths, &current.project_id)?;
    Ok(())
}

pub fn get_project_bible(connection: &Connection, project_id: &str) -> ApiResult<ProjectBible> {
    let project = storage::get_project(connection, project_id)?;
    let style_preset = match project.style_preset_id.as_deref() {
        Some(style_id) => presets::get_style(connection, style_id).ok(),
        None => None,
    };
    let characters = list_characters(connection, project_id)?;
    let locations = presets::list_locations(connection, Some(project_id))?;
    Ok(ProjectBible {
        project,
        style_preset,
        characters,
        locations,
    })
}

pub fn update_project_bible(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    input: UpdateProjectBibleInput,
) -> ApiResult<ProjectBible> {
    let mut project = storage::get_project(connection, project_id)?;
    if let Some(tone) = input.tone {
        project.tone = validate_optional(Some(tone), "Le ton narratif", 500)?;
    }
    if let Some(era) = input.era {
        project.era = validate_optional(Some(era), "L'époque", 500)?;
    }
    if let Some(palette) = input.palette {
        project.palette = validate_optional(Some(palette), "La palette", 500)?;
    }
    if let Some(style_preset_id) = input.style_preset_id {
        let trimmed = style_preset_id.trim();
        if trimmed.is_empty() {
            project.style_preset_id = None;
        } else {
            presets::get_style(connection, trimmed)?;
            project.style_preset_id = Some(trimmed.to_string());
        }
    }
    project.updated_at = now();
    connection.execute(
        "UPDATE projects SET tone = ?1, era = ?2, palette = ?3, style_preset_id = ?4, updated_at = ?5 WHERE id = ?6",
        params![
            project.tone,
            project.era,
            project.palette,
            project.style_preset_id,
            project.updated_at,
            project.id
        ],
    )?;
    prompts::refresh_project_storyboard_prompts(connection, project_id)?;
    storage::sync_project_manifest(connection, paths, project_id)?;
    get_project_bible(connection, project_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use tempfile::tempdir;

    #[test]
    fn bible_crud_validation_and_update() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Bible".into(),
                ..Default::default()
            },
        )
        .unwrap();

        let character = create_character(
            &connection,
            &paths,
            CreateCharacterInput {
                project_id: project.id.clone(),
                name: "Awa".into(),
                description: Some("Jeune fille curieuse".into()),
                visual_markers: Some("tresses ornées, pagne indigo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(character.name, "Awa");

        let bible = update_project_bible(
            &connection,
            &paths,
            &project.id,
            UpdateProjectBibleInput {
                tone: Some("Conte oral chaleureux".into()),
                era: Some("Afrique précoloniale".into()),
                palette: Some("or, indigo, terre cuite".into()),
                style_preset_id: Some("style-african-cinematic".into()),
            },
        )
        .unwrap();
        assert_eq!(bible.project.tone.as_deref(), Some("Conte oral chaleureux"));
        assert_eq!(
            bible.style_preset.as_ref().unwrap().id,
            "style-african-cinematic"
        );
        assert_eq!(bible.characters.len(), 1);

        let updated = update_character(
            &connection,
            &paths,
            &character.id,
            UpdateCharacterInput {
                visual_markers: Some("cheveux tressés argentés".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            updated.visual_markers.as_deref(),
            Some("cheveux tressés argentés")
        );
        delete_character(&connection, &paths, &character.id).unwrap();
        assert!(list_characters(&connection, &project.id)
            .unwrap()
            .is_empty());

        let invalid = create_character(
            &connection,
            &paths,
            CreateCharacterInput {
                project_id: "missing-project".into(),
                name: "X".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "NOT_FOUND");
    }
}
