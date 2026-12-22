#[cfg(feature = "server")]
use base64::Engine;
use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    PhoneticRewriteInput, PhoneticRewriteResult, PronunciationPreview, PronunciationRule,
    PronunciationRuleInput, PronunciationSynthesizePreview, TtsSynthesizeInput,
};

#[post("/api/pronunciation_rules_list")]
pub async fn pronunciation_rules_list(project_id: String) -> ApiResult<Vec<PronunciationRule>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::pronunciation::list_rules(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_rule_save")]
pub async fn pronunciation_rule_save(
    project_id: String,
    input: PronunciationRuleInput,
) -> ApiResult<Vec<PronunciationRule>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let rules = crate::pronunciation::save_rule(&connection, &project_id, input)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &project_id)?;
        Ok(rules)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_rule_delete")]
pub async fn pronunciation_rule_delete(
    project_id: String,
    id: String,
) -> ApiResult<Vec<PronunciationRule>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let rules = crate::pronunciation::delete_rule(&connection, &project_id, &id)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &project_id)?;
        Ok(rules)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_rules_seed")]
pub async fn pronunciation_rules_seed(project_id: String) -> ApiResult<Vec<PronunciationRule>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let rules = crate::pronunciation::seed_default_rules(&connection, &project_id)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &project_id)?;
        Ok(rules)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_preview")]
pub async fn pronunciation_preview(
    project_id: String,
    text: String,
) -> ApiResult<PronunciationPreview> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::pronunciation::preview(&connection, &project_id, &text)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, text);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_synthesize_preview")]
pub async fn pronunciation_synthesize_preview(
    project_id: String,
    input: TtsSynthesizeInput,
) -> ApiResult<PronunciationSynthesizePreview> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        let (transformed, request_text, applied_rules, phoneme_text, resolved_profile_id) = {
            let connection = state.lock_db()?;
            let project = crate::storage::get_project(&connection, &project_id)?;
            let profile_id = input
                .voice_profile_id
                .clone()
                .filter(|value| !value.trim().is_empty())
                .or(project.voice_profile_id.clone())
                .or_else(|| {
                    crate::presets::list_voice_profiles(&connection, Some(&project_id))
                        .ok()
                        .and_then(|profiles| profiles.into_iter().next().map(|profile| profile.id))
                });
            let rules = crate::pronunciation::list_rules(&connection, &project_id)?;
            let (orthographic, _) = crate::pronunciation::apply_rules(&input.text, &rules, false);
            let (transformed, applied) =
                crate::pronunciation::apply_rules(&input.text, &rules, true);
            let phoneme_text =
                match crate::pronunciation::kokoro_phoneme_plan(&orthographic, &rules) {
                    Ok(plan) if plan.used_ipa => Some(plan.phonemes),
                    _ => None,
                };
            (transformed, orthographic, applied, phoneme_text, profile_id)
        };
        let original = input.text.clone();
        let mut request = input;
        request.project_id = Some(project_id);
        if request.voice_profile_id.is_none() {
            request.voice_profile_id = resolved_profile_id;
        }
        request.text = request_text;
        request.phoneme_text = phoneme_text;
        request.response_format = Some("wav".to_string());
        let result =
            crate::tts::synthesize_speech_default(db, &state.paths, &state.http, request).await?;
        let bytes = crate::security::read_file_limited(
            std::path::Path::new(&result.path),
            20 * 1024 * 1024,
        )?;
        let data_url = format!(
            "data:audio/wav;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        );
        Ok(PronunciationSynthesizePreview {
            original,
            transformed,
            applied_rules,
            result,
            mime_type: "audio/wav".to_string(),
            data_url,
        })
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_lexicon_export")]
pub async fn pronunciation_lexicon_export(project_id: String) -> ApiResult<String> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::pronunciation::export_json(&connection, &project_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_lexicon_export_file")]
pub async fn pronunciation_lexicon_export_file(
    project_id: String,
    destination: String,
) -> ApiResult<String> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let content = crate::pronunciation::export_json(&connection, &project_id)?;
        crate::pronunciation::export_file(&project_id, &destination, &content)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, destination);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_lexicon_import")]
pub async fn pronunciation_lexicon_import(
    project_id: String,
    json: String,
) -> ApiResult<Vec<PronunciationRule>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        let rules = crate::pronunciation::import_json(&connection, &project_id, &json)?;
        crate::storage::sync_project_manifest(&connection, &state.paths, &project_id)?;
        Ok(rules)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, json);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/pronunciation_rewrite_text")]
pub async fn pronunciation_rewrite_text(
    project_id: String,
    input: PhoneticRewriteInput,
) -> ApiResult<PhoneticRewriteResult> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&project_id)?;
        let state = crate::state::state()?;
        let db = std::sync::Arc::clone(&state.db);
        crate::phonetic::rewrite_line(
            db,
            &project_id,
            &input.text,
            crate::phonetic::RewriteOptions {
                provider_id: input.provider_id,
                model: input.model,
                instructions: input.instructions,
            },
        )
        .await
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (project_id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
