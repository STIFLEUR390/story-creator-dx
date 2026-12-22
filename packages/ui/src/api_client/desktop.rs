use serde_json::json;

use api::error::ApiResult;
use api::models::{TextFileSelection, UpdateCheckResult};

use super::tracked;

pub async fn dialog_pick_file(purpose: String) -> ApiResult<Option<String>> {
    let args = json!({ "purpose": &purpose });
    tracked("dialog_pick_file", args, ::api::dialog_pick_file(purpose)).await
}

pub async fn dialog_pick_text_file() -> ApiResult<Option<TextFileSelection>> {
    tracked(
        "dialog_pick_text_file",
        json!({}),
        ::api::dialog_pick_text_file(),
    )
    .await
}

pub async fn dialog_pick_lexicon_file() -> ApiResult<Option<TextFileSelection>> {
    tracked(
        "dialog_pick_lexicon_file",
        json!({}),
        ::api::dialog_pick_lexicon_file(),
    )
    .await
}

pub async fn dialog_save_file(
    purpose: String,
    default_name: Option<String>,
) -> ApiResult<Option<String>> {
    let args = json!({ "purpose": &purpose, "defaultName": &default_name });
    tracked(
        "dialog_save_file",
        args,
        ::api::dialog_save_file(purpose, default_name),
    )
    .await
}

pub async fn open_external_url(url: String) -> ApiResult<()> {
    let args = json!({ "url": &url });
    tracked("open_external_url", args, ::api::open_external_url(url)).await
}

pub async fn notification_permission() -> ApiResult<String> {
    tracked(
        "notification_permission",
        json!({}),
        ::api::notification_permission(),
    )
    .await
}

pub async fn notification_request_permission() -> ApiResult<String> {
    tracked(
        "notification_request_permission",
        json!({}),
        ::api::notification_request_permission(),
    )
    .await
}

pub async fn notification_send(title: String, body: String) -> ApiResult<()> {
    let args = json!({ "title": &title, "body": &body });
    tracked(
        "notification_send",
        args,
        ::api::notification_send(title, body),
    )
    .await
}

pub async fn update_check() -> ApiResult<UpdateCheckResult> {
    tracked("update_check", json!({}), ::api::update_check()).await
}

pub async fn update_install() -> ApiResult<()> {
    tracked("update_install", json!({}), ::api::update_install()).await
}
