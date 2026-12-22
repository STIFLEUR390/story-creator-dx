use serde_json::json;

use api::error::ApiResult;
use api::models::{LocalTtsVoice, LocalVoiceDownloadEvent};

use super::tracked;

pub async fn local_tts_list_voices() -> ApiResult<Vec<LocalTtsVoice>> {
    tracked(
        "local_tts_list_voices",
        json!({}),
        ::api::local_tts_list_voices(),
    )
    .await
}

pub async fn local_tts_download_voice(voice_id: String) -> ApiResult<LocalTtsVoice> {
    let args = json!({ "voiceId": &voice_id });
    tracked(
        "local_tts_download_voice",
        args,
        ::api::local_tts_download_voice(voice_id),
    )
    .await
}

pub async fn local_tts_download_status(
    voice_id: String,
) -> ApiResult<Option<LocalVoiceDownloadEvent>> {
    let args = json!({ "voiceId": &voice_id });
    tracked(
        "local_tts_download_status",
        args,
        ::api::local_tts_download_status(voice_id),
    )
    .await
}

pub async fn local_tts_cancel_download(voice_id: String) -> ApiResult<bool> {
    let args = json!({ "voiceId": &voice_id });
    tracked(
        "local_tts_cancel_download",
        args,
        ::api::local_tts_cancel_download(voice_id),
    )
    .await
}

pub async fn local_tts_delete_voice(voice_id: String) -> ApiResult<Vec<LocalTtsVoice>> {
    let args = json!({ "voiceId": &voice_id });
    tracked(
        "local_tts_delete_voice",
        args,
        ::api::local_tts_delete_voice(voice_id),
    )
    .await
}
