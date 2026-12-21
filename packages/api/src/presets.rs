use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::models::{
    CreateLocationInput, CreateStylePresetInput, CreateVoiceProfileInput, Location, StylePreset,
    TtsVoiceOption, UpdateLocationInput, UpdateStylePresetInput, UpdateVoiceProfileInput,
    VoiceProfile,
};
use crate::prompts;
use crate::providers;

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn validate_label(value: &str, label: &str, max: usize) -> ApiResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} doit contenir 1 à {max} caractères"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_text(
    value: Option<String>,
    label: &str,
    max: usize,
) -> ApiResult<Option<String>> {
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

// ---------------------------------------------------------------------------
// Style presets
// ---------------------------------------------------------------------------

fn style_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StylePreset> {
    Ok(StylePreset {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        prompt_prefix: row.get(3)?,
        prompt_suffix: row.get(4)?,
        is_builtin: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

const STYLE_COLUMNS: &str =
    "id, name, description, prompt_prefix, prompt_suffix, is_builtin, created_at, updated_at";

pub fn list_styles(connection: &Connection) -> ApiResult<Vec<StylePreset>> {
    let sql =
        format!("SELECT {STYLE_COLUMNS} FROM style_presets ORDER BY is_builtin DESC, name ASC");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], style_from_row)?;
    let mut styles = Vec::new();
    for row in rows {
        styles.push(row?);
    }
    Ok(styles)
}

pub fn get_style(connection: &Connection, id: &str) -> ApiResult<StylePreset> {
    let sql = format!("SELECT {STYLE_COLUMNS} FROM style_presets WHERE id = ?1");
    connection
        .query_row(&sql, params![id], style_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Style preset '{id}' not found")))
}

pub fn create_style(
    connection: &Connection,
    input: CreateStylePresetInput,
) -> ApiResult<StylePreset> {
    let name = validate_label(&input.name, "Le nom du style", 120)?;
    let description = validate_optional_text(input.description, "La description", 1000)?;
    let prompt_prefix = validate_label(&input.prompt_prefix, "La phrase de style", 2000)?;
    let prompt_suffix = validate_label(&input.prompt_suffix, "Le suffixe de prompt", 2000)?;
    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    connection.execute(
        "INSERT INTO style_presets (id, name, description, prompt_prefix, prompt_suffix, is_builtin, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?6)",
        params![id, name, description, prompt_prefix, prompt_suffix, timestamp],
    )?;
    get_style(connection, &id)
}

pub fn update_style(
    connection: &Connection,
    id: &str,
    input: UpdateStylePresetInput,
) -> ApiResult<StylePreset> {
    let current = get_style(connection, id)?;
    let name = match input.name {
        Some(value) => validate_label(&value, "Le nom du style", 120)?,
        None => current.name,
    };
    let description = match input.description {
        Some(value) => validate_optional_text(Some(value), "La description", 1000)?,
        None => current.description,
    };
    let prompt_prefix = match input.prompt_prefix {
        Some(value) => validate_label(&value, "La phrase de style", 2000)?,
        None => current.prompt_prefix,
    };
    let prompt_suffix = match input.prompt_suffix {
        Some(value) => validate_label(&value, "Le suffixe de prompt", 2000)?,
        None => current.prompt_suffix,
    };
    connection.execute(
        "UPDATE style_presets SET name = ?1, description = ?2, prompt_prefix = ?3, prompt_suffix = ?4, updated_at = ?5 WHERE id = ?6",
        params![name, description, prompt_prefix, prompt_suffix, now(), id],
    )?;
    prompts::refresh_all_project_storyboard_prompts(connection)?;
    get_style(connection, id)
}

pub fn delete_style(connection: &Connection, id: &str) -> ApiResult<()> {
    let style = get_style(connection, id)?;
    if style.is_builtin {
        return Err(ApiError::conflict(
            "Un preset de style intégré ne peut pas être supprimé (il peut être modifié)",
        ));
    }
    connection.execute("DELETE FROM style_presets WHERE id = ?1", params![id])?;
    prompts::refresh_all_project_storyboard_prompts(connection)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Locations
// ---------------------------------------------------------------------------

fn location_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Location> {
    Ok(Location {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        description: row.get(3)?,
        visual_markers: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

const LOCATION_COLUMNS: &str =
    "id, project_id, name, description, visual_markers, created_at, updated_at";

pub fn list_locations(
    connection: &Connection,
    project_id: Option<&str>,
) -> ApiResult<Vec<Location>> {
    let mut locations = Vec::new();
    if let Some(project_id) = project_id {
        let sql = format!(
            "SELECT {LOCATION_COLUMNS} FROM locations WHERE project_id = ?1 ORDER BY name ASC, created_at ASC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![project_id], location_from_row)?;
        for row in rows {
            locations.push(row?);
        }
    } else {
        let sql =
            format!("SELECT {LOCATION_COLUMNS} FROM locations ORDER BY name ASC, created_at ASC");
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], location_from_row)?;
        for row in rows {
            locations.push(row?);
        }
    }
    Ok(locations)
}

pub fn get_location(connection: &Connection, id: &str) -> ApiResult<Location> {
    let sql = format!("SELECT {LOCATION_COLUMNS} FROM locations WHERE id = ?1");
    connection
        .query_row(&sql, params![id], location_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Location '{id}' not found")))
}

pub fn create_location(connection: &Connection, input: CreateLocationInput) -> ApiResult<Location> {
    crate::storage::get_project(connection, &input.project_id)?;
    let name = validate_label(&input.name, "Le nom du lieu", 120)?;
    let description = validate_optional_text(input.description, "La description", 2000)?;
    let visual_markers =
        validate_optional_text(input.visual_markers, "Les marqueurs visuels", 2000)?;
    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    connection.execute(
        "INSERT INTO locations (id, project_id, name, description, visual_markers, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        params![id, input.project_id, name, description, visual_markers, timestamp],
    )?;
    prompts::refresh_project_storyboard_prompts(connection, &input.project_id)?;
    get_location(connection, &id)
}

pub fn update_location(
    connection: &Connection,
    id: &str,
    input: UpdateLocationInput,
) -> ApiResult<Location> {
    let current = get_location(connection, id)?;
    let name = match input.name {
        Some(value) => validate_label(&value, "Le nom du lieu", 120)?,
        None => current.name,
    };
    let description = match input.description {
        Some(value) => validate_optional_text(Some(value), "La description", 2000)?,
        None => current.description,
    };
    let visual_markers = match input.visual_markers {
        Some(value) => validate_optional_text(Some(value), "Les marqueurs visuels", 2000)?,
        None => current.visual_markers,
    };
    connection.execute(
        "UPDATE locations SET name = ?1, description = ?2, visual_markers = ?3, updated_at = ?4 WHERE id = ?5",
        params![name, description, visual_markers, now(), id],
    )?;
    prompts::refresh_project_storyboard_prompts(connection, &current.project_id)?;
    get_location(connection, id)
}

pub fn delete_location(connection: &Connection, id: &str) -> ApiResult<()> {
    let location = get_location(connection, id)?;
    connection.execute("DELETE FROM locations WHERE id = ?1", params![id])?;
    prompts::refresh_project_storyboard_prompts(connection, &location.project_id)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Voice profiles
// ---------------------------------------------------------------------------

fn voice_profile_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<VoiceProfile> {
    let params_json: String = row.get(8)?;
    Ok(VoiceProfile {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        provider_id: row.get(3)?,
        model: row.get(4)?,
        voice: row.get(5)?,
        language: row.get(6)?,
        instructions: row.get(7)?,
        params: serde_json::from_str(&params_json)
            .unwrap_or_else(|_| Value::Object(Default::default())),
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

const VOICE_COLUMNS: &str = "id, project_id, name, provider_id, model, voice, language, instructions, params_json, created_at, updated_at";

pub fn list_voice_profiles(
    connection: &Connection,
    project_id: Option<&str>,
) -> ApiResult<Vec<VoiceProfile>> {
    let mut profiles = Vec::new();
    if let Some(project_id) = project_id {
        let sql = format!(
            "SELECT {VOICE_COLUMNS} FROM voice_profiles WHERE project_id IS NULL OR project_id = ?1 ORDER BY CASE WHEN id = 'voice-preset-local-kokoro' THEN 0 ELSE 1 END, (provider_id = 'local-kokoro') DESC, project_id IS NOT NULL, name ASC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![project_id], voice_profile_from_row)?;
        for row in rows {
            profiles.push(row?);
        }
    } else {
        let sql = format!(
            "SELECT {VOICE_COLUMNS} FROM voice_profiles ORDER BY CASE WHEN id = 'voice-preset-local-kokoro' THEN 0 ELSE 1 END, (provider_id = 'local-kokoro') DESC, name ASC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], voice_profile_from_row)?;
        for row in rows {
            profiles.push(row?);
        }
    }
    Ok(profiles)
}

pub fn get_voice_profile(connection: &Connection, id: &str) -> ApiResult<VoiceProfile> {
    let sql = format!("SELECT {VOICE_COLUMNS} FROM voice_profiles WHERE id = ?1");
    connection
        .query_row(&sql, params![id], voice_profile_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Voice profile '{id}' not found")))
}

fn validate_voice_params(params: Option<Value>) -> ApiResult<Value> {
    match params {
        None | Some(Value::Null) => Ok(Value::Object(Default::default())),
        Some(Value::Object(map)) => {
            let serialized = serde_json::to_string(&map)?;
            if serialized.len() > 4000 {
                return Err(ApiError::validation(
                    "Les paramètres de voix sont trop volumineux",
                ));
            }
            Ok(Value::Object(map))
        }
        Some(_) => Err(ApiError::validation(
            "Les paramètres de voix doivent être un objet JSON",
        )),
    }
}

fn validate_voice_provider(
    connection: &Connection,
    provider_id: Option<&str>,
) -> ApiResult<Option<String>> {
    match provider_id {
        Some(provider_id) => {
            let provider_id = provider_id.trim();
            if provider_id.is_empty() {
                Ok(None)
            } else {
                providers::get_provider(connection, provider_id)?;
                Ok(Some(provider_id.to_string()))
            }
        }
        None => Ok(None),
    }
}

pub fn create_voice_profile(
    connection: &Connection,
    input: CreateVoiceProfileInput,
) -> ApiResult<VoiceProfile> {
    if let Some(project_id) = input.project_id.as_deref() {
        crate::storage::get_project(connection, project_id)?;
    }
    let name = validate_label(&input.name, "Le nom du profil de voix", 120)?;
    let provider_id = validate_voice_provider(connection, input.provider_id.as_deref())?;
    let model = validate_optional_text(input.model, "Le modèle", 200)?;
    let voice = validate_optional_text(input.voice, "La voix", 200)?;
    let language =
        validate_label(input.language.as_deref().unwrap_or("fr"), "La langue", 16)?.to_lowercase();
    let instructions = validate_optional_text(input.instructions, "Les instructions", 2000)?;
    let params = validate_voice_params(input.params)?;
    let id = Uuid::new_v4().to_string();
    let timestamp = now();
    connection.execute(
        "INSERT INTO voice_profiles (id, project_id, name, provider_id, model, voice, language, instructions, params_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            input.project_id,
            name,
            provider_id,
            model,
            voice,
            language,
            instructions,
            serde_json::to_string(&params)?,
            timestamp
        ],
    )?;
    get_voice_profile(connection, &id)
}

pub fn update_voice_profile(
    connection: &Connection,
    id: &str,
    input: UpdateVoiceProfileInput,
) -> ApiResult<VoiceProfile> {
    let current = get_voice_profile(connection, id)?;
    let name = match input.name {
        Some(value) => validate_label(&value, "Le nom du profil de voix", 120)?,
        None => current.name,
    };
    let provider_id = match input.provider_id {
        Some(value) => validate_voice_provider(connection, Some(&value))?,
        None => current.provider_id,
    };
    let model = match input.model {
        Some(value) => validate_optional_text(Some(value), "Le modèle", 200)?,
        None => current.model,
    };
    let voice = match input.voice {
        Some(value) => validate_optional_text(Some(value), "La voix", 200)?,
        None => current.voice,
    };
    let language = match input.language {
        Some(value) => validate_label(&value, "La langue", 16)?.to_lowercase(),
        None => current.language,
    };
    let instructions = match input.instructions {
        Some(value) => validate_optional_text(Some(value), "Les instructions", 2000)?,
        None => current.instructions,
    };
    let params = match input.params {
        Some(value) => validate_voice_params(Some(value))?,
        None => current.params,
    };
    connection.execute(
        "UPDATE voice_profiles SET name = ?1, provider_id = ?2, model = ?3, voice = ?4, language = ?5, instructions = ?6, params_json = ?7, updated_at = ?8 WHERE id = ?9",
        params![
            name,
            provider_id,
            model,
            voice,
            language,
            instructions,
            serde_json::to_string(&params)?,
            now(),
            id
        ],
    )?;
    get_voice_profile(connection, id)
}

pub fn delete_voice_profile(connection: &Connection, id: &str) -> ApiResult<()> {
    get_voice_profile(connection, id)?;
    connection.execute("DELETE FROM voice_profiles WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn tts_voice_catalog() -> Vec<TtsVoiceOption> {
    // FreeLLMAPI routes speech through its media catalog with model "auto" and
    // translates OpenAI voice names to the selected provider's voice.
    vec![
        TtsVoiceOption {
            id: "ff_siwis".into(),
            label: "Siwis — Kokoro local (hors ligne)".into(),
            language: "fr".into(),
            family: "kokoro".into(),
            model_hint: "kokoro-82m".into(),
            notes: "Voix française Kokoro-82M, synthèse locale sans clé API.".into(),
        },
        TtsVoiceOption {
            id: "nova".into(),
            label: "Nova — FreeLLMAPI (chaleureuse)".into(),
            language: "fr".into(),
            family: "openai".into(),
            model_hint: "auto".into(),
            notes: "Voix féminine chaleureuse, bonne pour le conte.".into(),
        },
        TtsVoiceOption {
            id: "alloy".into(),
            label: "Alloy — FreeLLMAPI (posée)".into(),
            language: "fr".into(),
            family: "openai".into(),
            model_hint: "auto".into(),
            notes: "Voix posée et claire pour la narration.".into(),
        },
        TtsVoiceOption {
            id: "shimmer".into(),
            label: "Shimmer — FreeLLMAPI (douce)".into(),
            language: "fr".into(),
            family: "openai".into(),
            model_hint: "auto".into(),
            notes: "Voix féminine douce et expressive.".into(),
        },
        TtsVoiceOption {
            id: "echo".into(),
            label: "Echo — FreeLLMAPI (masculine)".into(),
            language: "fr".into(),
            family: "openai".into(),
            model_hint: "auto".into(),
            notes: "Voix masculine posée pour les contes.".into(),
        },
        TtsVoiceOption {
            id: "onyx".into(),
            label: "Onyx — FreeLLMAPI (grave)".into(),
            language: "fr".into(),
            family: "openai".into(),
            model_hint: "auto".into(),
            notes: "Voix grave et narrative.".into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::{CreateProjectInput, ProviderModels};
    use crate::providers;
    use crate::storage::{create_project, StoragePaths};
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Connection, StoragePaths) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        (dir, connection, paths)
    }

    #[test]
    fn seeds_presets_and_supports_style_crud() {
        let (_dir, connection, _paths) = setup();
        let styles = list_styles(&connection).unwrap();
        assert!(styles.len() >= 4);
        assert!(styles.iter().any(|style| style.name.contains("africaine")));

        let created = create_style(
            &connection,
            CreateStylePresetInput {
                name: "Mon style".into(),
                description: Some("desc".into()),
                prompt_prefix: "style fixe".into(),
                prompt_suffix: "sans texte".into(),
            },
        )
        .unwrap();
        assert!(!created.is_builtin);
        let updated = update_style(
            &connection,
            &created.id,
            UpdateStylePresetInput {
                name: Some("Mon style 2".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.name, "Mon style 2");
        delete_style(&connection, &created.id).unwrap();
        assert_eq!(
            get_style(&connection, &created.id).unwrap_err().code,
            "NOT_FOUND"
        );

        let builtin = styles.iter().find(|style| style.is_builtin).unwrap();
        assert_eq!(
            delete_style(&connection, &builtin.id).unwrap_err().code,
            "CONFLICT"
        );
    }

    #[test]
    fn locations_and_voice_profiles_crud() {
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
        let location = create_location(
            &connection,
            CreateLocationInput {
                project_id: project.id.clone(),
                name: "Forêt".into(),
                description: Some("Baobabs".into()),
                visual_markers: Some("lumière tamisée".into()),
            },
        )
        .unwrap();
        assert_eq!(
            list_locations(&connection, Some(&project.id))
                .unwrap()
                .len(),
            1
        );
        update_location(
            &connection,
            &location.id,
            UpdateLocationInput {
                name: Some("Forêt sacrée".into()),
                ..Default::default()
            },
        )
        .unwrap();
        delete_location(&connection, &location.id).unwrap();

        let seeded_voices = list_voice_profiles(&connection, None).unwrap();
        assert!(seeded_voices.iter().any(|voice| voice.language == "fr"));

        let provider = providers::create_provider(
            &connection,
            crate::models::CreateProviderInput {
                id: Some("voice-provider".into()),
                name: "Voice".into(),
                base_url: "https://example.com/v1".into(),
                models: Some(ProviderModels {
                    tts: vec!["tts-model".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let profile = create_voice_profile(
            &connection,
            CreateVoiceProfileInput {
                project_id: Some(project.id.clone()),
                name: "Voix projet".into(),
                provider_id: Some(provider.id.clone()),
                model: Some("tts-model".into()),
                voice: Some("sarah".into()),
                language: Some("fr".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(profile.provider_id.as_deref(), Some("voice-provider"));
        update_voice_profile(
            &connection,
            &profile.id,
            UpdateVoiceProfileInput {
                instructions: Some("Ton doux".into()),
                ..Default::default()
            },
        )
        .unwrap();
        delete_voice_profile(&connection, &profile.id).unwrap();
        assert!(catalog_has_french_voices());
    }

    fn catalog_has_french_voices() -> bool {
        let voices = tts_voice_catalog();
        voices
            .iter()
            .any(|voice| voice.language == "fr" && voice.model_hint == "auto")
    }
}
