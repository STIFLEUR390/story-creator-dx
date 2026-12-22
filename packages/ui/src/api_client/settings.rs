use serde_json::json;

use api::error::ApiResult;
use api::models::{BinariesDiagnostic, SystemDiagnostic};

use super::tracked;

pub async fn settings_get(key: String) -> ApiResult<Option<String>> {
    let args = json!({ "key": &key });
    tracked("settings_get", args, ::api::settings_get(key)).await
}

pub async fn settings_set(key: String, value: String) -> ApiResult<()> {
    let args = json!({ "key": &key, "value": &value });
    tracked("settings_set", args, ::api::settings_set(key, value)).await
}

pub async fn settings_delete(key: String) -> ApiResult<()> {
    let args = json!({ "key": &key });
    tracked("settings_delete", args, ::api::settings_delete(key)).await
}

pub async fn settings_binaries_diagnostic() -> ApiResult<BinariesDiagnostic> {
    tracked(
        "settings_binaries_diagnostic",
        json!({}),
        ::api::settings_binaries_diagnostic(),
    )
    .await
}

pub async fn settings_set_binary_path(
    tool: String,
    path: Option<String>,
) -> ApiResult<BinariesDiagnostic> {
    let args = json!({ "tool": &tool, "path": &path });
    tracked(
        "settings_set_binary_path",
        args,
        ::api::settings_set_binary_path(tool, path),
    )
    .await
}

pub async fn settings_system_diagnostic() -> ApiResult<SystemDiagnostic> {
    tracked(
        "settings_system_diagnostic",
        json!({}),
        ::api::settings_system_diagnostic(),
    )
    .await
}
