use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{FileTransfer, StagedUpload};

#[post("/api/upload_stage_file")]
pub async fn upload_stage_file(file_name: String, data_base64: String) -> ApiResult<StagedUpload> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let (path, name, bytes) =
            crate::transfer::stage_upload(&state.paths, &file_name, &data_base64)?;
        Ok(StagedUpload {
            path: path.to_string_lossy().to_string(),
            name,
            bytes,
        })
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (file_name, data_base64);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/upload_discard_file")]
pub async fn upload_discard_file(path: String) -> ApiResult<bool> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        crate::transfer::discard_upload(&state.paths, &path)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = path;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_export_zip_transfer")]
pub async fn project_export_zip_transfer(id: String) -> ApiResult<FileTransfer> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::transfer::export_project_zip_transfer(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
