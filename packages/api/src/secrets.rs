use crate::error::{ApiError, ApiResult};

const KEYRING_SERVICE: &str = "story-creator";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKeyStatus {
    pub configured: bool,
    pub source: Option<String>,
    pub error: Option<String>,
}

pub fn env_var_name(provider_id: &str) -> String {
    let normalized: String = provider_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("STORY_CREATOR_API_KEY_{normalized}")
}

fn env_key(provider_id: &str) -> Option<String> {
    let name = env_var_name(provider_id);
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn keyring_entry(provider_id: &str) -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(KEYRING_SERVICE, provider_id)
}

pub fn api_key_status(provider_id: &str) -> ApiKeyStatus {
    if env_key(provider_id).is_some() {
        return ApiKeyStatus {
            configured: true,
            source: Some("env".to_string()),
            error: None,
        };
    }

    match keyring_entry(provider_id) {
        Ok(entry) => match entry.get_password() {
            Ok(value) if !value.trim().is_empty() => ApiKeyStatus {
                configured: true,
                source: Some("keyring".to_string()),
                error: None,
            },
            Ok(_) => ApiKeyStatus {
                configured: false,
                source: None,
                error: None,
            },
            Err(keyring::Error::NoEntry) => ApiKeyStatus {
                configured: false,
                source: None,
                error: None,
            },
            Err(error) => ApiKeyStatus {
                configured: false,
                source: None,
                error: Some(format!(
                    "Trousseau OS inaccessible: {error}. Définissez {} pour le développement.",
                    env_var_name(provider_id)
                )),
            },
        },
        Err(error) => ApiKeyStatus {
            configured: false,
            source: None,
            error: Some(format!(
                "Trousseau OS indisponible: {error}. Définissez {} pour le développement.",
                env_var_name(provider_id)
            )),
        },
    }
}

pub fn require_api_key(provider_id: &str) -> ApiResult<String> {
    if let Some(value) = env_key(provider_id) {
        return Ok(value);
    }
    let entry = keyring_entry(provider_id).map_err(|error| {
        ApiError::new(
            "KEYRING_ERROR",
            format!(
                "Trousseau OS indisponible ({error}). Définissez {} pour le développement.",
                env_var_name(provider_id)
            ),
        )
    })?;
    match entry.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        Ok(_) | Err(keyring::Error::NoEntry) => Err(ApiError::validation(format!(
            "Clé API absente pour le provider '{provider_id}'. Ajoutez-la dans Réglages ou définissez {}.",
            env_var_name(provider_id)
        ))),
        Err(error) => Err(ApiError::new(
            "KEYRING_ERROR",
            format!(
                "Impossible de lire la clé du provider '{provider_id}' dans le trousseau OS: {error}. Définissez {} pour le développement.",
                env_var_name(provider_id)
            ),
        )),
    }
}

pub fn store_api_key(provider_id: &str, api_key: &str) -> ApiResult<()> {
    let api_key = api_key.trim();
    if api_key.is_empty() || api_key.len() > 4096 {
        return Err(ApiError::validation(
            "La clé API doit contenir entre 1 et 4096 caractères",
        ));
    }
    let entry = keyring_entry(provider_id).map_err(|error| {
        ApiError::new(
            "KEYRING_ERROR",
            format!(
                "Trousseau OS indisponible ({error}). Utilisez {} en développement.",
                env_var_name(provider_id)
            ),
        )
    })?;
    entry.set_password(api_key).map_err(|error| {
        ApiError::new(
            "KEYRING_ERROR",
            format!(
                "Impossible d'enregistrer la clé dans le trousseau OS: {error}. Utilisez {} en développement.",
                env_var_name(provider_id)
            ),
        )
    })
}

pub fn delete_api_key(provider_id: &str) -> ApiResult<()> {
    let entry = match keyring_entry(provider_id) {
        Ok(entry) => entry,
        // No OS store means there is no stored credential to delete.
        Err(_) => return Ok(()),
    };
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(ApiError::new(
            "KEYRING_ERROR",
            format!("Impossible de supprimer la clé du trousseau OS: {error}."),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_stable_env_var_names() {
        assert_eq!(
            env_var_name("freellmapi"),
            "STORY_CREATOR_API_KEY_FREELLMAPI"
        );
        assert_eq!(
            env_var_name("my-provider_2"),
            "STORY_CREATOR_API_KEY_MY_PROVIDER_2"
        );
    }

    #[test]
    fn env_fallback_is_not_cached_and_requires_no_keyring() {
        let provider_id = "env_fallback_test_provider";
        let var = env_var_name(provider_id);
        unsafe {
            std::env::remove_var(&var);
            std::env::set_var(&var, "secret-value-123");
        }
        assert_eq!(require_api_key(provider_id).unwrap(), "secret-value-123");
        let status = api_key_status(provider_id);
        assert!(status.configured);
        assert_eq!(status.source.as_deref(), Some("env"));

        unsafe {
            std::env::remove_var(&var);
        }
        assert!(env_key(provider_id).is_none());
        if let Ok(value) = require_api_key(provider_id) {
            assert_ne!(value, "secret-value-123");
        }
    }

    #[test]
    fn rejects_empty_api_key() {
        let error = store_api_key("provider", "   ").unwrap_err();
        assert_eq!(error.code, "VALIDATION_ERROR");
    }
}
