//! Native desktop integrations.
//!
//! * `server` feature: implementations registered into the shared `api`
//!   desktop bridge (rfd dialogs, notify-rust, opener, signed GitHub updates).
//! * `desktop` feature: Dioxus window configuration, single instance and
//!   window focus/restore when a second instance is launched.

#[cfg(any(feature = "server", feature = "desktop"))]
mod server {
    use std::time::Duration;

    use base64::Engine;
    use minisign_verify::{PublicKey, Signature};

    use api::error::{ApiError, ApiResult};
    use api::models::{TextFileSelection, UpdateCheckResult};
    use api::{register_desktop_ops, BoxApiFuture, DesktopOps};

    const UPDATE_ENDPOINT_ENV: &str = "STORY_CREATOR_UPDATE_ENDPOINT";
    const UPDATE_PUBLIC_KEY_ENV: &str = "STORY_CREATOR_UPDATE_PUBLIC_KEY";
    const DEFAULT_UPDATE_ENDPOINT: &str =
        "https://github.com/STIFLEUR390/story-creator-dx/releases/latest/download/latest.json";
    const MAX_UPDATE_BYTES: usize = 300 * 1024 * 1024;

    fn update_error(message: impl Into<String>) -> ApiError {
        ApiError::new("UPDATE_ERROR", message)
    }

    fn pick_file(purpose: &str) -> ApiResult<Option<String>> {
        let mut dialog = rfd::FileDialog::new();
        dialog = match purpose {
            "text" => dialog.add_filter("Fichiers texte", &["txt", "md", "markdown"]),
            "image" => dialog.add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"]),
            "audio" => dialog.add_filter("Audio", &["wav", "mp3", "ogg", "flac", "m4a", "aac"]),
            "media" => dialog
                .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif"])
                .add_filter("Audio", &["wav", "mp3", "ogg", "flac", "m4a", "aac"]),
            "archive" => dialog.add_filter("Archives de projet", &["zip"]),
            "json" => dialog.add_filter("Lexique JSON", &["json"]),
            "executable" => {
                if cfg!(windows) {
                    dialog.add_filter("Exécutables", &["exe"])
                } else {
                    dialog
                }
            }
            _ => return Err(ApiError::validation("Type de fichier demandé inconnu")),
        };
        Ok(dialog
            .pick_file()
            .map(|path| path.to_string_lossy().to_string()))
    }

    fn read_selection(
        path: std::path::PathBuf,
        limit: usize,
    ) -> ApiResult<Option<TextFileSelection>> {
        let metadata = std::fs::metadata(&path)?;
        if metadata.len() > limit as u64 {
            return Err(ApiError::validation(format!(
                "Le fichier dépasse la limite de {} Ko",
                limit / 1000
            )));
        }
        let bytes = std::fs::read(&path)?;
        if bytes.len() > limit {
            return Err(ApiError::validation(format!(
                "Le fichier dépasse la limite de {} Ko",
                limit / 1000
            )));
        }
        let content = String::from_utf8(bytes)
            .map_err(|_| ApiError::validation("Le fichier doit être encodé en UTF-8"))?;
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("source.txt")
            .to_string();
        Ok(Some(TextFileSelection {
            path: path.to_string_lossy().to_string(),
            name,
            content,
        }))
    }

    fn pick_text_file(limit: usize) -> ApiResult<Option<TextFileSelection>> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Fichiers texte", &["txt", "md", "markdown"])
            .pick_file()
        else {
            return Ok(None);
        };
        read_selection(path, limit)
    }

    fn pick_lexicon_file(limit: usize) -> ApiResult<Option<TextFileSelection>> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Lexique JSON", &["json"])
            .pick_file()
        else {
            return Ok(None);
        };
        read_selection(path, limit)
    }

    fn save_file(purpose: &str, file_name: &str) -> ApiResult<Option<String>> {
        let (label, extensions): (&str, &[&str]) = match purpose {
            "archive" => ("Archive de projet", &["zip"]),
            "json" => ("Lexique JSON", &["json"]),
            _ => return Err(ApiError::validation("Type d'export demandé inconnu")),
        };
        Ok(rfd::FileDialog::new()
            .add_filter(label, extensions)
            .set_file_name(file_name)
            .save_file()
            .map(|path| path.to_string_lossy().to_string()))
    }

    fn open_url(url: &str) -> ApiResult<()> {
        open::that(url)
            .map_err(|error| ApiError::internal(format!("Impossible d'ouvrir le lien: {error}")))
    }

    fn notification_permission() -> ApiResult<String> {
        Ok("granted".to_string())
    }

    fn notification_request_permission() -> ApiResult<String> {
        Ok("granted".to_string())
    }

    fn notification_send(title: &str, body: &str) -> ApiResult<()> {
        notify_rust::Notification::new()
            .summary(title)
            .body(body)
            .show()
            .map_err(|error| {
                ApiError::new(
                    "NOTIFICATION_ERROR",
                    format!("Impossible d'afficher la notification: {error}"),
                )
            })?;
        Ok(())
    }

    fn update_endpoint() -> String {
        std::env::var(UPDATE_ENDPOINT_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_UPDATE_ENDPOINT.to_string())
    }

    fn update_client(timeout_secs: u64) -> ApiResult<reqwest::Client> {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .map_err(|error| update_error(format!("Client de mise à jour: {error}")))
    }

    #[derive(Debug, serde::Deserialize)]
    struct PlatformAsset {
        url: String,
        signature: String,
    }

    #[derive(Debug, serde::Deserialize)]
    struct LatestRelease {
        version: String,
        #[serde(default)]
        notes: Option<String>,
        #[serde(default)]
        pub_date: Option<String>,
        #[serde(default)]
        platforms: std::collections::HashMap<String, PlatformAsset>,
    }

    fn platform_key() -> &'static str {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => "linux-x86_64",
            ("linux", "aarch64") => "linux-aarch64",
            ("macos", "aarch64") => "darwin-aarch64",
            ("macos", "x86_64") => "darwin-x86_64",
            ("windows", "x86_64") => "windows-x86_64",
            ("windows", "aarch64") => "windows-aarch64",
            _ => "",
        }
    }

    fn parse_version(version: &str) -> Vec<u64> {
        version
            .trim()
            .trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .take(3)
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    }

    fn version_is_newer(latest: &str, current: &str) -> bool {
        let latest = parse_version(latest);
        let current = parse_version(current);
        for index in 0..latest.len().max(current.len()) {
            let left = latest.get(index).copied().unwrap_or(0);
            let right = current.get(index).copied().unwrap_or(0);
            if left != right {
                return left > right;
            }
        }
        false
    }

    async fn fetch_latest() -> ApiResult<LatestRelease> {
        let client = update_client(30)?;
        let endpoint = update_endpoint();
        let response = client
            .get(&endpoint)
            .header("User-Agent", "Story-Creator-DX")
            .send()
            .await
            .map_err(|error| update_error(format!("Vérification impossible: {error}")))?;
        if !response.status().is_success() {
            return Err(update_error(format!(
                "Vérification impossible: HTTP {}",
                response.status()
            )));
        }
        response
            .json::<LatestRelease>()
            .await
            .map_err(|error| update_error(format!("Réponse de mise à jour invalide: {error}")))
    }

    fn update_check() -> BoxApiFuture<UpdateCheckResult> {
        Box::pin(async move {
            let current_version = env!("CARGO_PKG_VERSION").to_string();
            let latest = fetch_latest().await?;
            let available = version_is_newer(&latest.version, &current_version);
            Ok(UpdateCheckResult {
                available,
                current_version,
                version: available.then_some(latest.version),
                date: latest.pub_date,
                body: latest.notes,
            })
        })
    }

    fn parse_public_key(raw: &str) -> ApiResult<PublicKey> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ApiError::validation(
                "STORY_CREATOR_UPDATE_PUBLIC_KEY non configurée",
            ));
        }
        if trimmed.contains("untrusted comment:") {
            return PublicKey::decode(trimmed)
                .map_err(|error| update_error(format!("Clé publique invalide: {error}")));
        }
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
            if let Ok(text) = String::from_utf8(decoded) {
                if text.contains("untrusted comment:") {
                    return PublicKey::decode(&text)
                        .map_err(|error| update_error(format!("Clé publique invalide: {error}")));
                }
            }
        }
        PublicKey::from_base64(trimmed)
            .map_err(|error| update_error(format!("Clé publique invalide: {error}")))
    }

    fn parse_signature(raw: &str) -> ApiResult<Signature> {
        let trimmed = raw.trim();
        if trimmed.contains("untrusted comment:") {
            return Signature::decode(trimmed)
                .map_err(|error| update_error(format!("Signature invalide: {error}")));
        }
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
            if let Ok(text) = String::from_utf8(decoded) {
                if let Ok(signature) = Signature::decode(&text) {
                    return Ok(signature);
                }
            }
        }
        Signature::decode(trimmed)
            .map_err(|error| update_error(format!("Signature invalide: {error}")))
    }

    fn verify_download(bytes: &[u8], signature: &str, public_key: &str) -> ApiResult<()> {
        let key = parse_public_key(public_key)?;
        let signature = parse_signature(signature)?;
        key.verify(bytes, &signature, true)
            .map_err(|error| update_error(format!("Signature de mise à jour refusée: {error}")))
    }

    fn install_verified_binary(bytes: &[u8]) -> ApiResult<()> {
        let current = std::env::var_os("APPIMAGE")
            .filter(|value| !value.is_empty())
            .map(std::path::PathBuf::from)
            .map(Ok)
            .unwrap_or_else(std::env::current_exe)
            .map_err(|error| update_error(format!("Exécutable courant introuvable: {error}")))?;
        let parent = current
            .parent()
            .ok_or_else(|| update_error("Dossier de l'exécutable introuvable"))?;
        let file_name = current
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "story-creator".to_string());
        let new_path = parent.join(format!("{file_name}.new"));
        let backup_path = parent.join(format!("{file_name}.old"));
        std::fs::write(&new_path, bytes)
            .map_err(|error| update_error(format!("Écriture de la mise à jour: {error}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&new_path, std::fs::Permissions::from_mode(0o755))
                .map_err(|error| update_error(format!("Permissions de mise à jour: {error}")))?;
        }
        let _ = std::fs::remove_file(&backup_path);
        std::fs::rename(&current, &backup_path)
            .map_err(|error| update_error(format!("Remplacement de l'application: {error}")))?;
        if let Err(error) = std::fs::rename(&new_path, &current) {
            let _ = std::fs::rename(&backup_path, &current);
            return Err(update_error(format!(
                "Installation de la mise à jour: {error}"
            )));
        }
        let _ = std::fs::remove_file(&backup_path);
        std::process::Command::new(&current)
            .spawn()
            .map_err(|error| update_error(format!("Redémarrage impossible: {error}")))?;
        std::process::exit(0);
    }

    fn update_install() -> BoxApiFuture<()> {
        Box::pin(async move {
            let latest = fetch_latest().await?;
            let current_version = env!("CARGO_PKG_VERSION");
            if !version_is_newer(&latest.version, current_version) {
                return Err(ApiError::validation(
                    "Aucune mise à jour disponible à installer",
                ));
            }
            let platform = platform_key();
            let asset = latest.platforms.get(platform).ok_or_else(|| {
                update_error(format!(
                    "Aucun artefact de mise à jour pour la plateforme '{platform}'"
                ))
            })?;
            let public_key = std::env::var(UPDATE_PUBLIC_KEY_ENV).unwrap_or_default();
            if public_key.trim().is_empty() {
                return Err(ApiError::validation(format!(
                    "{UPDATE_PUBLIC_KEY_ENV} doit être configurée pour vérifier la signature"
                )));
            }
            let client = update_client(300)?;
            let response = client
                .get(&asset.url)
                .header("User-Agent", "Story-Creator-DX")
                .send()
                .await
                .map_err(|error| update_error(format!("Téléchargement impossible: {error}")))?;
            if !response.status().is_success() {
                return Err(update_error(format!(
                    "Téléchargement impossible: HTTP {}",
                    response.status()
                )));
            }
            if let Some(length) = response.content_length() {
                if length > MAX_UPDATE_BYTES as u64 {
                    return Err(update_error("Archive de mise à jour trop volumineuse"));
                }
            }
            let bytes = response
                .bytes()
                .await
                .map_err(|error| update_error(format!("Lecture de la mise à jour: {error}")))?;
            if bytes.len() > MAX_UPDATE_BYTES {
                return Err(update_error("Archive de mise à jour trop volumineuse"));
            }
            verify_download(&bytes, &asset.signature, &public_key)?;
            install_verified_binary(&bytes)
        })
    }

    pub fn install() {
        register_desktop_ops(DesktopOps {
            pick_file,
            pick_text_file,
            pick_lexicon_file,
            save_file,
            open_url,
            notification_permission,
            notification_request_permission,
            notification_send,
            update_check,
            update_install,
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn compares_semantic_versions() {
            assert!(version_is_newer("0.2.0", "0.1.0"));
            assert!(version_is_newer("v0.10.0", "0.9.9"));
            assert!(!version_is_newer("0.1.0", "0.1.0"));
            assert!(!version_is_newer("0.0.9", "0.1.0"));
        }

        #[test]
        fn parses_tauri_base64_public_key_and_signature_envelopes() {
            let key = parse_public_key("RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3")
                .unwrap();
            assert!(key.untrusted_comment().is_none());
            let key_file = "untrusted comment: minisign public key\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
            let wrapped = base64::engine::general_purpose::STANDARD.encode(key_file);
            assert!(parse_public_key(&wrapped).is_ok());
            assert!(parse_public_key("not-a-key").is_err());
        }
    }
}

#[cfg(any(feature = "server", feature = "desktop"))]
pub fn install_server_ops() {
    server::install();
}

#[cfg(all(feature = "desktop", not(feature = "server")))]
mod client {
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
    use dioxus::prelude::*;
    use single_instance::SingleInstance;

    static FOCUS_REQUESTED: AtomicBool = AtomicBool::new(false);

    fn focus_socket_path() -> PathBuf {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("story-creator-dx-show.sock")
    }

    fn start_focus_listener() {
        #[cfg(unix)]
        {
            use std::os::unix::net::UnixListener;
            let path = focus_socket_path();
            let _ = std::fs::remove_file(&path);
            if let Ok(listener) = UnixListener::bind(&path) {
                std::thread::spawn(move || {
                    for stream in listener.incoming() {
                        if stream.is_ok() {
                            FOCUS_REQUESTED.store(true, Ordering::SeqCst);
                        }
                    }
                });
            }
        }
    }

    fn signal_existing_instance() {
        #[cfg(unix)]
        {
            use std::os::unix::net::UnixStream;
            if let Ok(mut stream) = UnixStream::connect(focus_socket_path()) {
                let _ = stream.write_all(b"show");
            }
        }
    }

    #[component]
    fn DesktopRoot() -> Element {
        let desktop = dioxus::desktop::use_window();
        use_future(move || {
            let desktop = desktop.clone();
            async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    if FOCUS_REQUESTED.swap(false, Ordering::SeqCst) {
                        let window = &desktop.window;
                        window.set_minimized(false);
                        window.set_visible(true);
                        window.set_focus();
                    }
                }
            }
        });
        rsx! {
            ui::App {}
        }
    }

    fn desktop_config() -> Config {
        let window = WindowBuilder::new()
            .with_title("Story Creator")
            .with_inner_size(LogicalSize::new(1400.0, 918.0))
            .with_min_inner_size(LogicalSize::new(960.0, 640.0));
        let mut config = Config::new()
            .with_window(window)
            .with_data_directory(super::app_data_dir().join("webview"))
            .with_navigation_handler(|url| {
                if url.starts_with("dioxus://")
                    || url.starts_with("http://dioxus.")
                    || url.starts_with("https://dioxus.")
                    || url.starts_with("http://127.0.0.1")
                    || url.starts_with("http://localhost")
                    || url.starts_with("about:")
                    || url.starts_with("data:")
                    || url.starts_with("asset:")
                {
                    return true;
                }
                if url.starts_with("http://")
                    || url.starts_with("https://")
                    || url.starts_with("mailto:")
                {
                    let target = url.to_string();
                    std::thread::spawn(move || {
                        let _ = open::that(target);
                    });
                }
                false
            });
        if let Ok(icon) = dioxus::desktop::icon_from_memory::<dioxus::desktop::tao::window::Icon>(
            include_bytes!("../assets/icon.png"),
        ) {
            config = config.with_icon(icon);
        }
        config
    }

    pub fn launch() {
        super::install_server_ops();
        let mut keep_instance = None;
        match SingleInstance::new("fr.applix.story-creator-dx") {
            Ok(instance) => {
                if !instance.is_single() {
                    signal_existing_instance();
                    return;
                }
                start_focus_listener();
                keep_instance = Some(instance);
            }
            Err(error) => eprintln!("single-instance indisponible: {error}"),
        }
        let _keep_instance = keep_instance;
        dioxus::LaunchBuilder::desktop()
            .with_cfg(desktop_config())
            .launch(DesktopRoot);
    }
}

#[cfg(feature = "desktop")]
pub fn launch_client() {
    #[cfg(not(feature = "server"))]
    client::launch();
}

#[cfg(all(feature = "desktop", not(feature = "server")))]
pub fn app_data_dir() -> std::path::PathBuf {
    if let Ok(value) = std::env::var("STORY_CREATOR_DATA_DIR") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return std::path::PathBuf::from(trimmed);
        }
    }
    directories::ProjectDirs::from("", "", "story-creator")
        .map(|dirs| dirs.data_dir().to_path_buf())
        .unwrap_or_else(std::env::temp_dir)
}
