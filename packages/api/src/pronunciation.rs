use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::Value;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::models::{
    AppliedPronunciationRule, PronunciationPreview, PronunciationRule, PronunciationRuleInput,
};
use crate::storage;

pub const DEFAULT_RULES: [(&str, &str, &str); 4] = [
    ("Makeda", "Makéda", "orthographic"),
    ("Arwe", "Arwé", "orthographic"),
    ("Axoum", "Aksoum", "orthographic"),
    ("teff", "tèf", "orthographic"),
];

const MAX_RULES: usize = 500;
const MAX_SOURCE_CHARS: usize = 120;
const MAX_REPLACEMENT_CHARS: usize = 200;

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn rule_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PronunciationRule> {
    Ok(PronunciationRule {
        id: row.get(0)?,
        project_id: row.get(1)?,
        source: row.get(2)?,
        replacement: row.get(3)?,
        mode: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

const RULE_COLUMNS: &str = "id, project_id, source, replacement, mode, created_at, updated_at";

pub fn list_rules(connection: &Connection, project_id: &str) -> ApiResult<Vec<PronunciationRule>> {
    storage::get_project(connection, project_id)?;
    let sql = format!(
        "SELECT {RULE_COLUMNS} FROM pronunciation_rules WHERE project_id = ?1 ORDER BY length(source) DESC, source COLLATE NOCASE"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(params![project_id], rule_from_row)?;
    let mut rules = Vec::new();
    for row in rows {
        rules.push(row?);
    }
    Ok(rules)
}

fn validate_rule_input(input: &PronunciationRuleInput) -> ApiResult<(String, String, String)> {
    let source = input.source.trim().to_string();
    let replacement = input.replacement.trim().to_string();
    if source.is_empty() {
        return Err(ApiError::validation("Le mot ou l'expression est requis"));
    }
    if replacement.is_empty() {
        return Err(ApiError::validation("La prononciation est requise"));
    }
    if source.chars().count() > MAX_SOURCE_CHARS {
        return Err(ApiError::validation(format!(
            "Le mot source ne peut pas dépasser {MAX_SOURCE_CHARS} caractères"
        )));
    }
    if replacement.chars().count() > MAX_REPLACEMENT_CHARS {
        return Err(ApiError::validation(format!(
            "La prononciation ne peut pas dépasser {MAX_REPLACEMENT_CHARS} caractères"
        )));
    }
    let mode = input
        .mode
        .as_deref()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "orthographic".to_string());
    if !matches!(mode.as_str(), "orthographic" | "ipa") {
        return Err(ApiError::validation(
            "Mode de prononciation invalide (orthographic ou ipa)",
        ));
    }
    Ok((source, replacement, mode))
}

pub fn save_rule(
    connection: &Connection,
    project_id: &str,
    input: PronunciationRuleInput,
) -> ApiResult<Vec<PronunciationRule>> {
    storage::get_project(connection, project_id)?;
    let (source, replacement, mode) = validate_rule_input(&input)?;
    let timestamp = now();
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM pronunciation_rules WHERE project_id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    if input.id.is_none() && count as usize >= MAX_RULES {
        return Err(ApiError::validation(format!(
            "Le lexique est limité à {MAX_RULES} règles"
        )));
    }
    if let Some(id) = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        let changed = connection.execute(
            "UPDATE pronunciation_rules SET source = ?1, replacement = ?2, mode = ?3, updated_at = ?4 WHERE id = ?5 AND project_id = ?6",
            params![source, replacement, mode, timestamp, id, project_id],
        )?;
        if changed == 0 {
            return Err(ApiError::not_found("Règle de prononciation introuvable"));
        }
    } else {
        connection.execute(
            "INSERT INTO pronunciation_rules (id, project_id, source, replacement, mode, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) ON CONFLICT(project_id, source) DO UPDATE SET replacement = excluded.replacement, mode = excluded.mode, updated_at = excluded.updated_at",
            params![
                Uuid::new_v4().to_string(),
                project_id,
                source,
                replacement,
                mode,
                timestamp
            ],
        )?;
    }
    list_rules(connection, project_id)
}

pub fn delete_rule(
    connection: &Connection,
    project_id: &str,
    id: &str,
) -> ApiResult<Vec<PronunciationRule>> {
    storage::get_project(connection, project_id)?;
    let changed = connection.execute(
        "DELETE FROM pronunciation_rules WHERE id = ?1 AND project_id = ?2",
        params![id, project_id],
    )?;
    if changed == 0 {
        return Err(ApiError::not_found("Règle de prononciation introuvable"));
    }
    list_rules(connection, project_id)
}

pub fn seed_default_rules(
    connection: &Connection,
    project_id: &str,
) -> ApiResult<Vec<PronunciationRule>> {
    let timestamp = now();
    for (source, replacement, mode) in DEFAULT_RULES {
        connection.execute(
            "INSERT OR IGNORE INTO pronunciation_rules (id, project_id, source, replacement, mode, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                Uuid::new_v4().to_string(),
                project_id,
                source,
                replacement,
                mode,
                timestamp
            ],
        )?;
    }
    list_rules(connection, project_id)
}

fn match_case(original: &str, replacement: &str) -> String {
    let letters: Vec<char> = original.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| c.is_uppercase()) {
        return replacement.to_uppercase();
    }
    let first = original.chars().find(|c| c.is_alphabetic());
    if first.is_some_and(|c| c.is_uppercase()) {
        let mut chars = replacement.chars();
        if let Some(head) = chars.next() {
            return head.to_uppercase().chain(chars).collect();
        }
    }
    replacement.to_string()
}

pub fn apply_rules(
    text: &str,
    rules: &[PronunciationRule],
    allow_ipa: bool,
) -> (String, Vec<AppliedPronunciationRule>) {
    let mut active: Vec<&PronunciationRule> = rules
        .iter()
        .filter(|rule| allow_ipa || rule.mode != "ipa")
        .filter(|rule| !rule.source.trim().is_empty())
        .collect();
    active.sort_by_key(|rule| std::cmp::Reverse(rule.source.chars().count()));
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut output = String::new();
    let mut applied = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let mut matched = false;
        for rule in &active {
            let source: Vec<char> = rule.source.chars().collect();
            if source.is_empty() || index + source.len() > chars.len() {
                continue;
            }
            let lower_source: Vec<char> = source
                .iter()
                .map(|c| c.to_lowercase().next().unwrap_or(*c))
                .collect();
            if lower[index..index + source.len()] != lower_source[..] {
                continue;
            }
            let before_ok = index == 0 || !chars[index - 1].is_alphanumeric();
            let after = index + source.len();
            let after_ok = after == chars.len() || !chars[after].is_alphanumeric();
            if !before_ok || !after_ok {
                continue;
            }
            let original: String = chars[index..after].iter().collect();
            if rule.mode == "ipa" {
                output.push_str(&format!("[[{}]]", rule.replacement));
            } else {
                output.push_str(&match_case(&original, &rule.replacement));
            }
            let entry = AppliedPronunciationRule {
                source: rule.source.clone(),
                replacement: rule.replacement.clone(),
                mode: rule.mode.clone(),
            };
            if !applied.contains(&entry) {
                applied.push(entry);
            }
            index = after;
            matched = true;
            break;
        }
        if !matched {
            output.push(chars[index]);
            index += 1;
        }
    }
    (output, applied)
}

pub fn detect_candidates(text: &str) -> Vec<String> {
    let mut candidates: Vec<String> = Vec::new();
    let mut sentence_start = true;
    for raw in text.split_whitespace() {
        let token: String = raw
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')
            .to_string();
        if token.is_empty() {
            continue;
        }
        let token = token
            .rsplit_once('\'')
            .map(|(_, rest)| rest.to_string())
            .unwrap_or(token);
        let has_digit = token.chars().any(|c| c.is_ascii_digit());
        let letters: Vec<char> = token.chars().filter(|c| c.is_alphabetic()).collect();
        let all_caps = letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase());
        let capitalized = letters.first().is_some_and(|c| c.is_uppercase())
            && letters.iter().skip(1).any(|c| c.is_lowercase());
        let candidate = has_digit || all_caps || (capitalized && !sentence_start);
        if candidate && !candidates.contains(&token) {
            candidates.push(token);
        }
        sentence_start = raw
            .chars()
            .last()
            .is_some_and(|c| matches!(c, '.' | '!' | '?' | ':' | ';'));
    }
    candidates
}

pub fn preview(
    connection: &Connection,
    project_id: &str,
    text: &str,
) -> ApiResult<PronunciationPreview> {
    let rules = list_rules(connection, project_id)?;
    let (transformed, applied_rules) = apply_rules(text, &rules, true);
    Ok(PronunciationPreview {
        original: text.to_string(),
        transformed,
        applied_rules,
        candidates: detect_candidates(text),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KokoroPhonemePlan {
    pub phonemes: String,
    pub applied_rules: Vec<AppliedPronunciationRule>,
    pub used_ipa: bool,
}

/// Convertit une notation IPA (ex. `aksˈum`, `/tɛf/`, `[[sabˈa]]`) vers
/// l'alphabet phonétique Kokoro. Les symboles inconnus sont refusés pour
/// éviter une prononciation silencieusement fausse.
pub fn normalize_ipa_for_kokoro(raw: &str) -> Result<String, String> {
    let mut value = raw.trim();
    loop {
        if value.starts_with("[[") && value.ends_with("]]") && value.len() >= 4 {
            value = value[2..value.len() - 2].trim();
        } else if value.len() >= 2
            && ((value.starts_with('/') && value.ends_with('/'))
                || (value.starts_with('[') && value.ends_with(']')))
        {
            value = value[1..value.len() - 1].trim();
        } else {
            break;
        }
    }
    let mut out = String::new();
    let mut known = 0usize;
    for ch in value.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        let mapped = match ch {
            'g' | 'G' => 'ɡ',
            'r' | 'R' => 'ʁ',
            '\'' => 'ˈ',
            _ => ch,
        };
        if kokoro_micro::g2p::is_known(mapped) {
            out.push(mapped);
            known += 1;
        } else {
            return Err(format!("Symbole IPA non supporté par Kokoro: '{ch}'"));
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if known == 0 || out.is_empty() {
        return Err("Prononciation IPA vide".to_string());
    }
    Ok(out)
}

fn push_kokoro_text_segment(segment: &str, pieces: &mut Vec<String>) -> ApiResult<()> {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let phonemes = kokoro_micro::g2p::phonemize(trimmed, kokoro_micro::Lang::French)
        .map_err(|error| ApiError::validation(format!("Phonémisation Kokoro: {error}")))?;
    let phonemes = phonemes.trim();
    if !phonemes.is_empty() {
        pieces.push(phonemes.to_string());
    }
    Ok(())
}

/// Construit la séquence de phonèmes Kokoro d'un texte en remplaçant les
/// occurrences de règles `ipa` par leurs phonèmes exacts, et en phonémisant
/// le reste du texte français. Sert uniquement à la synthèse locale : le
/// texte original et les sous-titres restent inchangés.
pub fn kokoro_phoneme_plan(
    text: &str,
    rules: &[PronunciationRule],
) -> ApiResult<KokoroPhonemePlan> {
    let (marked, applied_rules) = apply_rules(text, rules, true);
    let mut pieces = Vec::new();
    let mut used_ipa = false;
    let mut rest = marked.as_str();
    while let Some(start) = rest.find("[[") {
        push_kokoro_text_segment(&rest[..start], &mut pieces)?;
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            return Err(ApiError::validation("Marqueur IPA non fermé"));
        };
        let phonemes =
            normalize_ipa_for_kokoro(&after[..end]).map_err(|error| ApiError::validation(error))?;
        pieces.push(phonemes);
        used_ipa = true;
        rest = &after[end + 2..];
    }
    push_kokoro_text_segment(rest, &mut pieces)?;
    let mut phonemes = pieces.join(" ");
    for punctuation in [".", ",", ";", ":", "!", "?", "…", ")", "”", "»"] {
        phonemes = phonemes.replace(&format!(" {punctuation}"), punctuation);
    }
    for punctuation in ["(", "“", "«"] {
        phonemes = phonemes.replace(&format!("{punctuation} "), punctuation);
    }
    let phonemes = phonemes.trim().to_string();
    if phonemes.is_empty() {
        return Err(ApiError::validation("Phonèmes Kokoro vides"));
    }
    Ok(KokoroPhonemePlan {
        phonemes,
        applied_rules,
        used_ipa,
    })
}

pub fn export_json(connection: &Connection, project_id: &str) -> ApiResult<String> {
    let rules = list_rules(connection, project_id)?;
    let payload: Vec<Value> = rules
        .iter()
        .map(|rule| {
            serde_json::json!({
                "source": rule.source,
                "replacement": rule.replacement,
                "mode": rule.mode,
            })
        })
        .collect();
    Ok(serde_json::to_string_pretty(&payload)?)
}

pub fn import_json(
    connection: &Connection,
    project_id: &str,
    content: &str,
) -> ApiResult<Vec<PronunciationRule>> {
    storage::get_project(connection, project_id)?;
    if content.len() > 500_000 {
        return Err(ApiError::validation("Lexique JSON trop volumineux"));
    }
    let value: Value = serde_json::from_str(content)
        .map_err(|error| ApiError::validation(format!("JSON de lexique invalide: {error}")))?;
    let entries = value
        .as_array()
        .ok_or_else(|| ApiError::validation("Le lexique JSON doit être un tableau de règles"))?;
    if entries.len() > MAX_RULES {
        return Err(ApiError::validation(format!(
            "Le lexique est limité à {MAX_RULES} règles"
        )));
    }
    let timestamp = now();
    for entry in entries {
        let source = entry
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let replacement = entry
            .get("replacement")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mode = entry
            .get("mode")
            .and_then(Value::as_str)
            .map(str::to_string);
        let (source, replacement, mode) = validate_rule_input(&PronunciationRuleInput {
            id: None,
            source: source.to_string(),
            replacement: replacement.to_string(),
            mode,
        })?;
        connection.execute(
            "INSERT INTO pronunciation_rules (id, project_id, source, replacement, mode, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) ON CONFLICT(project_id, source) DO UPDATE SET replacement = excluded.replacement, mode = excluded.mode, updated_at = excluded.updated_at",
            params![
                Uuid::new_v4().to_string(),
                project_id,
                source,
                replacement,
                mode,
                timestamp
            ],
        )?;
    }
    list_rules(connection, project_id)
}

pub fn export_file(project_id: &str, destination: &str, content: &str) -> ApiResult<String> {
    let destination = destination.trim();
    if destination.is_empty() {
        return Err(ApiError::validation("Chemin d'export vide"));
    }
    let path = std::path::PathBuf::from(destination);
    if path.is_dir() {
        return Err(ApiError::validation(
            "La destination d'export doit être un fichier",
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let _ = project_id;
    std::fs::write(&path, content)?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::StoragePaths;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Connection, crate::models::Project) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = storage::create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Lexique".into(),
                ..Default::default()
            },
        )
        .unwrap();
        (dir, connection, project)
    }

    #[test]
    fn applies_whole_words_case_insensitively_and_keeps_ipa_optional() {
        let (_dir, connection, project) = setup();
        let rules = list_rules(&connection, &project.id).unwrap();
        let (text, applied) = apply_rules("Makeda et makeda, pas Makedax.", &rules, false);
        assert_eq!(text, "Makéda et Makéda, pas Makedax.");
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].source, "Makeda");
        let (ortho, applied_ortho) = apply_rules("Axoum et teff et Saba.", &rules, false);
        assert_eq!(ortho, "Aksoum et tèf et Saba.");
        assert_eq!(applied_ortho.len(), 2);
        let (with_ipa, applied_ipa) = apply_rules(
            "Axoum",
            &[PronunciationRule {
                id: "ipa-1".into(),
                project_id: project.id.clone(),
                source: "Axoum".into(),
                replacement: "aksˈum".into(),
                mode: "ipa".into(),
                created_at: String::new(),
                updated_at: String::new(),
            }],
            true,
        );
        assert_eq!(with_ipa, "[[aksˈum]]");
        assert_eq!(applied_ipa.len(), 1);
    }

    #[test]
    fn saves_updates_deletes_rules_and_exports_imports_json() {
        let (_dir, connection, project) = setup();
        let rules = save_rule(
            &connection,
            &project.id,
            PronunciationRuleInput {
                id: None,
                source: "Fils".into(),
                replacement: "fis".into(),
                mode: Some("orthographic".into()),
            },
        )
        .unwrap();
        let rule = rules.iter().find(|rule| rule.source == "Fils").unwrap();
        let updated = save_rule(
            &connection,
            &project.id,
            PronunciationRuleInput {
                id: Some(rule.id.clone()),
                source: "Fils".into(),
                replacement: "fisse".into(),
                mode: None,
            },
        )
        .unwrap();
        assert!(updated
            .iter()
            .any(|entry| entry.id == rule.id && entry.replacement == "fisse"));
        let exported = export_json(&connection, &project.id).unwrap();
        assert!(exported.contains("\"source\": \"Fils\""));
        let rules_after_delete = delete_rule(&connection, &project.id, &rule.id).unwrap();
        assert!(!rules_after_delete.iter().any(|entry| entry.id == rule.id));
        let imported = import_json(&connection, &project.id, &exported).unwrap();
        assert!(imported
            .iter()
            .any(|entry| entry.source == "Fils" && entry.replacement == "fisse"));
    }

    #[test]
    fn detects_candidates_and_previews() {
        let (_dir, connection, project) = setup();
        let preview = preview(
            &connection,
            &project.id,
            "Makeda vit en 1984 avec l'UNESCO.",
        )
        .unwrap();
        assert!(preview.candidates.contains(&"1984".to_string()));
        assert!(preview.candidates.contains(&"UNESCO".to_string()));
        assert!(preview.transformed.contains("Makéda"));
        assert!(!preview.applied_rules.is_empty());
    }

    #[test]
    fn builds_kokoro_phoneme_plan_with_explicit_ipa_override() {
        let (_dir, connection, project) = setup();
        save_rule(
            &connection,
            &project.id,
            PronunciationRuleInput {
                id: None,
                source: "Axoum".into(),
                replacement: "aksˈum".into(),
                mode: Some("ipa".into()),
            },
        )
        .unwrap();
        let rules = list_rules(&connection, &project.id).unwrap();
        let plan = kokoro_phoneme_plan("Axoum est loin.", &rules).unwrap();
        assert!(plan.used_ipa);
        assert!(plan.phonemes.contains("aksˈum"));
        assert!(plan
            .applied_rules
            .iter()
            .any(|rule| rule.source == "Axoum" && rule.mode == "ipa"));
        assert_eq!(normalize_ipa_for_kokoro("/aksˈum/").unwrap(), "aksˈum");
        assert_eq!(normalize_ipa_for_kokoro("[[tɛf]]").unwrap(), "tɛf");
        assert_eq!(normalize_ipa_for_kokoro("gʁɑ̃").unwrap(), "ɡʁɑ̃");
        assert!(normalize_ipa_for_kokoro("☃").is_err());
    }

    #[test]
    fn preview_applies_orthographic_rules_and_marks_ipa() {
        let (_dir, connection, project) = setup();
        save_rule(
            &connection,
            &project.id,
            PronunciationRuleInput {
                id: None,
                source: "Saba".into(),
                replacement: "sabˈa".into(),
                mode: Some("ipa".into()),
            },
        )
        .unwrap();
        let preview = preview(&connection, &project.id, "Makeda et Saba.").unwrap();
        assert_eq!(preview.transformed, "Makéda et [[sabˈa]].");
    }
}
