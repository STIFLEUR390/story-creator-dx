use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;

use crate::error::{ApiError, ApiResult};
use crate::models::{
    AppliedPronunciationRule, JsonSchemaSpec, PhoneticRewriteResult, ProviderTextRequest,
};
use crate::pronunciation;
use crate::providers;
use crate::storage;

#[derive(Debug, Clone, Default)]
pub struct RewriteOptions {
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instructions: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LlmDraft {
    #[serde(rename = "synthesizedText")]
    synthesized_text: String,
    #[serde(rename = "appliedRules", default)]
    applied_rules: Vec<String>,
    #[serde(default)]
    warnings: Vec<String>,
}

const SYSTEM_PROMPT: &str = "Tu es l'agent de prétraitement phonétique français de Story Creator DX pour le moteur TTS local Kokoro-82M (voix ff_siwis) et le TTS cloud compatible OpenAI.
Réécris le texte fourni en orthographe française naturelle pour que le TTS le prononce correctement, SANS changer le sens, SANS traduire, SANS résumer, SANS ajouter d'information.
Règles impératives :
- Sortie française uniquement, texte brut d'une seule ligne, sans markdown, listes, guillemets décoratifs, emoji, SSML, balises, ni phonèmes IPA (jamais de [[...]]).
- Remplace les chiffres, dates, heures, pourcentages, montants, unités et ordinaux par leur lecture en toutes lettres (ex. 1984 -> mille neuf cent quatre-vingt-quatre ; 250 -> deux cent cinquante ; 21 -> vingt et un).
- Développe les abréviations courantes (M. -> Monsieur, Mme -> Madame, Dr -> Docteur, av. -> avenue) et adapte les sigles à leur lecture naturelle (UNESCO -> Unesco ; sigle épelé si nécessaire).
- Corrige uniquement les homographes ou liaisons réellement ambigus (est, plus, tous, fils...), avec parcimonie ; ne réécris pas systématiquement le texte.
- Conserve la ponctuation utile et des phrases naturelles ; ne mets pas de virgules décoratives.
- Respecte strictement le lexique fourni : ne contredis jamais une réécriture du lexique.
- En cas de doute, conserve le texte.
Réponds uniquement avec l'objet JSON demandé : synthesizedText (texte réécrit), appliedRules (liste courte des règles appliquées), warnings (liste éventuelle).";

fn schema() -> JsonSchemaSpec {
    JsonSchemaSpec {
        name: "phonetic_rewrite".into(),
        description: Some("Réécriture orthographique française pour synthèse vocale.".into()),
        schema: json!({
            "type": "object",
            "properties": {
                "synthesizedText": {"type": "string"},
                "appliedRules": {"type": "array", "items": {"type": "string"}},
                "warnings": {"type": "array", "items": {"type": "string"}}
            },
            "required": ["synthesizedText", "appliedRules", "warnings"],
            "additionalProperties": false
        }),
    }
}

fn validate_rewrite(original: &str, candidate: &str) -> Result<String, String> {
    let cleaned = candidate.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err("Réécriture vide".to_string());
    }
    if cleaned.chars().count() > 4000 {
        return Err("Réécriture trop longue (max 4000 caractères)".to_string());
    }
    let max_chars = original
        .chars()
        .count()
        .saturating_mul(4)
        .saturating_add(200);
    if cleaned.chars().count() > max_chars {
        return Err("Réécriture disproportionnée par rapport au texte source".to_string());
    }
    for forbidden in [
        "```", "**", "[[", "]]", "<break", "<prosody", "<speak", "http://", "https://",
    ] {
        if cleaned.to_lowercase().contains(forbidden) {
            return Err(format!("Réécriture interdite (contient {forbidden})"));
        }
    }
    if cleaned.contains('<') || cleaned.contains('>') {
        return Err("Balises interdites dans la réécriture phonétique".to_string());
    }
    Ok(cleaned)
}

/// Réécrit une ligne pour la synthèse en appliquant d'abord le lexique
/// déterministe, puis l'agent LLM phonétique si un provider est disponible.
/// En cas d'échec du LLM ou de sortie invalide, repli sur le seul lexique.
pub async fn rewrite_line(
    db: Arc<Mutex<Connection>>,
    project_id: &str,
    text: &str,
    options: RewriteOptions,
) -> ApiResult<PhoneticRewriteResult> {
    let original = text.trim().to_string();
    if original.is_empty() {
        return Err(ApiError::validation(
            "Le texte à réécrire ne peut pas être vide",
        ));
    }
    if original.chars().count() > 8000 {
        return Err(ApiError::validation(
            "Le texte à réécrire ne peut pas dépasser 8000 caractères",
        ));
    }
    let rules = {
        let connection = db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
        storage::get_project(&connection, project_id)?;
        pronunciation::list_rules(&connection, project_id)?
    };
    let (lexicon_text, lexicon_applied) = pronunciation::apply_rules(&original, &rules, false);
    let fallback = |warning: String| PhoneticRewriteResult {
        original: original.clone(),
        transformed: lexicon_text.clone(),
        applied_rules: lexicon_applied.clone(),
        llm_applied_rules: Vec::new(),
        warnings: vec![warning],
        used_llm: false,
        provider_id: None,
        model: None,
    };

    let lexicon_prompt = if rules.is_empty() {
        "(aucune règle)".to_string()
    } else {
        rules
            .iter()
            .map(|rule| format!("{} -> {} ({})", rule.source, rule.replacement, rule.mode))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut prompt = format!(
        "Texte à normaliser (déjà réécrit par le lexique du projet) :\n{lexicon_text}\n\nLexique du projet (ne pas contredire) :\n{lexicon_prompt}"
    );
    if let Some(instructions) = options
        .instructions
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        prompt.push_str(&format!("\n\nConsigne supplémentaire : {instructions}"));
    }

    let response = match providers::generate_text(
        Arc::clone(&db),
        ProviderTextRequest {
            project_id: Some(project_id.to_string()),
            provider_id: options.provider_id.clone(),
            model: options.model.clone(),
            system: Some(SYSTEM_PROMPT.to_string()),
            prompt,
            json_schema: Some(schema()),
            temperature: Some(0.1),
            max_tokens: Some(2000),
        },
    )
    .await
    {
        Ok(response) => response,
        Err(error) => return Ok(fallback(format!("Repli lexique : {}", error.message))),
    };

    let parsed: LlmDraft = match response.json.clone() {
        Some(value) => match serde_json::from_value(value) {
            Ok(parsed) => parsed,
            Err(error) => {
                return Ok(fallback(format!(
                    "Repli lexique : sortie JSON invalide ({error})"
                )))
            }
        },
        None => match serde_json::from_str::<LlmDraft>(&response.text) {
            Ok(parsed) => parsed,
            Err(error) => {
                return Ok(fallback(format!(
                    "Repli lexique : sortie LLM non JSON ({error})"
                )))
            }
        },
    };
    let cleaned = match validate_rewrite(&lexicon_text, &parsed.synthesized_text) {
        Ok(cleaned) => cleaned,
        Err(error) => return Ok(fallback(format!("Repli lexique : {error}"))),
    };
    let (transformed, enforced) = pronunciation::apply_rules(&cleaned, &rules, false);
    let mut applied_rules: Vec<AppliedPronunciationRule> = lexicon_applied;
    for rule in enforced {
        if !applied_rules.contains(&rule) {
            applied_rules.push(rule);
        }
    }
    let llm_applied_rules = parsed
        .applied_rules
        .into_iter()
        .map(|rule| rule.trim().to_string())
        .filter(|rule| !rule.is_empty())
        .take(30)
        .collect();
    let warnings = parsed
        .warnings
        .into_iter()
        .map(|warning| warning.trim().to_string())
        .filter(|warning| !warning.is_empty())
        .take(10)
        .collect();
    Ok(PhoneticRewriteResult {
        original,
        transformed,
        applied_rules,
        llm_applied_rules,
        warnings,
        used_llm: true,
        provider_id: Some(response.provider_id),
        model: Some(response.model),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::{create_project, StoragePaths};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::Duration;
    use tempfile::tempdir;

    struct MockLlm {
        base_url: String,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
        last_body: Arc<Mutex<serde_json::Value>>,
    }

    impl MockLlm {
        fn start(content: String) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let last_body = Arc::new(Mutex::new(json!({})));
            let stop_ref = Arc::clone(&stop);
            let last_ref = Arc::clone(&last_body);
            let handle = thread::spawn(move || {
                while !stop_ref.load(std::sync::atomic::Ordering::SeqCst) {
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
                                let body = String::from_utf8_lossy(&buffer[end..]).to_string();
                                *last_ref.lock().unwrap() =
                                    serde_json::from_str(&body).unwrap_or_else(|_| json!({}));
                                let response = json!({
                                    "id": "chatcmpl-phonetic",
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

    impl Drop for MockLlm {
        fn drop(&mut self) {
            self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn setup(
        base_url: &str,
        provider_id: &str,
    ) -> (tempfile::TempDir, Arc<Mutex<Connection>>, String) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let var = crate::secrets::env_var_name(provider_id);
        unsafe {
            std::env::set_var(&var, "test-key");
        }
        providers::create_provider(
            &connection,
            crate::models::CreateProviderInput {
                id: Some(provider_id.into()),
                name: "Phonetic".into(),
                base_url: base_url.into(),
                priority: Some(1),
                models: Some(crate::models::ProviderModels {
                    text: vec!["auto".into()],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Phonétique".into(),
                ..Default::default()
            },
        )
        .unwrap();
        (dir, Arc::new(Mutex::new(connection)), project.id)
    }

    #[tokio::test]
    async fn rewrites_with_llm_and_enforces_lexicon() {
        let content = json!({
            "synthesizedText": "En mille neuf cent quatre-vingt-quatre, Makeda partit.",
            "appliedRules": ["1984 -> mille neuf cent quatre-vingt-quatre"],
            "warnings": []
        })
        .to_string();
        let server = MockLlm::start(content);
        let (_dir, db, project_id) = setup(&server.base_url, "phonetic-test-ok");
        let result = rewrite_line(
            db,
            &project_id,
            "En 1984, Makeda partit.",
            RewriteOptions {
                provider_id: Some("phonetic-test-ok".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(result.used_llm);
        assert_eq!(result.provider_id.as_deref(), Some("phonetic-test-ok"));
        assert_eq!(
            result.transformed,
            "En mille neuf cent quatre-vingt-quatre, Makéda partit."
        );
        assert!(!result.applied_rules.is_empty());
        assert_eq!(result.llm_applied_rules.len(), 1);
        let payload = server.last_body.lock().unwrap().clone();
        let messages = payload["messages"].as_array().unwrap();
        let joined = messages
            .iter()
            .map(|m| m["content"].as_str().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Kokoro-82M"));
        assert!(joined.contains("Makeda -> Makéda"));
        assert!(joined.contains("phonèmes IPA"));
        assert!(payload.get("response_format").is_some());
        unsafe {
            std::env::remove_var(crate::secrets::env_var_name("phonetic-test-ok"));
        }
    }

    #[tokio::test]
    async fn falls_back_to_lexicon_on_invalid_llm_output() {
        let content = json!({
            "synthesizedText": "[[makeda]] <break time=\"2s\"/>",
            "appliedRules": [],
            "warnings": []
        })
        .to_string();
        let server = MockLlm::start(content);
        let (_dir, db, project_id) = setup(&server.base_url, "phonetic-test-bad");
        let result = rewrite_line(
            db,
            &project_id,
            "Makeda part.",
            RewriteOptions {
                provider_id: Some("phonetic-test-bad".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(!result.used_llm);
        assert_eq!(result.transformed, "Makéda part.");
        assert!(result.warnings[0].contains("Repli lexique"));
        unsafe {
            std::env::remove_var(crate::secrets::env_var_name("phonetic-test-bad"));
        }
    }

    #[tokio::test]
    #[ignore = "requires a real FreeLLMAPI key in STORY_CREATOR_API_KEY_FREELLMAPI"]
    async fn real_freellmapi_rewrites_french_for_tts() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Phonétique réel".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let db = Arc::new(Mutex::new(connection));
        let result = rewrite_line(
            db,
            &project.id,
            "En 1984, Makeda avait 25 ans et 1,5 kg de teff.",
            RewriteOptions {
                provider_id: Some("freellmapi".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(result.used_llm, "warnings: {:?}", result.warnings);
        assert!(result.transformed.contains("Makéda"));
        assert!(result.transformed.contains("tèf"));
        assert!(!result.transformed.contains("1984"));
        assert!(!result.transformed.contains("[["));
    }
}
