use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::models::{PromptBuildInput, PromptBuildResult, PromptReference};
use crate::{presets, storage};

pub fn hash_prompt(prompt: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prompt.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn element_fragment(
    kind: &str,
    name: &str,
    description: Option<&str>,
    visual_markers: Option<&str>,
) -> String {
    let mut parts = vec![format!("{kind} récurrent « {} »", name.trim())];
    if let Some(description) = description.map(str::trim).filter(|value| !value.is_empty()) {
        parts.push(description.to_string());
    }
    if let Some(markers) = visual_markers
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        parts.push(format!("marqueurs visuels stables : {markers}"));
    }
    format!("{}.", parts.join(" — "))
}

fn default_style_id(connection: &Connection, project_style_id: Option<&str>) -> ApiResult<String> {
    if let Some(style_id) = project_style_id {
        return Ok(style_id.to_string());
    }
    connection
        .query_row(
            "SELECT id FROM style_presets WHERE is_builtin = 1 ORDER BY created_at ASC LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found("Aucun preset de style disponible"))
}

pub fn build_image_prompt(
    connection: &Connection,
    input: PromptBuildInput,
) -> ApiResult<PromptBuildResult> {
    let description = input.description.trim();
    if description.is_empty() {
        return Err(ApiError::validation(
            "La description de la scène ne peut pas être vide",
        ));
    }
    if description.chars().count() > 4000 {
        return Err(ApiError::validation(
            "La description de la scène ne peut pas dépasser 4000 caractères",
        ));
    }
    let extra_instructions = input
        .extra_instructions
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);

    let project = storage::get_project(connection, &input.project_id)?;
    let style_id = match input.style_preset_id {
        Some(style_id) => style_id,
        None => default_style_id(connection, project.style_preset_id.as_deref())?,
    };
    let style = presets::get_style(connection, &style_id)?;

    let mut characters = Vec::new();
    {
        let mut statement = connection.prepare(
            "SELECT id, name, description, visual_markers FROM characters WHERE project_id = ?1 ORDER BY name ASC, id ASC",
        )?;
        let rows = statement.query_map(params![project.id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        for row in rows {
            characters.push(row?);
        }
    }
    if let Some(selected_ids) = input.character_ids {
        let mut selected: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
        for id in selected_ids {
            let found = characters
                .iter()
                .find(|(character_id, ..)| character_id == &id)
                .cloned()
                .ok_or_else(|| {
                    ApiError::validation(format!(
                        "Le personnage '{id}' n'appartient pas au projet '{}'",
                        project.id
                    ))
                })?;
            if !selected.iter().any(|(existing_id, ..)| existing_id == &id) {
                selected.push(found);
            }
        }
        selected.sort_by(|left, right| left.1.cmp(&right.1).then(left.0.cmp(&right.0)));
        characters = selected;
    }

    let character_refs: Vec<PromptReference> = characters
        .iter()
        .map(|(id, name, description, markers)| PromptReference {
            id: id.clone(),
            name: name.clone(),
            fragment: element_fragment(
                "Personnage",
                name,
                description.as_deref(),
                markers.as_deref(),
            ),
        })
        .collect();

    let has_explicit_location = input.location_id.is_some();
    let location_refs: Vec<PromptReference> = match input.location_id.as_deref() {
        Some(location_id) => {
            let location = presets::get_location(connection, location_id)?;
            if location.project_id != project.id {
                return Err(ApiError::validation(format!(
                    "Le lieu '{location_id}' n'appartient pas au projet '{}'",
                    project.id
                )));
            }
            vec![PromptReference {
                id: location.id.clone(),
                name: location.name.clone(),
                fragment: element_fragment(
                    "Lieu",
                    &location.name,
                    location.description.as_deref(),
                    location.visual_markers.as_deref(),
                ),
            }]
        }
        None => presets::list_locations(connection, Some(&project.id))?
            .into_iter()
            .map(|location| PromptReference {
                id: location.id.clone(),
                name: location.name.clone(),
                fragment: element_fragment(
                    "Lieu",
                    &location.name,
                    location.description.as_deref(),
                    location.visual_markers.as_deref(),
                ),
            })
            .collect(),
    };

    let mut sections = vec![
        style.prompt_prefix.trim().to_string(),
        description.to_string(),
    ];
    if let Some(tone) = project
        .tone
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sections.push(format!("Ton narratif : {tone}."));
    }
    if let Some(era) = project
        .era
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sections.push(format!("Époque : {era}."));
    }
    if let Some(palette) = project
        .palette
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        sections.push(format!("Palette : {palette}."));
    }
    for reference in &character_refs {
        sections.push(reference.fragment.clone());
    }
    for location in &location_refs {
        sections.push(location.fragment.clone());
    }
    sections.push(
        "Composition verticale 9:16, sujet centré dans la zone sûre, arrière-plan lisible, éclairage cohérent."
            .to_string(),
    );
    if let Some(extra) = extra_instructions {
        sections.push(extra);
    }
    sections.push(style.prompt_suffix.trim().to_string());

    let location_ref = if has_explicit_location {
        location_refs.first().cloned()
    } else {
        None
    };
    Ok(PromptBuildResult {
        prompt: sections
            .into_iter()
            .filter(|section| !section.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        style_preset_id: style.id,
        style_name: style.name,
        characters: character_refs,
        location: location_ref,
    })
}

pub fn refresh_project_storyboard_prompts(
    connection: &Connection,
    project_id: &str,
) -> ApiResult<usize> {
    let project = storage::get_project(connection, project_id)?;
    let style_id = default_style_id(connection, project.style_preset_id.as_deref())?;

    let shots: Vec<(String, String, String)> = {
        let mut statement = connection.prepare(
            "SELECT s.id, s.description, COALESCE(sc.description, sc.title, s.description) FROM storyboard_shots s JOIN episodes e ON s.episode_id = e.id LEFT JOIN scenes sc ON s.scene_id = sc.id WHERE e.project_id = ?1",
        )?;
        let rows = statement.query_map(params![project_id], |row| {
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

    let timestamp = Utc::now().to_rfc3339();
    for (shot_id, description, scene_fallback) in &shots {
        let base_description = if description.trim().is_empty() {
            scene_fallback.as_str()
        } else {
            description.as_str()
        };
        let built = build_image_prompt(
            connection,
            PromptBuildInput {
                project_id: project_id.to_string(),
                style_preset_id: Some(style_id.clone()),
                description: base_description.to_string(),
                character_ids: None,
                location_id: None,
                extra_instructions: None,
            },
        )?;
        let prompt_hash = hash_prompt(&built.prompt);
        connection.execute(
            "UPDATE storyboard_shots SET prompt = ?1, prompt_hash = ?2, updated_at = ?3 WHERE id = ?4",
            params![built.prompt, prompt_hash, timestamp, shot_id],
        )?;
    }

    let scenes: Vec<(String, String)> = {
        let mut statement = connection.prepare(
            "SELECT sc.id, COALESCE(NULLIF(sc.description, ''), sc.title) FROM scenes sc JOIN episodes e ON sc.episode_id = e.id WHERE e.project_id = ?1",
        )?;
        let rows = statement.query_map(params![project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    for (scene_id, description) in scenes {
        let built = build_image_prompt(
            connection,
            PromptBuildInput {
                project_id: project_id.to_string(),
                style_preset_id: Some(style_id.clone()),
                description,
                character_ids: None,
                location_id: None,
                extra_instructions: None,
            },
        )?;
        connection.execute(
            "UPDATE scenes SET image_prompt = ?1, updated_at = ?2 WHERE id = ?3",
            params![built.prompt, timestamp, scene_id],
        )?;
    }

    Ok(shots.len())
}

pub fn refresh_all_project_storyboard_prompts(connection: &Connection) -> ApiResult<Vec<String>> {
    let mut statement = connection.prepare("SELECT id FROM projects")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut project_ids = Vec::new();
    for row in rows {
        project_ids.push(row?);
    }
    for project_id in &project_ids {
        refresh_project_storyboard_prompts(connection, project_id)?;
    }
    Ok(project_ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateLocationInput, CreateProjectInput};
    use crate::storage::{create_project, StoragePaths};
    use tempfile::tempdir;

    #[test]
    fn same_character_keeps_stable_fragment_across_prompts() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Contes".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let timestamp = "2026-01-01T00:00:00Z";
        connection
            .execute(
                "INSERT INTO characters (id, project_id, name, description, visual_markers, created_at, updated_at) VALUES ('char-1', ?1, 'Awa', 'Jeune fille curieuse', 'tresses ornées, pagne indigo', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        let location = presets::create_location(
            &connection,
            CreateLocationInput {
                project_id: project.id.clone(),
                name: "Village".into(),
                description: Some("Cases au bord du fleuve".into()),
                visual_markers: Some("baobab central, lumière dorée".into()),
            },
        )
        .unwrap();

        let first = build_image_prompt(
            &connection,
            PromptBuildInput {
                project_id: project.id.clone(),
                description: "Awa marche vers le fleuve".into(),
                location_id: Some(location.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let second = build_image_prompt(
            &connection,
            PromptBuildInput {
                project_id: project.id.clone(),
                style_preset_id: Some("style-watercolor".into()),
                description: "Awa observe la lune".into(),
                character_ids: Some(vec!["char-1".into()]),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(first.characters.len(), 1);
        assert!(first.prompt.contains(&first.characters[0].fragment));
        assert!(second.prompt.contains(&first.characters[0].fragment));
        assert!(first.prompt.contains("sans texte, sans filigrane"));
        assert!(first.prompt.contains("Lieu récurrent « Village »"));
        assert!(
            second.prompt.contains("style aquarelle") || second.style_name.contains("Aquarelle")
        );
        assert_eq!(first.style_preset_id, "style-african-cinematic");
        assert_eq!(second.style_preset_id, "style-watercolor");
    }

    #[test]
    fn validates_inputs_and_rejects_foreign_location() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "P1".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let other = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "P2".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let foreign_location = presets::create_location(
            &connection,
            CreateLocationInput {
                project_id: other.id,
                name: "Ailleurs".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let empty = build_image_prompt(
            &connection,
            PromptBuildInput {
                project_id: project.id.clone(),
                description: "  ".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(empty.code, "VALIDATION_ERROR");
        let foreign = build_image_prompt(
            &connection,
            PromptBuildInput {
                project_id: project.id,
                description: "Scène".into(),
                location_id: Some(foreign_location.id),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(foreign.code, "VALIDATION_ERROR");
    }

    #[test]
    fn refresh_rewrites_shot_and_scene_prompts_with_stable_hash() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Refresh".into(),
                ..Default::default()
            },
        )
        .unwrap();
        connection
            .execute(
                "UPDATE projects SET tone = 'Chaleureux' WHERE id = ?1",
                params![project.id],
            )
            .unwrap();
        let timestamp = "2026-01-01T00:00:00Z";
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode', ?2, ?2)",
                params![project.id, timestamp],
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
                "INSERT INTO storyboard_shots (id, episode_id, scene_id, position, start_ms, end_ms, duration_ms, description, prompt, prompt_hash, created_at, updated_at) VALUES ('sh-1', 'ep-1', 'sc-1', 1, 0, 3600, 3600, 'Awa marche vers le fleuve', 'ancien', 'old', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();

        let count = refresh_project_storyboard_prompts(&connection, &project.id).unwrap();
        assert_eq!(count, 1);
        let (prompt, prompt_hash): (String, String) = connection
            .query_row(
                "SELECT prompt, prompt_hash FROM storyboard_shots WHERE id = 'sh-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(prompt.contains("Chaleureux"));
        assert!(prompt.contains("Composition verticale 9:16"));
        assert_eq!(prompt_hash, hash_prompt(&prompt));

        let scene_prompt: String = connection
            .query_row(
                "SELECT image_prompt FROM scenes WHERE id = 'sc-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(scene_prompt.contains("Awa marche"));
    }
}
