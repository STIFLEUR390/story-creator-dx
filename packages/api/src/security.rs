#![allow(dead_code)]

use std::io::Read;
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};

use url::Url;

use crate::error::{ApiError, ApiResult};
use crate::storage::StoragePaths;

pub const MAX_TEXT_SETTING_BYTES: usize = 4096;

pub fn validate_id_component(id: &str) -> ApiResult<()> {
    if id.is_empty()
        || id.len() > 128
        || !id.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    {
        return Err(ApiError::validation("Identifiant invalide"));
    }
    Ok(())
}

pub fn validate_relative_path(relative: &str, allowed_roots: &[&str]) -> ApiResult<PathBuf> {
    if relative.is_empty() || relative.len() > 512 || relative.contains('\0') {
        return Err(ApiError::validation("Chemin relatif invalide"));
    }
    if relative.contains('\\') {
        return Err(ApiError::validation(
            "Le chemin relatif doit utiliser des séparateurs '/'",
        ));
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return Err(ApiError::validation("Chemin absolu interdit"));
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => {
                return Err(ApiError::validation(format!(
                    "Chemin relatif dangereux: {relative}"
                )));
            }
        }
    }
    let first = clean
        .components()
        .next()
        .and_then(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .ok_or_else(|| ApiError::validation("Chemin relatif vide"))?;
    if !allowed_roots.contains(&first) {
        return Err(ApiError::validation(format!(
            "Chemin hors des dossiers autorisés ({}) : {relative}",
            allowed_roots.join(", ")
        )));
    }
    Ok(clean)
}

pub fn resolve_inside_project(
    paths: &StoragePaths,
    project_id: &str,
    relative: &str,
    allowed_roots: &[&str],
) -> ApiResult<PathBuf> {
    validate_id_component(project_id)?;
    let relative = validate_relative_path(relative, allowed_roots)?;
    let root = paths.project_dir(project_id);
    let root_canonical = root
        .canonicalize()
        .map_err(|_| ApiError::not_found("Dossier projet introuvable"))?;
    let candidate = root.join(&relative);
    let mut existing = candidate.clone();
    while !existing.exists() {
        existing = existing
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| ApiError::validation("Chemin projet invalide"))?;
        if existing == root {
            break;
        }
    }
    let existing_canonical = if existing.exists() {
        existing
            .canonicalize()
            .map_err(|_| ApiError::validation("Impossible de résoudre le chemin"))?
    } else {
        root_canonical.clone()
    };
    if !existing_canonical.starts_with(&root_canonical) {
        return Err(ApiError::validation(
            "Le chemin cible sort du dossier projet",
        ));
    }
    Ok(candidate)
}

pub fn read_file_limited(path: &Path, max_bytes: u64) -> ApiResult<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.file_type().is_file() {
        return Err(ApiError::validation(
            "Le chemin n'est pas un fichier régulier",
        ));
    }
    if metadata.len() > max_bytes {
        return Err(ApiError::validation(format!(
            "Fichier trop volumineux (max {} Mo)",
            max_bytes / (1024 * 1024)
        )));
    }
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(ApiError::validation("Fichier trop volumineux"));
    }
    Ok(bytes)
}

fn parse_ip_host(host: &str) -> Option<IpAddr> {
    let normalized = host.trim_start_matches('[').trim_end_matches(']');
    normalized.parse::<IpAddr>().ok()
}

fn is_loopback_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    parse_ip_host(&lower)
        .map(|ip| ip.is_loopback())
        .unwrap_or(false)
}

pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_unspecified()
                || v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                || (octets[0] == 198 && (18..=19).contains(&octets[1]))
                || octets[0] >= 240
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ip(IpAddr::V4(mapped));
            }
            let segments = v6.segments();
            v6.is_unspecified()
                || v6.is_loopback()
                || v6.is_multicast()
                || v6.is_unique_local()
                || v6.is_unicast_link_local()
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        }
    }
}

fn reject_unsafe_url_chars(value: &str) -> ApiResult<()> {
    if value.is_empty()
        || value.len() > 2048
        || value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(ApiError::validation("URL invalide"));
    }
    Ok(())
}

/// Validates an outbound HTTP(S) URL and blocks credentials, non-HTTP schemes,
/// private/link-local/metadata IPs and internal hostnames.
/// Loopback HTTP is only allowed when `allow_loopback` is true (local providers).
pub fn validate_outbound_url(value: &str, allow_loopback: bool) -> ApiResult<Url> {
    let trimmed = value.trim();
    reject_unsafe_url_chars(trimmed)?;
    let url = Url::parse(trimmed)
        .map_err(|error| ApiError::validation(format!("URL invalide: {error}")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(ApiError::validation(
            "L'URL doit être une URL http(s) valide avec un hôte",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ApiError::validation(
            "Les identifiants dans l'URL sont interdits",
        ));
    }
    let host = url.host_str().unwrap_or_default();
    let lower_host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if is_loopback_host(&lower_host) {
        if !allow_loopback {
            return Err(ApiError::validation(
                "Les adresses locales/boucle locale sont interdites pour cette URL",
            ));
        }
    } else if let Some(ip) = parse_ip_host(&lower_host) {
        if is_blocked_ip(ip) {
            return Err(ApiError::validation(
                "Adresse IP privée, locale ou réservée interdite",
            ));
        }
    } else if lower_host.ends_with(".local")
        || lower_host.ends_with(".internal")
        || lower_host.ends_with(".home.arpa")
    {
        return Err(ApiError::validation("Hôte interne interdit"));
    }
    if url.scheme() == "http" && !allow_loopback {
        return Err(ApiError::validation(
            "HTTP est autorisé uniquement pour un provider localhost ; utilisez HTTPS",
        ));
    }
    if url.scheme() == "http" && !is_loopback_host(&lower_host) {
        return Err(ApiError::validation(
            "HTTP est autorisé uniquement pour localhost/127.0.0.1 ; utilisez HTTPS",
        ));
    }
    Ok(url)
}

pub fn validate_provider_url(value: &str) -> ApiResult<String> {
    let url = validate_outbound_url(value, true)?;
    Ok(url.as_str().trim_end_matches('/').to_string())
}

pub fn validate_remote_asset_url(value: &str) -> Result<Url, String> {
    validate_outbound_url(value, false).map_err(|error| error.message)
}

/// Resolves the host and rejects names resolving to private/reserved addresses.
/// This complements literal-IP validation against DNS-based SSRF.
pub async fn validate_url_resolution(url: &Url, allow_loopback: bool) -> Result<(), String> {
    let host = url
        .host_str()
        .ok_or_else(|| "Hôte absent de l'URL".to_string())?;
    let normalized = host.trim_start_matches('[').trim_end_matches(']');
    if is_loopback_host(normalized) {
        return if allow_loopback {
            Ok(())
        } else {
            Err("Adresse boucle locale interdite".to_string())
        };
    }
    if parse_ip_host(normalized).is_some() {
        return Ok(());
    }
    let port = url.port_or_known_default().unwrap_or(443);
    let addresses = tokio::net::lookup_host((normalized, port))
        .await
        .map_err(|error| format!("Résolution DNS impossible pour {normalized}: {error}"))?;
    let mut resolved = false;
    for address in addresses {
        resolved = true;
        if is_blocked_ip(address.ip()) {
            return Err(format!(
                "{normalized} résout vers une adresse IP privée ou réservée"
            ));
        }
    }
    if !resolved {
        return Err(format!("Aucune adresse trouvée pour {normalized}"));
    }
    Ok(())
}

pub fn validate_external_url(value: &str) -> ApiResult<Url> {
    let trimmed = value.trim();
    reject_unsafe_url_chars(trimmed)?;
    let url = Url::parse(trimmed)
        .map_err(|error| ApiError::validation(format!("Lien invalide: {error}")))?;
    match url.scheme() {
        "http" | "https" => {
            if url.host_str().is_none() {
                return Err(ApiError::validation("Lien sans hôte"));
            }
            if !url.username().is_empty() || url.password().is_some() {
                return Err(ApiError::validation(
                    "Les identifiants dans le lien sont interdits",
                ));
            }
            Ok(url)
        }
        "mailto" | "tel" => {
            if url.path().trim().is_empty() {
                return Err(ApiError::validation("Lien sans destinataire"));
            }
            Ok(url)
        }
        _ => Err(ApiError::validation(
            "Seuls les liens http(s), mailto et tel sont autorisés",
        )),
    }
}

pub fn validate_executable_path(value: &str) -> ApiResult<PathBuf> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(ApiError::validation("Chemin binaire vide ou invalide"));
    }
    let path = PathBuf::from(trimmed);
    let canonical = path
        .canonicalize()
        .map_err(|_| ApiError::validation(format!("Binaire introuvable: {trimmed}")))?;
    let metadata = std::fs::metadata(&canonical)?;
    if !metadata.file_type().is_file() {
        return Err(ApiError::validation(
            "Le chemin binaire n'est pas un fichier",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(ApiError::validation(
                "Le fichier binaire n'est pas exécutable",
            ));
        }
    }
    Ok(canonical)
}

pub fn validate_setting_key(key: &str) -> ApiResult<&str> {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.len() > 100 {
        return Err(ApiError::validation("Setting key must be 1-100 characters"));
    }
    if !trimmed.chars().all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '_' | '.' | '-')
    }) {
        return Err(ApiError::validation(
            "Clé de réglage invalide (minuscules, chiffres, _ . -)",
        ));
    }
    let lower = trimmed.to_lowercase();
    if [
        "api_key",
        "apikey",
        "secret",
        "password",
        "token",
        "authorization",
    ]
    .iter()
    .any(|pattern| lower.contains(pattern))
    {
        return Err(ApiError::validation(
            "Les secrets ne doivent pas être stockés dans les réglages en clair (utilisez le keyring)",
        ));
    }
    Ok(trimmed)
}

pub fn validate_setting_value(key: &str, value: &str) -> ApiResult<String> {
    if value.len() > MAX_TEXT_SETTING_BYTES {
        return Err(ApiError::validation(
            "Setting value cannot exceed 4096 characters",
        ));
    }
    match key {
        "ffmpeg_path" | "ffprobe_path" | "piper_path" => {
            if value.trim().is_empty() {
                Ok(String::new())
            } else {
                Ok(validate_executable_path(value)?
                    .to_string_lossy()
                    .to_string())
            }
        }
        _ => Ok(value.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_absolute_paths() {
        assert!(validate_relative_path("../etc/passwd", &["media"]).is_err());
        assert!(validate_relative_path("/etc/passwd", &["media"]).is_err());
        assert!(validate_relative_path("media/../../secret", &["media"]).is_err());
        assert!(validate_relative_path("out/a.png", &["media"]).is_err());
        assert!(validate_relative_path("media/img/a.png", &["media"]).is_ok());
        assert!(validate_relative_path("media\\img\\a.png", &["media"]).is_err());
        assert!(validate_id_component("../../x").is_err());
        assert!(validate_id_component("550e8400-e29b-41d4-a716-446655440000").is_ok());
    }

    #[test]
    fn validates_provider_urls_against_ssrf() {
        assert!(validate_provider_url("https://ia-freellmapi.applix.fr/v1").is_ok());
        assert!(validate_provider_url("http://localhost:3001/v1").is_ok());
        assert!(validate_provider_url("http://127.0.0.1:3001/v1").is_ok());
        assert!(validate_provider_url("http://example.com/v1").is_err());
        assert!(validate_provider_url("http://169.254.169.254/latest").is_err());
        assert!(validate_provider_url("https://10.0.0.5/v1").is_err());
        assert!(validate_provider_url("https://100.64.0.1/v1").is_err());
        assert!(validate_provider_url("https://[::1]/v1").is_ok());
        assert!(validate_provider_url("https://[fd00::1]/v1").is_err());
        assert!(validate_provider_url("https://user:pass@example.com/v1").is_err());
        assert!(validate_provider_url("file:///etc/passwd").is_err());
        assert!(validate_provider_url("https://printer.local/v1").is_err());
        assert!(validate_remote_asset_url("http://127.0.0.1/a.png").is_err());
        assert!(validate_remote_asset_url("https://cdn.example.com/a.png").is_ok());
        assert!(validate_remote_asset_url("http://cdn.example.com/a.png").is_err());
        assert!(validate_remote_asset_url("file:///etc/passwd").is_err());
        assert!(validate_remote_asset_url("https://169.254.169.254/a.png").is_err());
    }

    #[test]
    fn validates_external_links() {
        assert!(validate_external_url("https://example.com/page").is_ok());
        assert!(validate_external_url("mailto:test@example.com").is_ok());
        assert!(validate_external_url("tel:+33123456789").is_ok());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("file:///etc/passwd").is_err());
        assert!(validate_external_url("https://user:pass@example.com").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn containment_rejects_symlink_escape() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let project_dir = paths.project_dir("proj");
        std::fs::create_dir_all(project_dir.join("media")).unwrap();
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        symlink(&outside, project_dir.join("media/link")).unwrap();
        assert!(
            resolve_inside_project(&paths, "proj", "media/link/secret.txt", &["media"]).is_err()
        );
    }

    #[test]
    fn validates_setting_keys_and_rejects_secrets() {
        assert!(validate_setting_key("ffmpeg_path").is_ok());
        assert!(validate_setting_key("api_key_openrouter").is_err());
        assert!(validate_setting_key("my_secret").is_err());
        assert!(validate_setting_key("Bad Key").is_err());
    }
}
