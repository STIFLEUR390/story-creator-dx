use serde_json::json;

use api::error::ApiResult;
use api::models::{
    PhoneticRewriteInput, PhoneticRewriteResult, PronunciationPreview, PronunciationRule,
    PronunciationRuleInput, PronunciationSynthesizePreview, TtsSynthesizeInput,
};

use super::tracked;

pub async fn pronunciation_rules_list(project_id: String) -> ApiResult<Vec<PronunciationRule>> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "pronunciation_rules_list",
        args,
        ::api::pronunciation_rules_list(project_id),
    )
    .await
}

pub async fn pronunciation_rule_save(
    project_id: String,
    input: PronunciationRuleInput,
) -> ApiResult<Vec<PronunciationRule>> {
    let args = json!({ "projectId": &project_id, "input": &input });
    tracked(
        "pronunciation_rule_save",
        args,
        ::api::pronunciation_rule_save(project_id, input),
    )
    .await
}

pub async fn pronunciation_rule_delete(
    project_id: String,
    id: String,
) -> ApiResult<Vec<PronunciationRule>> {
    let args = json!({ "projectId": &project_id, "id": &id });
    tracked(
        "pronunciation_rule_delete",
        args,
        ::api::pronunciation_rule_delete(project_id, id),
    )
    .await
}

pub async fn pronunciation_rules_seed(project_id: String) -> ApiResult<Vec<PronunciationRule>> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "pronunciation_rules_seed",
        args,
        ::api::pronunciation_rules_seed(project_id),
    )
    .await
}

pub async fn pronunciation_preview(
    project_id: String,
    text: String,
) -> ApiResult<PronunciationPreview> {
    let args = json!({ "projectId": &project_id, "text": &text });
    tracked(
        "pronunciation_preview",
        args,
        ::api::pronunciation_preview(project_id, text),
    )
    .await
}

pub async fn pronunciation_synthesize_preview(
    project_id: String,
    input: TtsSynthesizeInput,
) -> ApiResult<PronunciationSynthesizePreview> {
    let args = json!({ "projectId": &project_id, "input": &input });
    tracked(
        "pronunciation_synthesize_preview",
        args,
        ::api::pronunciation_synthesize_preview(project_id, input),
    )
    .await
}

pub async fn pronunciation_lexicon_export(project_id: String) -> ApiResult<String> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "pronunciation_lexicon_export",
        args,
        ::api::pronunciation_lexicon_export(project_id),
    )
    .await
}

pub async fn pronunciation_lexicon_import(
    project_id: String,
    json_text: String,
) -> ApiResult<Vec<PronunciationRule>> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "pronunciation_lexicon_import",
        args,
        ::api::pronunciation_lexicon_import(project_id, json_text),
    )
    .await
}

pub async fn pronunciation_rewrite_text(
    project_id: String,
    input: PhoneticRewriteInput,
) -> ApiResult<PhoneticRewriteResult> {
    let args = json!({ "projectId": &project_id, "input": &input });
    tracked(
        "pronunciation_rewrite_text",
        args,
        ::api::pronunciation_rewrite_text(project_id, input),
    )
    .await
}
