use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use kokoro_micro::TtsEngine;

use crate::error::{ApiError, ApiResult};
use crate::storage::StoragePaths;

pub const DEFAULT_VOICE: &str = "ff_siwis";
pub(crate) const MODEL_FILE_NAME: &str = "kokoro-v1.0.onnx";
pub(crate) const VOICES_FILE_NAME: &str = "voices-v1.0.bin";
pub(crate) const MODEL_URL: &str =
    "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.onnx";
pub(crate) const VOICES_URL: &str =
    "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin";
pub(crate) const MODEL_BYTES: u64 = 325_532_387;
pub(crate) const VOICES_BYTES: u64 = 28_214_398;
pub(crate) const MODEL_SHA256: &str =
    "7d5df8ecf7d4b1878015a32686053fd0eebe2bc377234608764cc0ef3636a6c5";
pub(crate) const VOICES_SHA256: &str =
    "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d";

type EngineCache = Mutex<HashMap<(PathBuf, PathBuf), Arc<TtsEngine>>>;
static ENGINES: OnceLock<EngineCache> = OnceLock::new();

fn engines() -> &'static EngineCache {
    ENGINES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Drop loaded Kokoro engines to release ONNX Runtime memory between long
/// operations (voice generation followed by rendering on a small server).
pub fn clear_engine_cache() {
    if let Some(cache) = ENGINES.get() {
        cache
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clear();
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

/// Model files live under `<app_data>/models/kokoro/`; both paths can be
/// overridden individually with `STORY_CREATOR_KOKORO_MODEL_PATH` and
/// `STORY_CREATOR_KOKORO_VOICES_PATH`.
pub fn model_paths(paths: &StoragePaths) -> (PathBuf, PathBuf) {
    let dir = paths.app_data_dir.join("models").join("kokoro");
    let model =
        env_path("STORY_CREATOR_KOKORO_MODEL_PATH").unwrap_or_else(|| dir.join(MODEL_FILE_NAME));
    let voices =
        env_path("STORY_CREATOR_KOKORO_VOICES_PATH").unwrap_or_else(|| dir.join(VOICES_FILE_NAME));
    (model, voices)
}

/// Vrai lorsque les deux fichiers Kokoro par défaut ont la taille attendue.
pub fn models_ready(paths: &StoragePaths) -> bool {
    let (model, voices) = model_paths(paths);
    std::fs::metadata(&model).map(|m| m.len()).unwrap_or(0) == MODEL_BYTES
        && std::fs::metadata(&voices).map(|m| m.len()).unwrap_or(0) == VOICES_BYTES
}

fn non_empty_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false)
}

/// Downloads the Kokoro model/voices on first use, verifying SHA-256 and
/// storing files under `<app_data>/models/kokoro/`.
pub async fn ensure_models(paths: &StoragePaths) -> ApiResult<(PathBuf, PathBuf)> {
    let (model, voices) = model_paths(paths);
    let custom_model = env_path("STORY_CREATOR_KOKORO_MODEL_PATH");
    let custom_voices = env_path("STORY_CREATOR_KOKORO_VOICES_PATH");
    if custom_model.is_some() || custom_voices.is_some() {
        if !non_empty_file(&model) || !non_empty_file(&voices) {
            return Err(ApiError::new(
                "KOKORO_MODEL_MISSING",
                format!(
                    "Modèle Kokoro introuvable ({} / {}). Vérifiez STORY_CREATOR_KOKORO_MODEL_PATH et STORY_CREATOR_KOKORO_VOICES_PATH.",
                    model.display(),
                    voices.display()
                ),
            ));
        }
        return Ok((model, voices));
    }
    let needs_model = std::fs::metadata(&model).map(|m| m.len()).unwrap_or(0) != MODEL_BYTES;
    let needs_voices = std::fs::metadata(&voices).map(|m| m.len()).unwrap_or(0) != VOICES_BYTES;
    if !needs_model && !needs_voices {
        return Ok((model, voices));
    }
    let client = crate::local_tts::download_client()?;
    let total_bytes = MODEL_BYTES + VOICES_BYTES;
    let tracker = crate::local_tts::begin_download(crate::local_tts::VOICE_ID, total_bytes)?;
    let cancel = tracker.cancel_handle();
    let result = async {
        if needs_model {
            tracker.report_progress(MODEL_FILE_NAME, 0, total_bytes);
            let progress = tracker.clone();
            crate::local_tts::download_file(
                &client,
                MODEL_URL,
                &model,
                MODEL_SHA256,
                MODEL_BYTES,
                cancel.as_ref(),
                move |downloaded| {
                    progress.report_progress(
                        MODEL_FILE_NAME,
                        downloaded.min(MODEL_BYTES),
                        total_bytes,
                    );
                },
            )
            .await?;
        }
        if needs_voices {
            tracker.report_progress(VOICES_FILE_NAME, MODEL_BYTES, total_bytes);
            let progress = tracker.clone();
            crate::local_tts::download_file(
                &client,
                VOICES_URL,
                &voices,
                VOICES_SHA256,
                VOICES_BYTES,
                cancel.as_ref(),
                move |downloaded| {
                    progress.report_progress(
                        VOICES_FILE_NAME,
                        MODEL_BYTES + downloaded.min(VOICES_BYTES),
                        total_bytes,
                    );
                },
            )
            .await?;
        }
        Ok::<(), ApiError>(())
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
    Ok((model, voices))
}

async fn engine_for(paths: &StoragePaths) -> ApiResult<Arc<TtsEngine>> {
    let (model, voices) = ensure_models(paths).await?;
    let key = (model.clone(), voices.clone());
    if let Some(engine) = engines()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .get(&key)
        .cloned()
    {
        return Ok(engine);
    }
    let model_str = model.to_string_lossy().to_string();
    let voices_str = voices.to_string_lossy().to_string();
    let engine = TtsEngine::with_paths(&model_str, &voices_str)
        .await
        .map_err(|error| ApiError::new("KOKORO_ERROR", format!("Chargement Kokoro: {error}")))?;
    let engine = Arc::new(engine);
    engines()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .insert(key, Arc::clone(&engine));
    Ok(engine)
}

/// Synthesizes French speech with Kokoro-82M and writes a 24 kHz mono 16-bit
/// WAV file to `destination`.
pub async fn synthesize_to_file(
    paths: &StoragePaths,
    text: &str,
    voice: &str,
    speed: f32,
    destination: &Path,
) -> ApiResult<usize> {
    synthesize_internal(
        paths,
        Some(text.to_string()),
        None,
        voice,
        speed,
        destination,
    )
    .await
}

/// Synthèse directe depuis des phonèmes Kokoro (injection IPA convertie).
pub async fn synthesize_phonemes_to_file(
    paths: &StoragePaths,
    phonemes: &str,
    voice: &str,
    speed: f32,
    destination: &Path,
) -> ApiResult<usize> {
    synthesize_internal(
        paths,
        None,
        Some(phonemes.to_string()),
        voice,
        speed,
        destination,
    )
    .await
}

async fn synthesize_internal(
    paths: &StoragePaths,
    text: Option<String>,
    phonemes: Option<String>,
    voice: &str,
    speed: f32,
    destination: &Path,
) -> ApiResult<usize> {
    let engine = engine_for(paths).await?;
    let voice = voice.trim();
    let voice = if voice.is_empty() {
        DEFAULT_VOICE
    } else {
        voice
    };
    let available = engine.voices();
    if !available.iter().any(|entry| entry == voice) {
        return Err(ApiError::validation(format!(
            "Voix Kokoro inconnue '{voice}' (ex. {DEFAULT_VOICE})"
        )));
    }
    let engine_for_task = Arc::clone(&engine);
    let voice = voice.to_string();
    let target = destination.to_path_buf();
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = tokio::task::spawn_blocking(move || {
        let audio = if let Some(phonemes) = phonemes {
            engine_for_task
                .synthesize_phonemes_with_options(&phonemes, Some(&voice), speed, 1.0)
                .map_err(|error| {
                    ApiError::new(
                        "KOKORO_ERROR",
                        format!("Synthèse Kokoro (phonèmes): {error}"),
                    )
                })?
        } else {
            let text = text.unwrap_or_default();
            engine_for_task
                .synthesize_with_options(&text, Some(&voice), speed, 1.0, Some("fr"))
                .map_err(|error| {
                    ApiError::new("KOKORO_ERROR", format!("Synthèse Kokoro: {error}"))
                })?
        };
        let target_str = target.to_string_lossy().to_string();
        engine_for_task
            .save_wav(&target_str, &audio)
            .map_err(|error| {
                ApiError::new("KOKORO_ERROR", format!("Écriture WAV Kokoro: {error}"))
            })?;
        std::fs::metadata(&target)
            .map(|meta| meta.len() as usize)
            .map_err(ApiError::from)
    })
    .await
    .map_err(|error| ApiError::internal(format!("Tâche Kokoro: {error}")))??;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_g2p_produces_known_kokoro_phonemes() {
        let phonemes =
            kokoro_micro::g2p::phonemize("Bonjour, il était une fois.", kokoro_micro::Lang::French)
                .expect("phonemize");
        assert!(!phonemes.is_empty());
        assert!(phonemes
            .chars()
            .filter(|c| *c != ' ')
            .all(kokoro_micro::g2p::is_known));
    }

    #[test]
    fn resolves_default_and_overridden_model_paths() {
        let dir = tempfile::tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let (model, voices) = model_paths(&paths);
        assert!(model.ends_with("models/kokoro/kokoro-v1.0.onnx"));
        assert!(voices.ends_with("models/kokoro/voices-v1.0.bin"));
    }
}
