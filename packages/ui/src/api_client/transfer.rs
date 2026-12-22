use serde_json::json;

use api::error::ApiResult;
use api::models::{FileTransfer, StagedUpload};

use super::tracked;

pub async fn upload_stage_file(file_name: String, data_base64: String) -> ApiResult<StagedUpload> {
    let args = json!({ "fileName": &file_name, "dataBase64": "[redacted]" });
    tracked(
        "upload_stage_file",
        args,
        ::api::upload_stage_file(file_name, data_base64),
    )
    .await
}

pub async fn upload_discard_file(path: String) -> ApiResult<bool> {
    let args = json!({ "path": &path });
    tracked(
        "upload_discard_file",
        args,
        ::api::upload_discard_file(path),
    )
    .await
}

pub async fn project_export_zip_transfer(id: String) -> ApiResult<FileTransfer> {
    let args = json!({ "id": &id });
    tracked(
        "project_export_zip_transfer",
        args,
        ::api::project_export_zip_transfer(id),
    )
    .await
}
