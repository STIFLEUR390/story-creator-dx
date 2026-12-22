use std::process::Command;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{ApiError, ApiResult};
use crate::models::{SubtitleEvent, SubtitleResult, SubtitleStyle, UpdateSubtitleStyleInput};
use crate::platform;
use crate::storage::{self, StoragePaths};

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn defaults(project_id: &str) -> SubtitleStyle {
    SubtitleStyle {
        project_id: project_id.to_string(),
        font_name: "DejaVu Sans".to_string(),
        font_size: 64,
        outline: 4,
        margin_v: 180,
        bold: true,
        primary_color: "&H00FFFFFF".to_string(),
        outline_color: "&H00101010".to_string(),
        alignment: 2,
        max_chars: 42,
        max_lines: 2,
        updated_at: None,
    }
}

fn validate_font_name(font_name: &str) -> ApiResult<()> {
    if font_name.is_empty() || font_name.len() > 100 {
        return Err(ApiError::validation(
            "Nom de police invalide (1-100 caractères)",
        ));
    }
    if !font_name
        .chars()
        .all(|character| character.is_alphanumeric() || matches!(character, ' ' | '-' | '_'))
    {
        return Err(ApiError::validation(
            "Nom de police invalide (lettres, chiffres, espaces, - et _ uniquement)",
        ));
    }
    Ok(())
}

fn validate_ass_color(value: &str, label: &str) -> ApiResult<()> {
    let Some(hex) = value.strip_prefix("&H") else {
        return Err(ApiError::validation(format!(
            "La couleur {label} ASS doit commencer par &H"
        )));
    };
    if !matches!(hex.len(), 6 | 8) || !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return Err(ApiError::validation(format!(
            "La couleur {label} ASS doit contenir 6 ou 8 chiffres hexadécimaux"
        )));
    }
    Ok(())
}

pub fn get_subtitle_style(connection: &Connection, project_id: &str) -> ApiResult<SubtitleStyle> {
    storage::get_project(connection, project_id)?;
    let row = connection
        .query_row(
            "SELECT font_name, font_size, outline, margin_v, bold, primary_color, outline_color, alignment, max_chars, max_lines, updated_at FROM subtitle_styles WHERE project_id = ?1",
            params![project_id],
            |row| {
                Ok(SubtitleStyle {
                    project_id: project_id.to_string(),
                    font_name: row.get(0)?,
                    font_size: row.get(1)?,
                    outline: row.get(2)?,
                    margin_v: row.get(3)?,
                    bold: row.get::<_, i64>(4)? != 0,
                    primary_color: row.get(5)?,
                    outline_color: row.get(6)?,
                    alignment: row.get(7)?,
                    max_chars: row.get(8)?,
                    max_lines: row.get(9)?,
                    updated_at: Some(row.get(10)?),
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or_else(|| defaults(project_id)))
}

pub fn update_subtitle_style(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    input: UpdateSubtitleStyleInput,
) -> ApiResult<SubtitleStyle> {
    let current = get_subtitle_style(connection, project_id)?;
    let font_name = input
        .font_name
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(current.font_name);
    validate_font_name(&font_name)?;
    let font_size = input.font_size.unwrap_or(current.font_size);
    if !(20..=160).contains(&font_size) {
        return Err(ApiError::validation("Taille de police entre 20 et 160"));
    }
    let outline = input.outline.unwrap_or(current.outline);
    if !(0..=12).contains(&outline) {
        return Err(ApiError::validation("Contour entre 0 et 12"));
    }
    let margin_v = input.margin_v.unwrap_or(current.margin_v);
    if !(0..=800).contains(&margin_v) {
        return Err(ApiError::validation("MarginV entre 0 et 800"));
    }
    let alignment = input.alignment.unwrap_or(current.alignment);
    if !(1..=9).contains(&alignment) {
        return Err(ApiError::validation("Alignement ASS entre 1 et 9"));
    }
    let max_chars = input.max_chars.unwrap_or(current.max_chars);
    if !(20..=80).contains(&max_chars) {
        return Err(ApiError::validation("Caractères par ligne entre 20 et 80"));
    }
    let max_lines = input.max_lines.unwrap_or(current.max_lines);
    if !(1..=3).contains(&max_lines) {
        return Err(ApiError::validation("Lignes par sous-titre entre 1 et 3"));
    }
    let primary_color = input
        .primary_color
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(current.primary_color);
    let outline_color = input
        .outline_color
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or(current.outline_color);
    validate_ass_color(&primary_color, "principale")?;
    validate_ass_color(&outline_color, "contour")?;
    let bold = input.bold.unwrap_or(current.bold);
    let timestamp = now();
    let existing: Option<String> = connection
        .query_row(
            "SELECT id FROM subtitle_styles WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        connection.execute(
            "UPDATE subtitle_styles SET font_name = ?1, font_size = ?2, outline = ?3, margin_v = ?4, bold = ?5, primary_color = ?6, outline_color = ?7, alignment = ?8, max_chars = ?9, max_lines = ?10, updated_at = ?11 WHERE id = ?12",
            params![
                font_name,
                font_size,
                outline,
                margin_v,
                i64::from(bold),
                primary_color,
                outline_color,
                alignment,
                max_chars,
                max_lines,
                timestamp,
                id
            ],
        )?;
    } else {
        connection.execute(
            "INSERT INTO subtitle_styles (id, project_id, font_name, font_size, outline, margin_v, bold, primary_color, outline_color, alignment, max_chars, max_lines, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
            params![
                uuid::Uuid::new_v4().to_string(),
                project_id,
                font_name,
                font_size,
                outline,
                margin_v,
                i64::from(bold),
                primary_color,
                outline_color,
                alignment,
                max_chars,
                max_lines,
                timestamp
            ],
        )?;
    }
    storage::sync_project_manifest(connection, paths, project_id)?;
    get_subtitle_style(connection, project_id)
}

pub fn list_fonts() -> Vec<String> {
    let mut fonts = Vec::new();
    if let Ok(output) = Command::new("fc-list").args([":", "family"]).output() {
        if output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let family = line.split(',').next().unwrap_or("").trim();
                if !family.is_empty() && !fonts.iter().any(|entry| entry == family) {
                    fonts.push(family.to_string());
                }
                if fonts.len() >= 80 {
                    break;
                }
            }
        }
    }
    for fallback in [
        "DejaVu Sans",
        "Liberation Sans",
        "Noto Sans",
        "Arial",
        "Helvetica",
        "Verdana",
    ] {
        if !fonts.iter().any(|entry| entry == fallback) {
            fonts.push(fallback.to_string());
        }
    }
    fonts
}

fn platform_margin(platform: &crate::models::PlatformPreset) -> i64 {
    platform
        .safe_zones
        .get("subtitles")
        .and_then(|value| value.get("marginV"))
        .and_then(serde_json::Value::as_i64)
        .or_else(|| {
            platform
                .safe_zones
                .get("bottom")
                .and_then(serde_json::Value::as_i64)
        })
        .unwrap_or(180)
}

fn safe_zone_value(platform: &crate::models::PlatformPreset, key: &str) -> i64 {
    platform
        .safe_zones
        .get("ui")
        .and_then(|value| value.get(key))
        .and_then(serde_json::Value::as_i64)
        .or_else(|| {
            platform
                .safe_zones
                .get(key)
                .and_then(serde_json::Value::as_i64)
        })
        .unwrap_or(if key == "top" { 120 } else { 420 })
}

fn split_word(word: &str, max_chars: usize) -> Vec<String> {
    if word.chars().count() <= max_chars {
        return vec![word.to_string()];
    }
    let chars: Vec<char> = word.chars().collect();
    chars
        .chunks(max_chars)
        .map(|chunk| chunk.iter().collect())
        .collect()
}

fn wrap_pages(text: &str, max_chars: usize, max_lines: usize) -> Vec<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        for piece in split_word(word, max_chars) {
            let candidate = if current.is_empty() {
                piece.clone()
            } else {
                format!("{current} {piece}")
            };
            if candidate.chars().count() <= max_chars {
                current = candidate;
            } else {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                }
                current = piece;
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
        .chunks(max_lines)
        .map(|chunk| chunk.to_vec())
        .collect()
}

fn escape_ass_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('\n', "\\N")
}

fn ass_time(ms: i64) -> String {
    let total_cs = (ms.max(0) + 5) / 10;
    let cs = total_cs % 100;
    let total_s = total_cs / 100;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}

fn template_prefix(template: &str) -> &'static str {
    match template {
        "highlight" => "{\\fad(180,180)\\bord4}",
        "bold" => "{\\fad(100,100)\\b1\\fscx105\\fscy105}",
        "kinetic" => "{\\fad(120,180)\\t(0,180,\\fscx112\\fscy112)}",
        _ => "{\\fad(120,120)}",
    }
}

pub fn generate_subtitles(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    platform_id: Option<&str>,
) -> ApiResult<SubtitleResult> {
    let (project_id, episode_number): (String, i64) = connection
        .query_row(
            "SELECT project_id, number FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))?;
    let project = storage::get_project(connection, &project_id)?;
    let platform_id = platform_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .or(project.platform_preset_id.clone())
        .or_else(|| {
            connection
                .query_row(
                    "SELECT id FROM platform_presets WHERE is_builtin = 1 ORDER BY name ASC LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .ok()
                .flatten()
        })
        .ok_or_else(|| ApiError::not_found("Aucun preset plateforme disponible"))?;
    let platform = platform::get_platform(connection, &platform_id)?;
    let style = get_subtitle_style(connection, &project_id)?;
    let subtitle_template = match project.animation_preset_id.as_deref() {
        Some(preset_id) => platform::get_animation_preset(connection, preset_id)
            .map(|preset| preset.subtitle_template)
            .unwrap_or_else(|_| "base".to_string()),
        None => "base".to_string(),
    };
    let overlay_template = match project.animation_preset_id.as_deref() {
        Some(preset_id) => platform::get_animation_preset(connection, preset_id)
            .map(|preset| preset.overlay_template)
            .unwrap_or_else(|_| "none".to_string()),
        None => "none".to_string(),
    };
    let margin_v = style.margin_v.max(platform_margin(&platform));
    let max_chars = style.max_chars.max(20) as usize;
    let max_lines = style.max_lines.clamp(1, 3) as usize;

    let lines: Vec<(String, i64, String, Option<i64>)> = {
        let mut statement = connection.prepare(
            "SELECT id, position, text, duration_ms FROM lines WHERE episode_id = ?1 ORDER BY position ASC, created_at ASC",
        )?;
        let rows = statement.query_map(params![episode_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    let mut cursor = 0i64;
    let mut events = Vec::new();
    for (line_id, _position, text, duration_ms) in lines {
        let duration = duration_ms
            .filter(|value| *value > 0)
            .unwrap_or_else(|| crate::script::estimate_duration_ms(&text));
        let start_ms = cursor;
        let end_ms = cursor + duration;
        cursor = end_ms;
        let pages = wrap_pages(text.trim(), max_chars, max_lines);
        let page_count = pages.len().max(1);
        let page_duration = duration / page_count as i64;
        for (index, page) in pages.into_iter().enumerate() {
            let page_start = start_ms + index as i64 * page_duration;
            let page_end = if index + 1 == page_count {
                end_ms
            } else {
                start_ms + (index as i64 + 1) * page_duration
            };
            let plain_text = page.join(" ");
            let ass_text = page
                .iter()
                .map(|line| escape_ass_text(line))
                .collect::<Vec<_>>()
                .join("\\N");
            events.push(SubtitleEvent {
                index: events.len() + 1,
                line_id: line_id.clone(),
                start_ms: page_start,
                end_ms: page_end.max(page_start + 200),
                text: plain_text,
                ass_text: format!("{}{}", template_prefix(&subtitle_template), ass_text),
            });
        }
    }

    if !events.is_empty() {
        let metadata = &platform.metadata;
        if matches!(
            overlay_template.as_str(),
            "title" | "title_cta" | "kinetic_overlay"
        ) {
            let title = metadata
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(&project.name)
                .to_string();
            events.insert(
                0,
                SubtitleEvent {
                    index: 1,
                    line_id: "overlay-title".to_string(),
                    start_ms: 0,
                    end_ms: 2500.min(cursor),
                    text: title.clone(),
                    ass_text: format!("{{\\fad(200,200)}}{}", escape_ass_text(&title)),
                },
            );
        }
        if matches!(
            overlay_template.as_str(),
            "title_cta" | "cta" | "kinetic_overlay"
        ) {
            let cta = metadata
                .get("description")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Suivez pour la suite du conte.");
            let end = cursor.max(1);
            events.push(SubtitleEvent {
                index: events.len() + 1,
                line_id: "overlay-cta".to_string(),
                start_ms: (end - 3000).max(0),
                end_ms: end,
                text: cta.to_string(),
                ass_text: format!("{{\\fad(200,200)}}{}", escape_ass_text(cta)),
            });
        }
    }
    for (index, event) in events.iter_mut().enumerate() {
        event.index = index + 1;
    }
    events.sort_by_key(|event| (event.start_ms, event.index));

    let bold = if style.bold { -1 } else { 0 };
    let title_margin = safe_zone_value(&platform, "top").saturating_add(80);
    let cta_margin = safe_zone_value(&platform, "bottom").saturating_add(40);
    let mut ass = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,{},{},{},&H000000FF,{},&H64000000,{bold},0,0,0,100,100,0,0,1,{},0,{},60,60,{},1\nStyle: Title,{},84,&H00FFFFFF,&H000000FF,&H00101010,&H64000000,-1,0,0,0,100,100,0,0,1,4,0,8,60,60,{},1\nStyle: CTA,{},56,&H00FFFFFF,&H000000FF,&H00101010,&H64000000,-1,0,0,0,100,100,0,0,1,4,0,2,60,60,{},1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        platform.width,
        platform.height,
        style.font_name,
        style.font_size,
        style.primary_color,
        style.outline_color,
        style.outline,
        style.alignment,
        margin_v,
        style.font_name,
        title_margin,
        style.font_name,
        cta_margin
    );
    for event in &events {
        let style_name = match event.line_id.as_str() {
            "overlay-title" => "Title",
            "overlay-cta" => "CTA",
            _ => "Default",
        };
        ass.push_str(&format!(
            "Dialogue: 0,{},{},{},,0,0,0,,{}\n",
            ass_time(event.start_ms),
            ass_time(event.end_ms),
            style_name,
            event.ass_text
        ));
    }
    let out_dir = paths.project_dir(&project_id).join("out");
    std::fs::create_dir_all(&out_dir)?;
    let relative_path = format!("out/{episode_number:02}-{}.ass", platform.slug);
    let path = paths.project_dir(&project_id).join(&relative_path);
    let temp = path.with_extension("ass.tmp");
    std::fs::write(&temp, ass)?;
    std::fs::rename(&temp, &path)?;

    Ok(SubtitleResult {
        episode_id: episode_id.to_string(),
        platform_id: platform.id.clone(),
        platform_slug: platform.slug.clone(),
        title: platform
            .metadata
            .get("title")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&project.name)
            .to_string(),
        path: path.to_string_lossy().to_string(),
        relative_path,
        width: platform.width,
        height: platform.height,
        style,
        subtitle_template,
        events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Connection, StoragePaths, String) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Sous-titres".into(),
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
                "INSERT INTO lines (id, episode_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 1, 'Awa marche vers le fleuve, elle regarde le baobab et sourit doucement.', 3000, ?1, ?1), ('li-2', 'ep-1', 2, 'Le soleil se couche sur le village.', 2000, ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        (dir, connection, paths, project.id)
    }

    #[test]
    fn style_crud_and_ass_generation_with_safe_zones() {
        let (_dir, connection, paths, project_id) = setup();
        let style = get_subtitle_style(&connection, &project_id).unwrap();
        assert_eq!(style.max_chars, 42);
        let updated = update_subtitle_style(
            &connection,
            &paths,
            &project_id,
            UpdateSubtitleStyleInput {
                font_size: Some(72),
                margin_v: Some(240),
                max_chars: Some(36),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.font_size, 72);
        let invalid = update_subtitle_style(
            &connection,
            &paths,
            &project_id,
            UpdateSubtitleStyleInput {
                font_size: Some(10),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "VALIDATION_ERROR");
        let injected_font = update_subtitle_style(
            &connection,
            &paths,
            &project_id,
            UpdateSubtitleStyleInput {
                font_name: Some("Arial,Red\nStyle: Evil".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(injected_font.code, "VALIDATION_ERROR");
        let injected_color = update_subtitle_style(
            &connection,
            &paths,
            &project_id,
            UpdateSubtitleStyleInput {
                primary_color: Some("&HFFFFFF\nDialogue: x".into()),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(injected_color.code, "VALIDATION_ERROR");

        let result =
            generate_subtitles(&connection, &paths, "ep-1", Some("platform-tiktok")).unwrap();
        assert_eq!(result.width, 1080);
        assert_eq!(result.height, 1920);
        assert_eq!(result.platform_slug, "tiktok");
        assert!(result.events.len() >= 2);
        assert!(result
            .events
            .iter()
            .all(|event| event.end_ms > event.start_ms));
        let content = std::fs::read_to_string(&result.path).unwrap();
        assert!(content.contains("PlayResX: 1080"));
        assert!(content.contains("PlayResY: 1920"));
        assert!(content.contains("MarginV"));
        assert!(content.contains("Dialogue:"));
        assert!(result
            .events
            .iter()
            .all(|event| { event.text.chars().count() <= 120 }));
        let last = result
            .events
            .iter()
            .map(|event| event.end_ms)
            .max()
            .unwrap();
        assert_eq!(last, 5000);
    }

    #[test]
    fn wraps_long_text_and_lists_detected_fonts() {
        let pages = wrap_pages(
            "Awa marche vers le fleuve, elle regarde le baobab et sourit doucement.",
            20,
            2,
        );
        assert!(pages.len() >= 2);
        assert!(pages
            .iter()
            .all(|page| page.len() <= 2 && page.iter().all(|line| line.chars().count() <= 20)));
        assert!(list_fonts().iter().any(|font| font == "DejaVu Sans"));
    }
}
