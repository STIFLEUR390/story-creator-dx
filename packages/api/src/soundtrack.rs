use std::path::{Path, PathBuf};
use std::process::Command;

use base64::Engine;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::binaries::{self, BinaryKind};
use crate::error::{ApiError, ApiResult};
use crate::library;
use crate::models::{
    ImportMediaInput, SoundtrackMixResult, SoundtrackPreviewResult, SoundtrackSettings,
    UpdateSoundtrackInput,
};
use crate::storage::{self, StoragePaths};

const TARGET_LUFS: f64 = -16.0;

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn episode_info(connection: &Connection, episode_id: &str) -> ApiResult<(String, i64)> {
    connection
        .query_row(
            "SELECT project_id, number FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))
}

fn defaults(episode_id: &str, project_id: &str) -> SoundtrackSettings {
    SoundtrackSettings {
        episode_id: episode_id.to_string(),
        project_id: project_id.to_string(),
        mode: "none".to_string(),
        asset_id: None,
        loop_music: true,
        ducking: true,
        voice_volume_db: 0.0,
        music_volume_db: -14.0,
        fade_in_ms: 1000,
        fade_out_ms: 1500,
        synth_frequency_hz: 55,
        synth_noise_level: 0.08,
        target_lufs: TARGET_LUFS,
        configured: false,
        updated_at: None,
    }
}

pub fn get_soundtrack(connection: &Connection, episode_id: &str) -> ApiResult<SoundtrackSettings> {
    let (project_id, _) = episode_info(connection, episode_id)?;
    let row = connection
        .query_row(
            "SELECT mode, asset_id, loop_music, ducking, voice_volume_db, music_volume_db, fade_in_ms, fade_out_ms, synth_frequency_hz, synth_noise_level, updated_at FROM soundtracks WHERE episode_id = ?1",
            params![episode_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, f64>(4)?,
                    row.get::<_, f64>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, f64>(9)?,
                    row.get::<_, String>(10)?,
                ))
            },
        )
        .optional()?;
    Ok(match row {
        Some((
            mode,
            asset_id,
            loop_music,
            ducking,
            voice_volume_db,
            music_volume_db,
            fade_in_ms,
            fade_out_ms,
            synth_frequency_hz,
            synth_noise_level,
            updated_at,
        )) => SoundtrackSettings {
            episode_id: episode_id.to_string(),
            project_id,
            mode,
            asset_id,
            loop_music: loop_music != 0,
            ducking: ducking != 0,
            voice_volume_db,
            music_volume_db,
            fade_in_ms,
            fade_out_ms,
            synth_frequency_hz,
            synth_noise_level,
            target_lufs: TARGET_LUFS,
            configured: true,
            updated_at: Some(updated_at),
        },
        None => defaults(episode_id, &project_id),
    })
}

pub fn update_soundtrack(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    input: UpdateSoundtrackInput,
) -> ApiResult<SoundtrackSettings> {
    let current = get_soundtrack(connection, episode_id)?;
    let mode = input
        .mode
        .map(|value| value.trim().to_lowercase())
        .unwrap_or(current.mode);
    if !matches!(mode.as_str(), "none" | "synth" | "music") {
        return Err(ApiError::validation(
            "Mode de bande son invalide (none, synth ou music)",
        ));
    }
    let asset_id = match input.asset_id {
        Some(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => current.asset_id.clone(),
    };
    if let Some(asset_id) = asset_id.as_deref() {
        let asset = library::get_asset(connection, paths, asset_id)?;
        if asset.project_id != current.project_id {
            return Err(ApiError::validation(
                "La musique n'appartient pas au projet de l'épisode",
            ));
        }
        if asset.kind != "audio" {
            return Err(ApiError::validation(
                "Le média sélectionné pour la musique n'est pas un audio",
            ));
        }
    }
    if mode == "music" && asset_id.is_none() {
        return Err(ApiError::validation(
            "Le mode music nécessite une musique importée (assetId)",
        ));
    }
    let voice_volume_db = input.voice_volume_db.unwrap_or(current.voice_volume_db);
    let music_volume_db = input.music_volume_db.unwrap_or(current.music_volume_db);
    if !(-30.0..=12.0).contains(&voice_volume_db) {
        return Err(ApiError::validation("Volume voix entre -30 et +12 dB"));
    }
    if !(-60.0..=12.0).contains(&music_volume_db) {
        return Err(ApiError::validation("Volume musique entre -60 et +12 dB"));
    }
    let fade_in_ms = input.fade_in_ms.unwrap_or(current.fade_in_ms);
    let fade_out_ms = input.fade_out_ms.unwrap_or(current.fade_out_ms);
    if !(0..=15000).contains(&fade_in_ms) || !(0..=15000).contains(&fade_out_ms) {
        return Err(ApiError::validation("Fades entre 0 et 15000 ms"));
    }
    let synth_frequency_hz = input
        .synth_frequency_hz
        .unwrap_or(current.synth_frequency_hz);
    if !(30..=500).contains(&synth_frequency_hz) {
        return Err(ApiError::validation(
            "Fréquence de nappe entre 30 et 500 Hz",
        ));
    }
    let synth_noise_level = input.synth_noise_level.unwrap_or(current.synth_noise_level);
    if !(0.0..=1.0).contains(&synth_noise_level) {
        return Err(ApiError::validation("Niveau de bruit rose entre 0 et 1"));
    }
    let loop_music = input.loop_music.unwrap_or(current.loop_music);
    let ducking = input.ducking.unwrap_or(current.ducking);
    let timestamp = now();
    let existing_id: Option<String> = connection
        .query_row(
            "SELECT id FROM soundtracks WHERE episode_id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = existing_id {
        connection.execute(
            "UPDATE soundtracks SET mode = ?1, asset_id = ?2, loop_music = ?3, ducking = ?4, voice_volume_db = ?5, music_volume_db = ?6, fade_in_ms = ?7, fade_out_ms = ?8, synth_frequency_hz = ?9, synth_noise_level = ?10, updated_at = ?11 WHERE id = ?12",
            params![
                mode,
                asset_id,
                i64::from(loop_music),
                i64::from(ducking),
                voice_volume_db,
                music_volume_db,
                fade_in_ms,
                fade_out_ms,
                synth_frequency_hz,
                synth_noise_level,
                timestamp,
                id
            ],
        )?;
    } else {
        connection.execute(
            "INSERT INTO soundtracks (id, project_id, episode_id, mode, asset_id, loop_music, ducking, voice_volume_db, music_volume_db, fade_in_ms, fade_out_ms, synth_frequency_hz, synth_noise_level, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
            params![
                Uuid::new_v4().to_string(),
                current.project_id,
                episode_id,
                mode,
                asset_id,
                i64::from(loop_music),
                i64::from(ducking),
                voice_volume_db,
                music_volume_db,
                fade_in_ms,
                fade_out_ms,
                synth_frequency_hz,
                synth_noise_level,
                timestamp
            ],
        )?;
    }
    storage::sync_project_manifest(connection, paths, &current.project_id)?;
    get_soundtrack(connection, episode_id)
}

pub fn import_music(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    source_path: &str,
    loop_music: Option<bool>,
) -> ApiResult<SoundtrackSettings> {
    let (project_id, _) = episode_info(connection, episode_id)?;
    let asset = library::import_media_file(
        connection,
        paths,
        ImportMediaInput {
            project_id,
            source_path: source_path.to_string(),
            kind: Some("audio".into()),
            episode_id: Some(episode_id.to_string()),
        },
    )?;
    update_soundtrack(
        connection,
        paths,
        episode_id,
        UpdateSoundtrackInput {
            mode: Some("music".into()),
            asset_id: Some(asset.id),
            loop_music,
            ..Default::default()
        },
    )
}

fn collect_voice_files(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<(Vec<PathBuf>, i64)> {
    let project_id = episode_info(connection, episode_id)?.0;
    let project_dir = paths.project_dir(&project_id);
    let mut statement = connection.prepare(
        "SELECT l.position, l.duration_ms, a.relative_path FROM lines l LEFT JOIN assets a ON l.audio_asset_id = a.id WHERE l.episode_id = ?1 ORDER BY l.position ASC, l.created_at ASC",
    )?;
    let rows = statement.query_map(params![episode_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, Option<i64>>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    let mut files = Vec::new();
    let mut duration = 0i64;
    for row in rows {
        let (position, line_duration, relative_path) = row?;
        let Some(relative_path) = relative_path else {
            return Err(ApiError::validation(format!(
                "Voix off manquante pour la ligne {position} : générez la voix off de l'épisode d'abord"
            )));
        };
        let path = project_dir.join(&relative_path);
        if !path.is_file() {
            return Err(ApiError::validation(format!(
                "Fichier audio introuvable pour la ligne {position}: {relative_path}"
            )));
        }
        let duration_ms = match line_duration.filter(|value| *value > 0) {
            Some(value) => value,
            None => binaries::probe_audio_duration_ms(connection, &path, "wav")?,
        };
        files.push(path);
        duration += duration_ms;
    }
    if files.is_empty() {
        return Err(ApiError::validation(
            "Aucune ligne audio : générez la voix off d'abord",
        ));
    }
    Ok((files, duration))
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String], context: &str) -> ApiResult<std::process::Output> {
    let output = Command::new(ffmpeg)
        .args(args)
        .output()
        .map_err(|error| ApiError::new("FFMPEG_ERROR", format!("{context}: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ApiError::new(
            "FFMPEG_ERROR",
            format!(
                "{context}: {}",
                stderr.chars().take(600).collect::<String>()
            ),
        ));
    }
    Ok(output)
}

fn fade_times(duration_ms: i64, fade_in_ms: i64, fade_out_ms: i64) -> (f64, f64, f64) {
    let duration_s = duration_ms.max(1) as f64 / 1000.0;
    let fade_in = (fade_in_ms.max(0) as f64 / 1000.0).min(duration_s * 0.4);
    let fade_out = (fade_out_ms.max(0) as f64 / 1000.0).min(duration_s * 0.4);
    let fade_out_start = (duration_s - fade_out).max(0.0);
    (fade_in, fade_out, fade_out_start)
}

fn generate_nappe(
    connection: &Connection,
    paths: &StoragePaths,
    settings: &SoundtrackSettings,
    duration_ms: i64,
    output: &Path,
) -> ApiResult<()> {
    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    let duration_s = duration_ms.max(1) as f64 / 1000.0;
    let (fade_in, fade_out, fade_out_start) =
        fade_times(duration_ms, settings.fade_in_ms, settings.fade_out_ms);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let filter = format!(
        "[0:a]volume=0.25[drone];[1:a]highpass=f=110,lowpass=f=1200[noise];[drone][noise]amix=inputs=2:duration=longest,afade=t=in:st=0:d={fade_in:.3},afade=t=out:st={fade_out_start:.3}:d={fade_out:.3},volume=0.8[out]"
    );
    let args = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-f".to_string(),
        "lavfi".to_string(),
        "-i".to_string(),
        format!(
            "sine=frequency={}:sample_rate=48000:duration={duration_s:.3}",
            settings.synth_frequency_hz
        ),
        "-f".to_string(),
        "lavfi".to_string(),
        "-i".to_string(),
        format!(
            "anoisesrc=color=pink:amplitude={}:sample_rate=48000:duration={duration_s:.3}",
            settings.synth_noise_level
        ),
        "-filter_complex".to_string(),
        filter,
        "-map".to_string(),
        "[out]".to_string(),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        output.to_string_lossy().to_string(),
    ];
    run_ffmpeg(&ffmpeg, &args, "Génération de la nappe synthétique")?;
    let _ = paths;
    Ok(())
}

fn build_premix(
    connection: &Connection,
    paths: &StoragePaths,
    settings: &SoundtrackSettings,
    voice_files: &[PathBuf],
    voice_duration_ms: i64,
    premix: &Path,
) -> ApiResult<()> {
    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    if let Some(parent) = premix.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let voice_duration_s = voice_duration_ms.max(1) as f64 / 1000.0;
    let (fade_in, fade_out, fade_out_start) =
        fade_times(voice_duration_ms, settings.fade_in_ms, settings.fade_out_ms);
    let mut args: Vec<String> = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
    ];
    for file in voice_files {
        args.push("-i".to_string());
        args.push(file.to_string_lossy().to_string());
    }
    let background_index = voice_files.len();
    let mut background_file: Option<PathBuf> = None;
    match settings.mode.as_str() {
        "synth" => {
            let mut hasher = Sha256::new();
            hasher.update(format!(
                "{}|{}|{}|{}|{}",
                voice_duration_ms,
                settings.synth_frequency_hz,
                settings.synth_noise_level,
                settings.fade_in_ms,
                settings.fade_out_ms
            ));
            let key = format!("{:x}", hasher.finalize());
            let nappe_path = paths
                .cache_dir(None, "soundtrack")
                .join(format!("nappe-{key}.wav"));
            if !nappe_path.is_file() {
                generate_nappe(connection, paths, settings, voice_duration_ms, &nappe_path)?;
            }
            args.push("-i".to_string());
            args.push(nappe_path.to_string_lossy().to_string());
            background_file = Some(nappe_path);
        }
        "music" => {
            let asset_id = settings.asset_id.as_deref().ok_or_else(|| {
                ApiError::validation("Aucune musique sélectionnée pour la bande son")
            })?;
            let asset = library::get_asset(connection, paths, asset_id)?;
            let path = paths
                .project_dir(&asset.project_id)
                .join(&asset.relative_path);
            if !path.is_file() {
                return Err(ApiError::not_found("Fichier musique introuvable"));
            }
            if settings.loop_music {
                args.push("-stream_loop".to_string());
                args.push("-1".to_string());
            }
            args.push("-i".to_string());
            args.push(path.to_string_lossy().to_string());
            background_file = Some(path);
        }
        _ => {}
    }
    let _ = background_file;

    let mut filters = Vec::new();
    if voice_files.len() == 1 {
        filters.push(
            "[0:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[voice]"
                .to_string(),
        );
    } else {
        for index in 0..voice_files.len() {
            filters.push(format!(
                "[{index}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[v{index}]"
            ));
        }
        let inputs: String = (0..voice_files.len())
            .map(|index| format!("[v{index}]"))
            .collect::<Vec<_>>()
            .join("");
        filters.push(format!(
            "{inputs}concat=n={}:v=0:a=1[voice]",
            voice_files.len()
        ));
    }
    filters.push(format!(
        "[voice]volume={}dB[vmain]",
        settings.voice_volume_db
    ));
    if matches!(settings.mode.as_str(), "synth" | "music") {
        filters.push(format!(
            "[{background_index}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,atrim=0:{voice_duration_s:.3},asetpts=PTS-STARTPTS,afade=t=in:st=0:d={fade_in:.3},afade=t=out:st={fade_out_start:.3}:d={fade_out:.3}[bg]"
        ));
        if settings.ducking {
            filters.push("[vmain]asplit=2[vout][vsc]".to_string());
            filters.push(
                "[bg][vsc]sidechaincompress=threshold=0.03:ratio=8:attack=20:release=300:makeup=1[ducked]"
                    .to_string(),
            );
            filters.push(format!(
                "[ducked]volume={}dB[bgvol]",
                settings.music_volume_db
            ));
            filters.push("[vout][bgvol]amix=inputs=2:duration=first:normalize=0[mix]".to_string());
        } else {
            filters.push(format!("[bg]volume={}dB[bgvol]", settings.music_volume_db));
            filters.push("[vmain][bgvol]amix=inputs=2:duration=first:normalize=0[mix]".to_string());
        }
    } else {
        filters.push("[vmain]anull[mix]".to_string());
    }
    args.push("-filter_complex".to_string());
    args.push(filters.join(";"));
    args.push("-map".to_string());
    args.push("[mix]".to_string());
    args.push("-ar".to_string());
    args.push("48000".to_string());
    args.push("-ac".to_string());
    args.push("2".to_string());
    args.push("-c:a".to_string());
    args.push("pcm_s16le".to_string());
    args.push(premix.to_string_lossy().to_string());
    run_ffmpeg(&ffmpeg, &args, "Mixage voix/musique")?;
    Ok(())
}

fn measure_loudnorm(
    ffmpeg: &Path,
    input: &Path,
) -> Option<(String, String, String, String, String)> {
    let output = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-nostats",
            "-i",
            input.to_str()?,
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json",
            "-f",
            "null",
            "-",
        ])
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let start = stderr.find('{')?;
    let end = stderr.rfind('}')?;
    let json: serde_json::Value = serde_json::from_str(&stderr[start..=end]).ok()?;
    Some((
        json.get("input_i")?.as_str()?.to_string(),
        json.get("input_tp")?.as_str()?.to_string(),
        json.get("input_lra")?.as_str()?.to_string(),
        json.get("input_thresh")?.as_str()?.to_string(),
        json.get("target_offset")?.as_str()?.to_string(),
    ))
}

pub fn measure_integrated_lufs(ffmpeg: &Path, input: &Path) -> ApiResult<f64> {
    let output = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-nostats",
            "-i",
            &input.to_string_lossy(),
            "-af",
            "ebur128=peak=true",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|error| ApiError::new("FFMPEG_ERROR", format!("mesure loudness: {error}")))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut value = None;
    for line in stderr.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("I:") {
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(parsed) = token.parse::<f64>() {
                    value = Some(parsed);
                }
            }
        }
    }
    value.ok_or_else(|| ApiError::new("FFMPEG_ERROR", "Loudness intégrée illisible"))
}

fn apply_loudnorm(connection: &Connection, premix: &Path, output: &Path) -> ApiResult<Option<f64>> {
    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let filter = match measure_loudnorm(&ffmpeg, premix) {
        Some((input_i, input_tp, input_lra, input_thresh, target_offset))
            if input_i
                .parse::<f64>()
                .map(|v| v.is_finite())
                .unwrap_or(false) =>
        {
            format!(
                "loudnorm=I=-16:TP=-1.5:LRA=11:measured_I={input_i}:measured_TP={input_tp}:measured_LRA={input_lra}:measured_thresh={input_thresh}:offset={target_offset}:linear=true"
            )
        }
        _ => "loudnorm=I=-16:TP=-1.5:LRA=11".to_string(),
    };
    let args = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        premix.to_string_lossy().to_string(),
        "-af".to_string(),
        filter,
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        output.to_string_lossy().to_string(),
    ];
    run_ffmpeg(&ffmpeg, &args, "Normalisation loudnorm -16 LUFS")?;
    Ok(measure_integrated_lufs(&ffmpeg, output).ok())
}

fn mix_to_file(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    output: &Path,
) -> ApiResult<(i64, Option<f64>)> {
    let settings = get_soundtrack(connection, episode_id)?;
    let (voice_files, voice_duration_ms) = collect_voice_files(connection, paths, episode_id)?;
    let cache_dir = paths.cache_dir(None, "soundtrack");
    std::fs::create_dir_all(&cache_dir)?;
    let premix = cache_dir.join(format!("premix-{episode_id}.wav"));
    build_premix(
        connection,
        paths,
        &settings,
        &voice_files,
        voice_duration_ms,
        &premix,
    )?;
    let integrated = apply_loudnorm(connection, &premix, output)?;
    let _ = std::fs::remove_file(&premix);
    Ok((voice_duration_ms, integrated))
}

pub fn mix_episode(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<SoundtrackMixResult> {
    let (project_id, episode_number) = episode_info(connection, episode_id)?;
    let relative_path = format!("out/{episode_number:02}-mix.wav");
    let project_dir = paths.project_dir(&project_id);
    let output = project_dir.join(&relative_path);
    let (duration_ms, integrated_lufs) = mix_to_file(connection, paths, episode_id, &output)?;
    let bytes = std::fs::metadata(&output)?.len() as usize;
    Ok(SoundtrackMixResult {
        episode_id: episode_id.to_string(),
        path: output.to_string_lossy().to_string(),
        relative_path,
        duration_ms,
        bytes,
        integrated_lufs,
        target_lufs: TARGET_LUFS,
    })
}

pub fn preview_episode(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
) -> ApiResult<SoundtrackPreviewResult> {
    let (project_id, _) = episode_info(connection, episode_id)?;
    let cache_dir = paths.cache_dir(Some(&project_id), "soundtrack");
    std::fs::create_dir_all(&cache_dir)?;
    let full = cache_dir.join(format!("preview-full-{episode_id}.wav"));
    let (duration_ms, _) = mix_to_file(connection, paths, episode_id, &full)?;
    let preview_seconds = (duration_ms.min(15_000) as f64 / 1000.0).max(0.25);
    let preview_duration_ms = (preview_seconds * 1000.0).round() as i64;
    let mp3_path = cache_dir.join(format!("preview-{episode_id}.mp3"));
    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    let mp3_args = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        full.to_string_lossy().to_string(),
        "-t".to_string(),
        format!("{preview_seconds:.3}"),
        "-c:a".to_string(),
        "libmp3lame".to_string(),
        "-b:a".to_string(),
        "128k".to_string(),
        mp3_path.to_string_lossy().to_string(),
    ];
    let (path, mime_type, relative_path) =
        if run_ffmpeg(&ffmpeg, &mp3_args, "Encodage aperçu MP3").is_ok() {
            (
                mp3_path,
                "audio/mpeg".to_string(),
                paths
                    .cache_relative_path(
                        Some(&project_id),
                        "soundtrack",
                        &format!("preview-{episode_id}.mp3"),
                    )
                    .unwrap_or_else(|| format!("cache/soundtrack/preview-{episode_id}.mp3")),
            )
        } else {
            let wav_path = cache_dir.join(format!("preview-{episode_id}.wav"));
            let wav_args = vec![
                "-y".to_string(),
                "-loglevel".to_string(),
                "error".to_string(),
                "-i".to_string(),
                full.to_string_lossy().to_string(),
                "-t".to_string(),
                format!("{preview_seconds:.3}"),
                "-c:a".to_string(),
                "pcm_s16le".to_string(),
                wav_path.to_string_lossy().to_string(),
            ];
            run_ffmpeg(&ffmpeg, &wav_args, "Extrait aperçu WAV")?;
            (
                wav_path,
                "audio/wav".to_string(),
                paths
                    .cache_relative_path(
                        Some(&project_id),
                        "soundtrack",
                        &format!("preview-{episode_id}.wav"),
                    )
                    .unwrap_or_else(|| format!("cache/soundtrack/preview-{episode_id}.wav")),
            )
        };
    let _ = std::fs::remove_file(&full);
    let bytes = std::fs::read(&path)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(SoundtrackPreviewResult {
        episode_id: episode_id.to_string(),
        path: path.to_string_lossy().to_string(),
        relative_path,
        mime_type: mime_type.clone(),
        duration_ms: preview_duration_ms,
        bytes: bytes.len(),
        data_url: format!("data:{mime_type};base64,{encoded}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use tempfile::tempdir;

    fn ffmpeg_or_skip(connection: &Connection) -> Option<PathBuf> {
        binaries::tool_path(connection, BinaryKind::Ffmpeg)
            .ok()
            .filter(|path| path.is_file())
    }

    fn make_voice_file(ffmpeg: &Path, target: &Path, frequency: i64) {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let status = Command::new(ffmpeg)
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("sine=frequency={frequency}:duration=2:sample_rate=48000"),
                "-ac",
                "2",
                "-c:a",
                "pcm_s16le",
                target.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn soundtrack_defaults_validation_and_import_music() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Son".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let timestamp = now();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        let settings = get_soundtrack(&connection, "ep-1").unwrap();
        assert_eq!(settings.mode, "none");
        assert_eq!(settings.target_lufs, -16.0);
        let updated = update_soundtrack(
            &connection,
            &paths,
            "ep-1",
            UpdateSoundtrackInput {
                mode: Some("synth".into()),
                voice_volume_db: Some(1.5),
                music_volume_db: Some(-18.0),
                synth_frequency_hz: Some(80),
                synth_noise_level: Some(0.2),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(updated.mode, "synth");
        assert_eq!(updated.synth_frequency_hz, 80);
        let invalid = update_soundtrack(
            &connection,
            &paths,
            "ep-1",
            UpdateSoundtrackInput {
                voice_volume_db: Some(99.0),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(invalid.code, "VALIDATION_ERROR");
        let music_source = dir.path().join("music.wav");
        std::fs::write(&music_source, b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0").unwrap();
        let imported = import_music(
            &connection,
            &paths,
            "ep-1",
            music_source.to_str().unwrap(),
            Some(true),
        )
        .unwrap();
        assert_eq!(imported.mode, "music");
        assert!(imported.asset_id.is_some());
        assert!(imported.loop_music);
    }

    #[test]
    fn mixes_three_episodes_to_target_loudness_with_synth_and_music() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let Some(ffmpeg) = ffmpeg_or_skip(&connection) else {
            eprintln!("ffmpeg indisponible, test de mixage ignoré");
            return;
        };
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Mix".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let project_dir = paths.project_dir(&project.id);
        let music_source = dir.path().join("music.wav");
        make_voice_file(&ffmpeg, &music_source, 330);
        let timestamp = now();
        for episode_number in 1..=3 {
            let episode_id = format!("ep-{episode_number}");
            let voice_relative = format!("media/audio/{episode_number:02}-01.wav");
            make_voice_file(
                &ffmpeg,
                &project_dir.join(&voice_relative),
                220 + episode_number * 40,
            );
            let voice_asset_id = format!("voice-asset-{episode_number}");
            connection
                .execute(
                    "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                    params![
                        episode_id,
                        project.id,
                        episode_number,
                        format!("Épisode {episode_number}"),
                        timestamp
                    ],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, created_at, updated_at) VALUES (?1, ?2, ?3, 'audio', ?4, 'audio/wav', 1000, 2000, ?5, ?5)",
                    params![
                        voice_asset_id,
                        project.id,
                        episode_id,
                        voice_relative,
                        timestamp
                    ],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO lines (id, episode_id, scene_id, position, text, audio_asset_id, duration_ms, created_at, updated_at) VALUES (?1, ?2, NULL, 1, 'Texte', ?3, 2000, ?4, ?4)",
                    params![format!("line-{episode_number}"), episode_id, voice_asset_id, timestamp],
                )
                .unwrap();
        }
        let music_asset = library::import_media_file(
            &connection,
            &paths,
            ImportMediaInput {
                project_id: project.id.clone(),
                source_path: music_source.to_string_lossy().to_string(),
                kind: Some("audio".into()),
                ..Default::default()
            },
        )
        .unwrap();

        update_soundtrack(
            &connection,
            &paths,
            "ep-1",
            UpdateSoundtrackInput {
                mode: Some("synth".into()),
                voice_volume_db: Some(0.0),
                music_volume_db: Some(-16.0),
                ducking: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        update_soundtrack(
            &connection,
            &paths,
            "ep-2",
            UpdateSoundtrackInput {
                mode: Some("music".into()),
                asset_id: Some(music_asset.id.clone()),
                loop_music: Some(true),
                voice_volume_db: Some(-2.0),
                music_volume_db: Some(-12.0),
                ducking: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        update_soundtrack(
            &connection,
            &paths,
            "ep-3",
            UpdateSoundtrackInput {
                mode: Some("music".into()),
                asset_id: Some(music_asset.id.clone()),
                loop_music: Some(false),
                voice_volume_db: Some(2.0),
                music_volume_db: Some(-20.0),
                ducking: Some(false),
                ..Default::default()
            },
        )
        .unwrap();

        for episode_id in ["ep-1", "ep-2", "ep-3"] {
            let mix = mix_episode(&connection, &paths, episode_id).unwrap();
            assert!(Path::new(&mix.path).is_file());
            assert!(mix.duration_ms >= 2000);
            let measured = mix
                .integrated_lufs
                .or_else(|| measure_integrated_lufs(&ffmpeg, Path::new(&mix.path)).ok())
                .expect("loudness");
            assert!(
                (measured + 16.0).abs() <= 2.0,
                "{episode_id}: loudness {measured} LUFS (target -16)"
            );
        }
        let preview = preview_episode(&connection, &paths, "ep-1").unwrap();
        assert!(preview.data_url.starts_with("data:audio/"));
        assert!(preview.duration_ms <= 15_000);
        assert!(Path::new(&preview.path).is_file());
    }
}
