use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::LocalTtsVoice;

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

#[post("/api/local_tts_cancel_download")]
pub async fn local_tts_cancel_download(voice_id: String) -> ApiResult<bool> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let downloads = state.downloads.lock().map_err(|_| {
            crate::error::ApiError::internal("Registre de téléchargements empoisonné")
        })?;
        if let Some(flag) = downloads.get(&voice_id) {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            return Ok(true);
        }
        Ok(false)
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
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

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
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut downloads = state.downloads.lock().map_err(|_| {
                crate::error::ApiError::internal("Registre de téléchargements empoisonné")
            })?;
            if downloads.contains_key(&voice.id) {
                return Err(crate::error::ApiError::conflict(
                    "Téléchargement Kokoro déjà en cours",
                ));
            }
            downloads.insert(voice.id.clone(), Arc::clone(&cancel));
        }
        let paths = state.paths.clone();
        let result = async {
            let client = crate::local_tts::download_client()?;
            let (model, voices) = crate::local_tts::model_paths(&paths);
            crate::local_tts::download_file(
                &client,
                &voice.url,
                &model,
                &voice.sha256,
                voice.bytes as u64,
                &cancel,
                |_| {},
            )
            .await?;
            crate::local_tts::download_file(
                &client,
                &voice.config_url,
                &voices,
                &voice.config_sha256,
                voice.config_bytes as u64,
                &cancel,
                |_| {},
            )
            .await?;
            Ok::<(), crate::error::ApiError>(())
        }
        .await;
        if let Ok(mut downloads) = state.downloads.lock() {
            downloads.remove(&voice.id);
        }
        if result.is_err() {
            cancel.store(false, Ordering::Relaxed);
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
