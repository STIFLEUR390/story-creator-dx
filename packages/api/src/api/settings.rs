use dioxus::prelude::*;

#[cfg(feature = "server")]
use crate::error::ApiError;
use crate::error::ApiResult;
use crate::models::{BinariesDiagnostic, SystemDiagnostic};

#[cfg(feature = "server")]
use fs2::{available_space, total_space};

#[cfg(feature = "server")]
fn directory_writable(directory: &std::path::Path) -> bool {
    if std::fs::create_dir_all(directory).is_err() {
        return false;
    }
    let probe = directory.join(format!(".write-probe-{}", uuid::Uuid::new_v4()));
    let ok = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[post("/api/settings_get")]
pub async fn settings_get(key: String) -> ApiResult<Option<String>> {
    #[cfg(feature = "server")]
    {
        let key = crate::security::validate_setting_key(&key)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::read_setting(&connection, key)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = key;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/settings_set")]
pub async fn settings_set(key: String, value: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let key = crate::security::validate_setting_key(&key)?;
        let value = crate::security::validate_setting_value(key, &value)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::write_setting(&connection, key, &value)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (key, value);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/settings_delete")]
pub async fn settings_delete(key: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let key = crate::security::validate_setting_key(&key)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::delete_setting(&connection, key)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = key;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/settings_binaries_diagnostic")]
pub async fn settings_binaries_diagnostic() -> ApiResult<BinariesDiagnostic> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        Ok(crate::binaries::diagnose(&connection))
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/settings_set_binary_path")]
pub async fn settings_set_binary_path(
    tool: String,
    path: Option<String>,
) -> ApiResult<BinariesDiagnostic> {
    #[cfg(feature = "server")]
    {
        let key = match tool.trim() {
            "ffmpeg" => "ffmpeg_path",
            "ffprobe" => "ffprobe_path",
            "piper" => "piper_path",
            other => {
                return Err(ApiError::validation(format!(
                    "Outil inconnu '{other}' (attendu: ffmpeg, ffprobe ou piper)"
                )));
            }
        };
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        match path {
            Some(value) if !value.trim().is_empty() => {
                let validated = crate::security::validate_setting_value(key, value.trim())?;
                crate::storage::write_setting(&connection, key, &validated)?;
            }
            _ => crate::storage::delete_setting(&connection, key)?,
        }
        Ok(crate::binaries::diagnose(&connection))
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (tool, path);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/settings_system_diagnostic")]
pub async fn settings_system_diagnostic() -> ApiResult<SystemDiagnostic> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let app_data_dir = &state.paths.app_data_dir;
        let cache_dir = state.paths.cache_dir(None, "diagnostic");
        Ok(SystemDiagnostic {
            app_data_dir: app_data_dir.to_string_lossy().to_string(),
            available_bytes: available_space(app_data_dir).unwrap_or(0),
            total_bytes: total_space(app_data_dir).unwrap_or(0),
            app_data_writable: directory_writable(app_data_dir),
            cache_writable: directory_writable(&cache_dir),
            temp_writable: directory_writable(&std::env::temp_dir()),
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        })
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
