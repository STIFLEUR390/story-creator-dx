use dioxus::prelude::*;

#[cfg(any(feature = "server", test))]
use crate::error::ApiError;
use crate::error::ApiResult;
use crate::models::{TextFileSelection, UpdateCheckResult};

#[cfg(any(feature = "server", test))]
const TEXT_FILE_LIMIT: usize = 1_500_000;
#[cfg(any(feature = "server", test))]
const LEXICON_FILE_LIMIT: usize = 500_000;

#[cfg(any(feature = "server", test))]
fn desktop_only() -> ApiError {
    ApiError::new(
        "DESKTOP_ONLY",
        "Cette fonctionnalité native est disponible uniquement dans l'application desktop",
    )
}

#[cfg(feature = "server")]
fn desktop_ops() -> ApiResult<&'static crate::desktop_bridge::DesktopOps> {
    crate::desktop_bridge::desktop_ops().ok_or_else(desktop_only)
}

#[cfg(any(feature = "server", test))]
fn normalize_purpose(purpose: &str) -> ApiResult<&'static str> {
    match purpose.trim().to_lowercase().as_str() {
        "text" => Ok("text"),
        "image" => Ok("image"),
        "audio" => Ok("audio"),
        "media" => Ok("media"),
        "archive" => Ok("archive"),
        "json" => Ok("json"),
        "executable" => Ok("executable"),
        _ => Err(ApiError::validation("Type de fichier demandé inconnu")),
    }
}

#[cfg(any(feature = "server", test))]
fn normalize_save_purpose(purpose: &str) -> ApiResult<(&'static str, &'static str)> {
    match purpose.trim().to_lowercase().as_str() {
        "archive" => Ok(("archive", "zip")),
        "json" => Ok(("json", "json")),
        _ => Err(ApiError::validation("Type d'export demandé inconnu")),
    }
}

#[cfg(any(feature = "server", test))]
pub(crate) fn sanitize_default_name(value: Option<String>, extension: &str) -> String {
    let cleaned: String = value
        .unwrap_or_default()
        .trim()
        .chars()
        .filter(|character| {
            !matches!(
                character,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        })
        .take(80)
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.');
    let base = if cleaned.is_empty() {
        "story-creator".to_string()
    } else {
        cleaned.to_string()
    };
    if base
        .to_ascii_lowercase()
        .ends_with(&format!(".{extension}"))
    {
        base
    } else {
        format!("{base}.{extension}")
    }
}

#[post("/api/dialog_pick_file")]
pub async fn dialog_pick_file(purpose: String) -> ApiResult<Option<String>> {
    #[cfg(feature = "server")]
    {
        let purpose = normalize_purpose(&purpose)?;
        let ops = desktop_ops()?;
        (ops.pick_file)(purpose)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = purpose;
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/dialog_pick_text_file")]
pub async fn dialog_pick_text_file() -> ApiResult<Option<TextFileSelection>> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        let selection = (ops.pick_text_file)(TEXT_FILE_LIMIT)?;
        if let Some(selection) = &selection {
            if selection.content.len() > TEXT_FILE_LIMIT {
                return Err(ApiError::validation(
                    "Le fichier texte dépasse la limite de 1,5 Mo",
                ));
            }
        }
        Ok(selection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/dialog_pick_lexicon_file")]
pub async fn dialog_pick_lexicon_file() -> ApiResult<Option<TextFileSelection>> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        let selection = (ops.pick_lexicon_file)(LEXICON_FILE_LIMIT)?;
        if let Some(selection) = &selection {
            if selection.content.len() > LEXICON_FILE_LIMIT {
                return Err(ApiError::validation(
                    "Le lexique JSON dépasse la limite de 500 Ko",
                ));
            }
        }
        Ok(selection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/dialog_save_file")]
pub async fn dialog_save_file(
    purpose: String,
    default_name: Option<String>,
) -> ApiResult<Option<String>> {
    #[cfg(feature = "server")]
    {
        let (purpose, extension) = normalize_save_purpose(&purpose)?;
        let file_name = sanitize_default_name(default_name, extension);
        let ops = desktop_ops()?;
        (ops.save_file)(purpose, &file_name)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (purpose, default_name);
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/open_external_url")]
pub async fn open_external_url(url: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let validated = crate::security::validate_external_url(&url)?;
        let ops = desktop_ops()?;
        (ops.open_url)(validated.as_str())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = url;
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/notification_permission")]
pub async fn notification_permission() -> ApiResult<String> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        (ops.notification_permission)()
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/notification_request_permission")]
pub async fn notification_request_permission() -> ApiResult<String> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        (ops.notification_request_permission)()
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/notification_send")]
pub async fn notification_send(title: String, body: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let title = title.trim();
        let body = body.trim();
        if title.is_empty() || title.chars().count() > 120 {
            return Err(ApiError::validation(
                "Titre de notification invalide (1-120 caractères)",
            ));
        }
        if body.is_empty() || body.chars().count() > 1000 {
            return Err(ApiError::validation(
                "Message de notification invalide (1-1000 caractères)",
            ));
        }
        let ops = desktop_ops()?;
        (ops.notification_send)(title, body)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (title, body);
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/update_check")]
pub async fn update_check() -> ApiResult<UpdateCheckResult> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        (ops.update_check)().await
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/update_install")]
pub async fn update_install() -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        let ops = desktop_ops()?;
        (ops.update_install)().await
    }
    #[cfg(not(feature = "server"))]
    {
        Err(ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_default_export_names() {
        assert_eq!(
            sanitize_default_name(Some("../conte: test".into()), "zip"),
            "..conte test.zip"
        );
        assert_eq!(
            sanitize_default_name(Some("mon_projet.zip".into()), "zip"),
            "mon_projet.zip"
        );
        assert_eq!(
            sanitize_default_name(Some("   ".into()), "zip"),
            "story-creator.zip"
        );
        assert_eq!(
            sanitize_default_name(Some("lexique".into()), "json"),
            "lexique.json"
        );
    }

    #[test]
    fn validates_desktop_purposes() {
        assert_eq!(normalize_purpose("Text").unwrap(), "text");
        assert_eq!(normalize_purpose("executable").unwrap(), "executable");
        assert!(normalize_purpose("secret").is_err());
        assert_eq!(
            normalize_save_purpose("archive").unwrap(),
            ("archive", "zip")
        );
        assert!(normalize_save_purpose("exe").is_err());
    }
}
