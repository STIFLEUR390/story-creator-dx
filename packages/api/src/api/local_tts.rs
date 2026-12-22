use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{LocalTtsVoice, LocalVoiceDownloadEvent};

#[post("/api/local_tts_list_voices")]
pub async fn local_tts_list_voices() -> ApiResult<Vec<LocalTtsVoice>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        Ok(crate::local_tts::list_voices(&state.paths))
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/local_tts_download_status")]
pub async fn local_tts_download_status(
    voice_id: String,
) -> ApiResult<Option<LocalVoiceDownloadEvent>> {
    #[cfg(feature = "server")]
    {
        Ok(crate::local_tts::download_status(&voice_id))
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = voice_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/local_tts_cancel_download")]
pub async fn local_tts_cancel_download(voice_id: String) -> ApiResult<bool> {
    #[cfg(feature = "server")]
    {
        Ok(crate::local_tts::cancel_download(&voice_id))
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = voice_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/local_tts_delete_voice")]
pub async fn local_tts_delete_voice(voice_id: String) -> ApiResult<Vec<LocalTtsVoice>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        crate::local_tts::delete_voice(&state.paths, &voice_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = voice_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/local_tts_download_voice")]
pub async fn local_tts_download_voice(voice_id: String) -> ApiResult<LocalTtsVoice> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let voice = crate::local_tts::list_voices(&state.paths)
            .into_iter()
            .find(|entry| entry.id == voice_id || voice_id == crate::kokoro::DEFAULT_VOICE)
            .ok_or_else(|| {
                crate::error::ApiError::not_found(format!("Modèle local inconnu: {voice_id}"))
            })?;
        if voice.downloaded {
            return Ok(voice);
        }
        let total_bytes = (voice.bytes + voice.config_bytes).max(1) as u64;
        let tracker = crate::local_tts::begin_download(&voice.id, total_bytes)?;
        let cancel = tracker.cancel_handle();
        let paths = state.paths.clone();
        let result = async {
            let client = crate::local_tts::download_client()?;
            let (model, voices) = crate::local_tts::model_paths(&paths);
            let model_name = model
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| crate::kokoro::DEFAULT_VOICE.to_string());
            tracker.report_progress(&model_name, 0, total_bytes);
            let model_tracker = tracker.clone();
            crate::local_tts::download_file(
                &client,
                &voice.url,
                &model,
                &voice.sha256,
                voice.bytes as u64,
                cancel.as_ref(),
                move |downloaded| {
                    model_tracker.report_progress(
                        &model_name,
                        downloaded.min(voice.bytes.max(0) as u64),
                        total_bytes,
                    );
                },
            )
            .await?;
            let config_name = voices
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "voices-v1.0.bin".to_string());
            tracker.report_progress(&config_name, voice.bytes.max(0) as u64, total_bytes);
            let config_tracker = tracker.clone();
            crate::local_tts::download_file(
                &client,
                &voice.config_url,
                &voices,
                &voice.config_sha256,
                voice.config_bytes as u64,
                cancel.as_ref(),
                move |downloaded| {
                    config_tracker.report_progress(
                        &config_name,
                        voice.bytes.max(0) as u64
                            + downloaded.min(voice.config_bytes.max(0) as u64),
                        total_bytes,
                    );
                },
            )
            .await?;
            Ok::<(), crate::error::ApiError>(())
        }
        .await;
        match &result {
            Ok(()) => tracker.finish("done", None),
            Err(error) => {
                let status = if error.code == "DOWNLOAD_CANCELLED" {
                    "cancelled"
                } else {
                    "error"
                };
                tracker.finish(status, Some(error.message.clone()));
            }
        }
        result?;
        crate::local_tts::list_voices(&paths)
            .into_iter()
            .find(|entry| entry.id == voice.id)
            .ok_or_else(|| crate::error::ApiError::not_found("Modèle local introuvable"))
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = voice_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}
