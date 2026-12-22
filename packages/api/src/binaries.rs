use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use rusqlite::Connection;

use crate::error::{ApiError, ApiResult};
use crate::models::{BinariesDiagnostic, BinaryInfo, H264Encoders};
use crate::storage::read_setting;

const H264_ENCODER_NAMES: [&str; 7] = [
    "libx264",
    "libopenh264",
    "h264_videotoolbox",
    "h264_nvenc",
    "h264_qsv",
    "h264_amf",
    "h264_vaapi",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryKind {
    Ffmpeg,
    Ffprobe,
}

impl BinaryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Ffprobe => "ffprobe",
        }
    }

    fn settings_key(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg_path",
            Self::Ffprobe => "ffprobe_path",
        }
    }

    fn env_keys(self) -> [&'static str; 2] {
        match self {
            Self::Ffmpeg => ["STORY_CREATOR_FFMPEG_PATH", "FFMPEG_PATH"],
            Self::Ffprobe => ["STORY_CREATOR_FFPROBE_PATH", "FFPROBE_PATH"],
        }
    }

    fn file_name(self) -> String {
        format!("{}{}", self.as_str(), std::env::consts::EXE_SUFFIX)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBinary {
    pub path: PathBuf,
    pub source: String,
}

fn is_file(path: &Path) -> bool {
    path.is_file()
}

fn find_in_path(file_name: &str, path_env: Option<&OsStr>) -> Option<PathBuf> {
    let paths = path_env?;
    for directory in std::env::split_paths(paths) {
        let candidate = directory.join(file_name);
        if is_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_binary(
    connection: &Connection,
    kind: BinaryKind,
    exe_dir: Option<&Path>,
    dev_dir: Option<&Path>,
) -> Result<ResolvedBinary, String> {
    let path_env = std::env::var_os("PATH");
    resolve_binary_with_path(connection, kind, exe_dir, dev_dir, path_env.as_deref())
}

fn resolve_binary_with_path(
    connection: &Connection,
    kind: BinaryKind,
    exe_dir: Option<&Path>,
    dev_dir: Option<&Path>,
    path_env: Option<&OsStr>,
) -> Result<ResolvedBinary, String> {
    let key = kind.settings_key();
    if let Ok(Some(configured)) = read_setting(connection, key) {
        let configured = configured.trim();
        if !configured.is_empty() {
            let path = crate::security::validate_executable_path(configured).map_err(|error| {
                format!(
                    "{} configuré dans les réglages est invalide : {}",
                    kind.as_str(),
                    error.message
                )
            })?;
            return Ok(ResolvedBinary {
                path,
                source: "settings".to_string(),
            });
        }
    }

    for env_key in kind.env_keys() {
        if let Some(configured) = std::env::var_os(env_key) {
            let configured = PathBuf::from(configured);
            if configured.as_os_str().is_empty() {
                continue;
            }
            if is_file(&configured) {
                return Ok(ResolvedBinary {
                    path: configured,
                    source: format!("env:{env_key}"),
                });
            }
            return Err(format!(
                "{} configuré via {env_key} est introuvable : {}",
                kind.as_str(),
                configured.display()
            ));
        }
    }

    let file_name = kind.file_name();
    let target = env!("TARGET_TRIPLE");
    let sidecar_name = format!(
        "{}-{}{}",
        kind.as_str(),
        target,
        std::env::consts::EXE_SUFFIX
    );
    if let Some(directory) = exe_dir {
        for candidate_name in [file_name.clone(), sidecar_name.clone()] {
            let candidate = directory.join(candidate_name);
            if is_file(&candidate) {
                return Ok(ResolvedBinary {
                    path: candidate,
                    source: "bundled".to_string(),
                });
            }
        }
    }

    if let Some(directory) = dev_dir {
        for candidate_name in [sidecar_name, file_name.clone()] {
            let candidate = directory.join(candidate_name);
            if is_file(&candidate) {
                return Ok(ResolvedBinary {
                    path: candidate,
                    source: "dev-sidecar".to_string(),
                });
            }
        }
    }

    if let Some(candidate) = find_in_path(&file_name, path_env) {
        return Ok(ResolvedBinary {
            path: candidate,
            source: "path".to_string(),
        });
    }

    Err(format!(
        "{} introuvable. Lancez `node scripts/fetch-ffmpeg.mjs` ou configurez un chemin dans Réglages.",
        kind.as_str()
    ))
}

pub fn parse_version(output: &str) -> Option<String> {
    let first_line = output.lines().next()?.trim();
    let mut tokens = first_line.split_whitespace();
    tokens.next()?;
    while let Some(token) = tokens.next() {
        if token == "version" {
            return tokens.next().map(|value| value.trim().to_string());
        }
    }
    None
}

pub fn parse_encoders(output: &str) -> H264Encoders {
    let mut encoders = H264Encoders::default();
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let flags = tokens[0];
        if !flags
            .chars()
            .all(|character| "VASFXDBS.".contains(character))
        {
            continue;
        }
        match tokens[1] {
            "libx264" => encoders.libx264 = true,
            "libopenh264" => encoders.libopenh264 = true,
            "h264_vaapi" => encoders.h264_vaapi = true,
            "h264_nvenc" => encoders.h264_nvenc = true,
            "h264_qsv" => encoders.h264_qsv = true,
            "h264_videotoolbox" => encoders.h264_videotoolbox = true,
            "h264_amf" => encoders.h264_amf = true,
            _ => {}
        }
    }
    encoders
}

fn probe_binary(kind: BinaryKind, resolved: Result<ResolvedBinary, String>) -> BinaryInfo {
    let resolved = match resolved {
        Ok(resolved) => resolved,
        Err(error) => {
            return BinaryInfo {
                name: kind.as_str().to_string(),
                path: None,
                version: None,
                available: false,
                source: None,
                error: Some(error),
            };
        }
    };

    let output = Command::new(&resolved.path).arg("-version").output();
    match output {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let combined = if stdout.trim().is_empty() {
                stderr
            } else {
                stdout
            };
            let version = parse_version(&combined);
            BinaryInfo {
                name: kind.as_str().to_string(),
                path: Some(resolved.path.to_string_lossy().to_string()),
                version,
                available: true,
                source: Some(resolved.source),
                error: None,
            }
        }
        Ok(output) => BinaryInfo {
            name: kind.as_str().to_string(),
            path: Some(resolved.path.to_string_lossy().to_string()),
            version: None,
            available: false,
            source: Some(resolved.source),
            error: Some(format!(
                "{} -version a échoué (code {:?})",
                kind.as_str(),
                output.status.code()
            )),
        },
        Err(error) => BinaryInfo {
            name: kind.as_str().to_string(),
            path: Some(resolved.path.to_string_lossy().to_string()),
            version: None,
            available: false,
            source: Some(resolved.source),
            error: Some(format!("Impossible d'exécuter {}: {error}", kind.as_str())),
        },
    }
}

pub fn diagnose_with(
    connection: &Connection,
    exe_dir: Option<&Path>,
    dev_dir: Option<&Path>,
) -> BinariesDiagnostic {
    let path_env = std::env::var_os("PATH");
    diagnose_with_path(connection, exe_dir, dev_dir, path_env.as_deref())
}

fn diagnose_with_path(
    connection: &Connection,
    exe_dir: Option<&Path>,
    dev_dir: Option<&Path>,
    path_env: Option<&OsStr>,
) -> BinariesDiagnostic {
    let ffmpeg = probe_binary(
        BinaryKind::Ffmpeg,
        resolve_binary_with_path(connection, BinaryKind::Ffmpeg, exe_dir, dev_dir, path_env),
    );
    let ffprobe = probe_binary(
        BinaryKind::Ffprobe,
        resolve_binary_with_path(connection, BinaryKind::Ffprobe, exe_dir, dev_dir, path_env),
    );
    let mut errors = Vec::new();
    if let Some(error) = &ffmpeg.error {
        errors.push(error.clone());
    }
    if let Some(error) = &ffprobe.error {
        errors.push(error.clone());
    }

    let mut hardware_encoders = H264Encoders::default();
    if ffmpeg.available {
        let path = ffmpeg.path.as_ref().expect("available binary has path");
        match Command::new(path)
            .args(["-hide_banner", "-encoders"])
            .output()
        {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);
                hardware_encoders = parse_encoders(&format!("{stdout}\n{stderr}"));
            }
            Ok(_) => errors.push("Impossible de lister les encodeurs ffmpeg".to_string()),
            Err(error) => errors.push(format!(
                "Impossible de lister les encodeurs ffmpeg: {error}"
            )),
        }
    }

    let h264_encoders = hardware_encoders.available();
    if ffmpeg.available && h264_encoders.is_empty() {
        errors.push(format!(
            "Aucun encodeur H.264 disponible parmi {}",
            H264_ENCODER_NAMES.join(", ")
        ));
    }

    let ready = ffmpeg.available && ffprobe.available && !h264_encoders.is_empty();
    BinariesDiagnostic {
        ffmpeg,
        ffprobe,
        h264_encoders,
        hardware_encoders,
        ready,
        errors,
    }
}

pub fn diagnose(connection: &Connection) -> BinariesDiagnostic {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../desktop/binaries");
    diagnose_with(connection, exe_dir.as_deref(), Some(dev_dir.as_path()))
}

pub fn tool_path(connection: &Connection, kind: BinaryKind) -> ApiResult<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf));
    let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../desktop/binaries");
    resolve_binary(
        connection,
        kind,
        exe_dir.as_deref(),
        Some(dev_dir.as_path()),
    )
    .map(|resolved| resolved.path)
    .map_err(|error| ApiError::new("BINARY_UNAVAILABLE", format!("{}: {error}", kind.as_str())))
}

pub fn probe_image_dimensions(connection: &Connection, path: &Path) -> ApiResult<(i64, i64)> {
    let probe = tool_path(connection, BinaryKind::Ffprobe)?;
    let output = Command::new(probe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(path)
        .output()
        .map_err(|error| ApiError::new("FFPROBE_ERROR", format!("ffprobe: {error}")))?;
    if !output.status.success() {
        return Err(ApiError::new(
            "FFPROBE_ERROR",
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let (width, height) = raw
        .split_once('x')
        .ok_or_else(|| ApiError::new("FFPROBE_ERROR", format!("Dimensions illisibles: '{raw}'")))?;
    let width: i64 = width
        .trim()
        .parse()
        .map_err(|_| ApiError::new("FFPROBE_ERROR", format!("Largeur illisible: '{raw}'")))?;
    let height: i64 = height
        .trim()
        .parse()
        .map_err(|_| ApiError::new("FFPROBE_ERROR", format!("Hauteur illisible: '{raw}'")))?;
    Ok((width, height))
}

pub fn ensure_png_file(
    connection: &Connection,
    source: &Path,
    target: &Path,
    source_is_png: bool,
) -> ApiResult<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if source_is_png {
        std::fs::copy(source, target)?;
        return Ok(());
    }
    let ffmpeg = tool_path(connection, BinaryKind::Ffmpeg)?;
    let output = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(source)
        .args(["-frames:v", "1"])
        .arg(target)
        .output()
        .map_err(|error| ApiError::new("FFMPEG_ERROR", format!("ffmpeg: {error}")))?;
    if !output.status.success() {
        return Err(ApiError::new(
            "FFMPEG_ERROR",
            format!(
                "Conversion PNG échouée: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    Ok(())
}

pub fn probe_audio_duration_ms(
    connection: &Connection,
    path: &Path,
    format: &str,
) -> ApiResult<i64> {
    let probe = tool_path(connection, BinaryKind::Ffprobe)
        .map_err(|error| ApiError::new("FFPROBE_UNAVAILABLE", error.message))?;

    let mut command = Command::new(probe);
    command.arg("-v").arg("error");
    if format.eq_ignore_ascii_case("pcm") {
        command.args(["-f", "s16le", "-ar", "24000", "-ac", "1"]);
    }
    let output = command
        .args([
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .map_err(|error| {
            ApiError::new(
                "FFPROBE_ERROR",
                format!("Impossible d'exécuter ffprobe: {error}"),
            )
        })?;
    if !output.status.success() {
        return Err(ApiError::new(
            "FFPROBE_ERROR",
            format!(
                "ffprobe a échoué: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let seconds: f64 = raw
        .parse()
        .map_err(|_| ApiError::new("FFPROBE_ERROR", format!("Durée ffprobe illisible: '{raw}'")))?;
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(ApiError::new(
            "FFPROBE_ERROR",
            format!("Durée ffprobe invalide: '{raw}'"),
        ));
    }
    Ok((seconds * 1000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::storage::{write_setting, StoragePaths};
    use tempfile::tempdir;

    #[test]
    fn parses_versions() {
        assert_eq!(
            parse_version("ffmpeg version 8.1.1 Copyright (c) 2000-2025\nbuilt with gcc"),
            Some("8.1.1".to_string())
        );
        assert_eq!(
            parse_version("ffprobe version n9.1-latest Copyright"),
            Some("n9.1-latest".to_string())
        );
        assert_eq!(parse_version("unexpected output"), None);
    }

    #[test]
    fn parses_h264_encoders() {
        let sample = "Encoders:\n V..... = Video\n ------\n V....D libx264              libx264 H.264\n V....D libopenh264          OpenH264\n V....D h264_vaapi           VAAPI\n V....D h264_nvenc           NVENC\n V....D h264_qsv             QSV\n V....D h264_videotoolbox    VideoToolbox\n V....D h264_amf             AMF\n A....D aac                  AAC\n";
        let encoders = parse_encoders(sample);
        assert!(encoders.libx264);
        assert!(encoders.libopenh264);
        assert!(encoders.h264_vaapi);
        assert!(encoders.h264_nvenc);
        assert!(encoders.h264_qsv);
        assert!(encoders.h264_videotoolbox);
        assert!(encoders.h264_amf);
        assert_eq!(
            encoders.available(),
            vec![
                "libx264",
                "libopenh264",
                "h264_videotoolbox",
                "h264_nvenc",
                "h264_qsv",
                "h264_amf",
                "h264_vaapi"
            ]
        );
    }

    #[test]
    fn reports_missing_binaries() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let diagnostic = diagnose_with_path(
            &connection,
            Some(&dir.path().join("empty-exe")),
            Some(&dir.path().join("empty-dev")),
            None,
        );
        assert!(!diagnostic.ready);
        assert!(!diagnostic.ffmpeg.available);
        assert!(!diagnostic.ffprobe.available);
        assert!(!diagnostic.errors.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn diagnoses_configured_fake_binaries() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();

        let ffmpeg_path = dir.path().join("ffmpeg");
        std::fs::write(
            &ffmpeg_path,
            "#!/bin/sh\nif [ \"$1\" = \"-version\" ]; then echo 'ffmpeg version 9.1'; else printf ' V....D libx264 H.264\\n'; fi\n",
        )
        .unwrap();
        std::fs::set_permissions(&ffmpeg_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let ffprobe_path = dir.path().join("ffprobe");
        std::fs::write(&ffprobe_path, "#!/bin/sh\necho 'ffprobe version 9.1'\n").unwrap();
        std::fs::set_permissions(&ffprobe_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        write_setting(&connection, "ffmpeg_path", ffmpeg_path.to_str().unwrap()).unwrap();
        write_setting(&connection, "ffprobe_path", ffprobe_path.to_str().unwrap()).unwrap();

        let diagnostic = diagnose_with(&connection, None, None);
        assert!(diagnostic.ready, "errors: {:?}", diagnostic.errors);
        assert_eq!(diagnostic.ffmpeg.version.as_deref(), Some("9.1"));
        assert_eq!(diagnostic.ffmpeg.source.as_deref(), Some("settings"));
        assert_eq!(diagnostic.h264_encoders, vec!["libx264"]);
        assert!(diagnostic.errors.is_empty());
    }

    #[test]
    fn reports_invalid_configured_path() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        write_setting(&connection, "ffmpeg_path", "/does/not/exist/ffmpeg").unwrap();
        let result = resolve_binary(&connection, BinaryKind::Ffmpeg, None, None);
        assert!(result.unwrap_err().contains("introuvable"));
    }
}
