use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::binaries::{self, BinaryKind};
use crate::error::{ApiError, ApiResult};
use crate::jobs::JobContext;
use crate::models::{
    PlatformPreset, RenderBatchResult, RenderError, RenderInput, RenderOutput, RenderPreview,
};
use crate::platform;
use crate::qa;
use crate::soundtrack;
use crate::storage::{self, StoragePaths};
use crate::subtitles;

const TRANSITION_SECONDS: f64 = 0.35;

fn terminate_child(child: &mut Child) {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        unsafe {
            kill(child.id() as i32, 15);
        }
        let deadline = Instant::now() + Duration::from_millis(800);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    let _ = child.kill();
}

// Polls the child instead of blocking so a cancelled job stops ffmpeg within ~50 ms.
fn run_process(
    command: &mut Command,
    context: Option<&JobContext>,
    partial_output: Option<&Path>,
) -> std::io::Result<std::process::Output> {
    let interrupted = || std::io::Error::new(ErrorKind::Interrupted, "JOB_CANCELLED");
    if context.is_some_and(JobContext::cancelled) {
        return Err(interrupted());
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let Some(context) = context else {
        return child.wait_with_output();
    };
    loop {
        if child.try_wait()?.is_some() {
            return child.wait_with_output();
        }
        if context.cancelled() {
            terminate_child(&mut child);
            let _ = child.wait_with_output();
            if let Some(path) = partial_output {
                let _ = std::fs::remove_file(path);
            }
            return Err(interrupted());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn escape_number(value: f64) -> String {
    format!("{value:.4}")
}

fn motion_filter(
    style: &str,
    width: i64,
    height: i64,
    fps: i64,
    frames: i64,
    focus_x: f64,
    focus_y: f64,
) -> String {
    let frames = frames.max(1);
    match style {
        "static" => format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height}:(iw-{width})*{focus_x:.4}:(ih-{height})*{focus_y:.4},fps={fps},setsar=1,format=yuv420p"
        ),
        "zoom_out" => format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height}:(iw-{width})*{focus_x:.4}:(ih-{height})*{focus_y:.4},zoompan=z='max(1.12-0.0012*on,1.0)':x='iw*{focus_x:.4}-(iw/zoom/2)':y='ih*{focus_y:.4}-(ih/zoom/2)':d={frames}:s={width}x{height}:fps={fps},setsar=1,format=yuv420p"
        ),
        "pan_left" | "pan_right" | "parallax" => {
            let pan = match style {
                "pan_right" => format!("min(iw-iw/zoom,(iw-iw/zoom)*on/{frames})"),
                "parallax" => "max(0,min(iw-iw/zoom,(iw-iw/zoom)*(0.5+0.25*sin(on/30))))".to_string(),
                _ => format!("max(0,(iw-iw/zoom)*(1-on/{frames}))"),
            };
            format!(
                "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height}:(iw-{width})*{focus_x:.4}:(ih-{height})*{focus_y:.4},zoompan=z='1.08':x='{pan}':y='(ih-ih/zoom)/2':d=1:s={width}x{height}:fps={fps},setsar=1,format=yuv420p"
            )
        }
        _ => format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height}:(iw-{width})*{focus_x:.4}:(ih-{height})*{focus_y:.4},zoompan=z='min(1.0+0.0012*on,1.12)':x='iw*{focus_x:.4}-(iw/zoom/2)':y='ih*{focus_y:.4}-(ih/zoom/2)':d={frames}:s={width}x{height}:fps={fps},setsar=1,format=yuv420p"
        ),
    }
}

fn hardware_encoder_usable(ffmpeg: &Path, encoder: &str) -> bool {
    static CACHE: OnceLock<Mutex<HashMap<(PathBuf, String), bool>>> = OnceLock::new();
    let key = (ffmpeg.to_path_buf(), encoder.to_string());
    if let Ok(cache) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
        if let Some(result) = cache.get(&key) {
            return *result;
        }
    }
    let result = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:r=5:d=0.2",
            "-frames:v",
            "1",
            "-c:v",
            encoder,
            "-pix_fmt",
            "yuv420p",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock() {
        cache.insert(key, result);
    }
    result
}

fn encoder_candidates(connection: &Connection, ffmpeg: &Path) -> ApiResult<Vec<String>> {
    let diagnostic = binaries::diagnose(connection);
    let hw = &diagnostic.hardware_encoders;
    let mut candidates = Vec::new();
    if cfg!(target_os = "macos")
        && hw.h264_videotoolbox
        && hardware_encoder_usable(ffmpeg, "h264_videotoolbox")
    {
        candidates.push("h264_videotoolbox".to_string());
    }
    if hw.h264_nvenc && hardware_encoder_usable(ffmpeg, "h264_nvenc") {
        candidates.push("h264_nvenc".to_string());
    }
    if hw.h264_qsv && hardware_encoder_usable(ffmpeg, "h264_qsv") {
        candidates.push("h264_qsv".to_string());
    }
    if cfg!(windows) && hw.h264_amf && hardware_encoder_usable(ffmpeg, "h264_amf") {
        candidates.push("h264_amf".to_string());
    }
    if hw.libx264 {
        candidates.push("libx264".to_string());
    }
    if hw.libopenh264 {
        candidates.push("libopenh264".to_string());
    }
    if candidates.is_empty() {
        return Err(ApiError::new(
            "FFMPEG_ENCODER_MISSING",
            "Aucun encodeur H.264 disponible (libx264/libopenh264 ou matériel)",
        ));
    }
    Ok(candidates)
}

fn append_encoder_args(args: &mut Vec<String>, encoder: &str, bitrate_kbps: i64, preview: bool) {
    args.push("-c:v".to_string());
    args.push(encoder.to_string());
    if encoder == "libx264" {
        args.push("-preset".to_string());
        args.push(if preview { "ultrafast" } else { "veryfast" }.to_string());
        if preview {
            args.push("-crf".to_string());
            args.push("30".to_string());
        }
    }
    if !(preview && encoder == "libx264") {
        let bitrate = if preview { 800 } else { bitrate_kbps };
        args.push("-b:v".to_string());
        args.push(format!("{bitrate}k"));
        if !preview {
            args.push("-maxrate".to_string());
            args.push(format!("{bitrate}k"));
            args.push("-bufsize".to_string());
            args.push(format!("{}k", bitrate * 2));
        }
    }
    args.push("-pix_fmt".to_string());
    args.push("yuv420p".to_string());
}

fn platform_ids_for_render(
    connection: &Connection,
    project_id: &str,
    requested: Option<Vec<String>>,
) -> ApiResult<Vec<PlatformPreset>> {
    if let Some(ids) = requested {
        if !ids.is_empty() {
            let mut platforms = Vec::new();
            for id in ids {
                platforms.push(platform::get_platform(connection, &id)?);
            }
            return Ok(platforms);
        }
    }
    let project = storage::get_project(connection, project_id)?;
    if let Some(platform_id) = project.platform_preset_id.as_deref() {
        return Ok(vec![platform::get_platform(connection, platform_id)?]);
    }
    Ok(vec![platform::get_platform(connection, "platform-tiktok")?])
}

fn scene_animation(
    connection: &Connection,
    scene_id: Option<&str>,
    fallback: &crate::models::AnimationPreset,
) -> (String, String) {
    let fallback_motion = if platform::MOTION_STYLES.contains(&fallback.motion_style.as_str())
        && fallback.motion_style != "auto"
    {
        fallback.motion_style.clone()
    } else {
        "zoom_in".to_string()
    };
    let fallback_transition = if platform::TRANSITION_STYLES
        .contains(&fallback.transition_style.as_str())
        && fallback.transition_style != "auto"
    {
        fallback.transition_style.clone()
    } else {
        "fade".to_string()
    };
    let (motion, transition) = if let Some(scene_id) = scene_id {
        connection
            .query_row(
                "SELECT motion_style, transition_style FROM scenes WHERE id = ?1",
                params![scene_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or_else(|| ("auto".to_string(), "auto".to_string()))
    } else {
        ("auto".to_string(), "auto".to_string())
    };
    let motion = if motion == "auto" {
        fallback_motion
    } else if platform::MOTION_STYLES.contains(&motion.as_str()) {
        motion
    } else {
        fallback_motion
    };
    let transition = if transition == "auto" {
        fallback_transition
    } else if platform::TRANSITION_STYLES.contains(&transition.as_str()) {
        transition
    } else {
        fallback_transition
    };
    (motion, transition)
}

fn write_metadata(
    paths: &StoragePaths,
    project_id: &str,
    platform: &PlatformPreset,
    episode_number: i64,
    output_relative: &str,
    subtitle_relative: Option<&str>,
) -> ApiResult<String> {
    let relative_path = format!("out/{episode_number:02}-{}.metadata.json", platform.slug);
    let path = paths.project_dir(project_id).join(&relative_path);
    let content = json!({
        "platformId": platform.id,
        "platformSlug": platform.slug,
        "platformName": platform.name,
        "metadata": platform.metadata,
        "safeZones": platform.safe_zones,
        "video": output_relative,
        "subtitles": subtitle_relative,
    });
    std::fs::write(&path, serde_json::to_string_pretty(&content)?)?;
    Ok(relative_path)
}

#[allow(clippy::too_many_arguments)]
fn render_one(
    connection: &Connection,
    paths: &StoragePaths,
    project_id: &str,
    episode_id: &str,
    platform: &PlatformPreset,
    animation: &crate::models::AnimationPreset,
    include_subtitles: bool,
    context: Option<&JobContext>,
) -> ApiResult<RenderOutput> {
    let storyboard = crate::storyboard::get_storyboard(connection, episode_id)?;
    if storyboard.shots.is_empty() {
        return Err(ApiError::validation(
            "Aucun storyboard : générez le storyboard et ses images",
        ));
    }
    let project_dir = paths.project_dir(project_id);
    let mut shots = Vec::new();
    for shot in &storyboard.shots {
        let Some(relative) = shot.image_path.as_deref() else {
            return Err(ApiError::validation(format!(
                "Image manquante pour le plan {} : générez les images",
                shot.position
            )));
        };
        let path = crate::security::resolve_inside_project(paths, project_id, relative, &["media"])
            .map_err(|error| {
                ApiError::validation(format!(
                    "Chemin d'image invalide pour le plan {} : {}",
                    shot.position, error.message
                ))
            })?;
        if !path.is_file() {
            return Err(ApiError::validation(format!(
                "Fichier image manquant pour le plan {} : {relative}",
                shot.position
            )));
        }
        shots.push((shot.clone(), path));
    }
    let episode_number: i64 = connection.query_row(
        "SELECT number FROM episodes WHERE id = ?1",
        params![episode_id],
        |row| row.get(0),
    )?;
    let mix = soundtrack::mix_episode(connection, paths, episode_id)?;
    let duration_s = mix.duration_ms as f64 / 1000.0;
    if duration_s <= 0.5 {
        return Err(ApiError::validation(
            "Durée audio trop courte pour rendre une vidéo",
        ));
    }
    let subtitle = if include_subtitles {
        Some(subtitles::generate_subtitles(
            connection,
            paths,
            episode_id,
            Some(&platform.id),
        )?)
    } else {
        None
    };
    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    let out_dir = project_dir.join("out");
    std::fs::create_dir_all(&out_dir)?;
    let relative_output = format!("out/{episode_number:02}-{}.mp4", platform.slug);
    let output_path = project_dir.join(&relative_output);
    if output_path.exists() {
        let _ = std::fs::remove_file(&output_path);
    }

    let shot_sum: f64 = shots
        .iter()
        .map(|(shot, _)| shot.duration_ms as f64 / 1000.0)
        .sum();
    let scale = if shot_sum > 0.0 {
        duration_s / shot_sum
    } else {
        1.0
    };
    let shot_count = shots.len();
    let min_shot = shots
        .iter()
        .map(|(shot, _)| shot.duration_ms as f64 / 1000.0 * scale)
        .fold(f64::INFINITY, f64::min);
    let transition = TRANSITION_SECONDS.min((min_shot * 0.45).max(0.05));
    let mut args: Vec<String> = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
    ];
    // Each image input looped for its segment; the last segment has no transition tail.
    let mut segment_durations = Vec::new();
    for (index, (shot, image)) in shots.iter().enumerate() {
        let shot_duration = (shot.duration_ms as f64 / 1000.0) * scale;
        let segment_duration = if index + 1 == shot_count {
            shot_duration
        } else {
            shot_duration + transition
        };
        segment_durations.push(segment_duration);
        args.push("-loop".to_string());
        args.push("1".to_string());
        args.push("-framerate".to_string());
        args.push(platform.fps.to_string());
        args.push("-t".to_string());
        args.push(escape_number(segment_duration));
        args.push("-i".to_string());
        args.push(image.to_string_lossy().to_string());
    }
    let audio_index = shot_count;
    args.push("-i".to_string());
    args.push(
        project_dir
            .join(&mix.relative_path)
            .to_string_lossy()
            .to_string(),
    );

    let mut filters = Vec::new();
    for (index, (shot, _)) in shots.iter().enumerate() {
        let (motion, _transition) =
            scene_animation(connection, shot.scene_id.as_deref(), animation);
        let frames = (segment_durations[index] * platform.fps as f64).round() as i64;
        filters.push(format!(
            "[{index}:v]{}[v{index}]",
            motion_filter(
                &motion,
                platform.width,
                platform.height,
                platform.fps,
                frames,
                shot.crop_focus_x.clamp(0.0, 1.0),
                shot.crop_focus_y.clamp(0.0, 1.0),
            )
        ));
    }
    let mut last_label = "v0".to_string();
    let mut offset = 0.0;
    for index in 0..shot_count.saturating_sub(1) {
        let (_, transition_style) = scene_animation(
            connection,
            shots[index + 1].0.scene_id.as_deref(),
            animation,
        );
        offset += segment_durations[index] - transition;
        let next_label = format!("x{}", index + 1);
        filters.push(format!(
            "[{last_label}][v{}]xfade=transition={}:duration={}:offset={}[{}]",
            index + 1,
            if transition_style == "auto" {
                animation.transition_style.as_str()
            } else {
                transition_style.as_str()
            },
            escape_number(transition),
            escape_number(offset.max(0.0)),
            next_label
        ));
        last_label = next_label;
    }
    let mut video_label = last_label;
    if let Some(subtitle) = &subtitle {
        filters.push(format!(
            "[{video_label}]ass=filename={}[vsub]",
            Path::new(&subtitle.relative_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("subtitles.ass")
        ));
        video_label = "vsub".to_string();
    }
    filters.push(format!(
        "[{video_label}]fps={},setsar=1,format=yuv420p[vout]",
        platform.fps
    ));
    args.push("-filter_complex".to_string());
    args.push(filters.join(";"));
    args.push("-map".to_string());
    args.push("[vout]".to_string());
    args.push("-map".to_string());
    args.push(format!("{audio_index}:a"));
    args.push("-t".to_string());
    args.push(escape_number(duration_s));
    let candidates = encoder_candidates(connection, &ffmpeg)?;
    let mut last_error = String::new();
    let mut rendered = false;
    for (index, encoder) in candidates.iter().enumerate() {
        let mut attempt_args = args.clone();
        append_encoder_args(&mut attempt_args, encoder, platform.bitrate_kbps, false);
        attempt_args.extend([
            "-c:a".to_string(),
            platform.audio_codec.clone(),
            "-ar".to_string(),
            platform.audio_sample_rate.to_string(),
            "-b:a".to_string(),
            "192k".to_string(),
            "-ac".to_string(),
            "2".to_string(),
        ]);
        if platform.faststart {
            attempt_args.push("-movflags".to_string());
            attempt_args.push("+faststart".to_string());
        }
        attempt_args.push(output_path.to_string_lossy().to_string());
        let mut command = Command::new(&ffmpeg);
        command.args(&attempt_args).current_dir(&out_dir);
        let output = match run_process(&mut command, context, Some(&output_path)) {
            Ok(output) => output,
            Err(error) if error.kind() == ErrorKind::Interrupted => {
                return Err(ApiError::new("JOB_CANCELLED", "JOB_CANCELLED"));
            }
            Err(error) => {
                let _ = std::fs::remove_file(&output_path);
                return Err(ApiError::new(
                    "FFMPEG_ERROR",
                    format!("Rendu ffmpeg: {error}"),
                ));
            }
        };
        if output.status.success() {
            rendered = true;
            break;
        }
        last_error = String::from_utf8_lossy(&output.stderr)
            .chars()
            .take(1200)
            .collect::<String>();
        let _ = std::fs::remove_file(&output_path);
        if index + 1 < candidates.len() {
            log::warn!(
                "encodage {} échoué, tentative avec {}",
                encoder,
                candidates[index + 1]
            );
        }
    }
    if !rendered {
        return Err(ApiError::new(
            "FFMPEG_ERROR",
            format!("Rendu ffmpeg échoué: {last_error}"),
        ));
    }
    let qa_report = qa::validate_render(
        connection,
        paths,
        episode_id,
        &platform.id,
        &output_path,
        subtitle.as_ref(),
    )?;
    let metadata_path = write_metadata(
        paths,
        project_id,
        platform,
        episode_number,
        &relative_output,
        subtitle
            .as_ref()
            .map(|subtitle| subtitle.relative_path.as_str()),
    )?;
    Ok(RenderOutput {
        episode_id: episode_id.to_string(),
        platform_id: platform.id.clone(),
        platform_slug: platform.slug.clone(),
        platform_name: platform.name.clone(),
        path: output_path.to_string_lossy().to_string(),
        relative_path: relative_output,
        metadata_path,
        width: platform.width,
        height: platform.height,
        fps: platform.fps,
        duration_ms: qa_report.probe.duration_ms,
        bitrate_kbps: platform.bitrate_kbps,
        video_codec: "h264".to_string(),
        audio_codec: "aac".to_string(),
        faststart: platform.faststart,
        qa: qa_report,
    })
}

pub fn render_episode(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    platform_ids: Option<Vec<String>>,
    include_subtitles: bool,
    progress: &mut dyn FnMut(f64, &str),
    context: Option<&JobContext>,
) -> ApiResult<RenderBatchResult> {
    let project_id: String = connection
        .query_row(
            "SELECT project_id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))?;
    let platforms = platform_ids_for_render(connection, &project_id, platform_ids)?;
    let project = storage::get_project(connection, &project_id)?;
    let animation = match project.animation_preset_id.as_deref() {
        Some(preset_id) => platform::get_animation_preset(connection, preset_id)?,
        None => platform::list_animation_presets(connection)?
            .into_iter()
            .find(|preset| preset.is_builtin)
            .ok_or_else(|| ApiError::not_found("Aucun preset d'animation disponible"))?,
    };
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    for (index, platform) in platforms.iter().enumerate() {
        if context.is_some_and(JobContext::cancelled) {
            return Err(ApiError::new("JOB_CANCELLED", "JOB_CANCELLED"));
        }
        progress(
            index as f64 / platforms.len().max(1) as f64 * 0.9,
            &format!(
                "Rendu {} ({}/{})",
                platform.name,
                index + 1,
                platforms.len()
            ),
        );
        match render_one(
            connection,
            paths,
            &project_id,
            episode_id,
            platform,
            &animation,
            include_subtitles,
            context,
        ) {
            Ok(output) => outputs.push(output),
            Err(error) if error.message == "JOB_CANCELLED" => return Err(error),
            Err(error) => errors.push(RenderError {
                platform_id: Some(platform.id.clone()),
                message: error.message,
            }),
        }
    }
    progress(1.0, "Rendu terminé");
    if outputs.is_empty() && !errors.is_empty() {
        return Err(ApiError::new(
            "RENDER_FAILED",
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        ));
    }
    Ok(RenderBatchResult {
        episode_id: episode_id.to_string(),
        outputs,
        errors,
    })
}

pub fn run_render_job(context: &JobContext, paths: &StoragePaths) -> Result<Value, String> {
    let input: RenderInput = serde_json::from_value(context.payload.clone())
        .map_err(|error| format!("Payload de rendu invalide: {error}"))?;
    if input.episode_id.trim().is_empty() {
        return Err("episodeId manquant".to_string());
    }
    context.log("info", "Préparation du rendu");
    // Separate connection: progress()/log() lock the shared DB, so holding that
    // mutex here would deadlock the first progress callback.
    let connection = Connection::open(&paths.db_path)
        .map_err(|error| format!("Ouverture base de rendu: {error}"))?;
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| format!("Configuration base de rendu: {error}"))?;
    let mut progress = |percent: f64, message: &str| {
        context.progress(percent * 100.0);
        context.log("info", message);
    };
    let result = render_episode(
        &connection,
        paths,
        &input.episode_id,
        input.platform_preset_ids,
        input.include_subtitles.unwrap_or(true),
        &mut progress,
        Some(context),
    )
    .map_err(|error| error.message)?;
    serde_json::to_value(result).map_err(|error| error.to_string())
}

pub fn render_preview(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    platform_preset_id: &str,
) -> ApiResult<RenderPreview> {
    let (project_id, episode_number): (String, i64) = connection
        .query_row(
            "SELECT project_id, number FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))?;
    let platform = platform::get_platform(connection, platform_preset_id)?;
    let source_relative = format!("out/{episode_number:02}-{}.mp4", platform.slug);
    let source_path =
        crate::security::resolve_inside_project(paths, &project_id, &source_relative, &["out"])?;
    if !source_path.is_file() {
        return Err(ApiError::not_found(format!(
            "Rendu introuvable: {source_relative}"
        )));
    }
    let project_dir = paths.project_dir(&project_id);
    let preview_dir = project_dir.join("cache/preview");
    std::fs::create_dir_all(&preview_dir)?;
    let preview_path = preview_dir.join(format!("{episode_number:02}-{}.mp4", platform.slug));
    let needs_encode = match (
        std::fs::metadata(&source_path).and_then(|meta| meta.modified()),
        std::fs::metadata(&preview_path).and_then(|meta| meta.modified()),
    ) {
        (Ok(source), Ok(preview)) => source > preview,
        (Ok(_), Err(_)) => true,
        _ => false,
    };
    if needs_encode {
        let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
        let candidates = encoder_candidates(connection, &ffmpeg)?;
        let base_args = vec![
            "-y".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            source_path.to_string_lossy().to_string(),
            "-t".to_string(),
            "15".to_string(),
            "-vf".to_string(),
            "scale=360:-2".to_string(),
        ];
        let mut last_error = String::new();
        let mut encoded = false;
        for (index, encoder) in candidates.iter().enumerate() {
            let mut args = base_args.clone();
            append_encoder_args(&mut args, encoder, 0, true);
            args.extend([
                "-c:a".to_string(),
                "aac".to_string(),
                "-b:a".to_string(),
                "96k".to_string(),
                "-movflags".to_string(),
                "+faststart".to_string(),
                preview_path.to_string_lossy().to_string(),
            ]);
            let output = Command::new(&ffmpeg)
                .args(&args)
                .output()
                .map_err(|error| {
                    ApiError::new("FFMPEG_ERROR", format!("Aperçu ffmpeg: {error}"))
                })?;
            if output.status.success() {
                encoded = true;
                break;
            }
            last_error = String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(500)
                .collect::<String>();
            let _ = std::fs::remove_file(&preview_path);
            if index + 1 < candidates.len() {
                log::warn!(
                    "aperçu {} échoué, tentative avec {}",
                    encoder,
                    candidates[index + 1]
                );
            }
        }
        if !encoded {
            return Err(ApiError::new(
                "FFMPEG_ERROR",
                format!("Aperçu ffmpeg échoué: {last_error}"),
            ));
        }
    }
    let bytes = crate::security::read_file_limited(&preview_path, 15 * 1024 * 1024)?;
    let duration_ms =
        binaries::probe_audio_duration_ms(connection, &preview_path, "mp4").unwrap_or(15_000);
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(RenderPreview {
        episode_id: episode_id.to_string(),
        platform_id: platform.id,
        mime_type: "video/mp4".to_string(),
        data_url: format!("data:video/mp4;base64,{encoded}"),
        bytes: bytes.len(),
        duration_ms,
    })
}

pub fn episode_project_id(connection: &Connection, episode_id: &str) -> ApiResult<String> {
    connection
        .query_row(
            "SELECT project_id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))
}

pub fn render_start(
    jobs: &std::sync::Arc<crate::jobs::JobManager>,
    project_id: String,
    input: RenderInput,
) -> ApiResult<crate::models::Job> {
    let payload = serde_json::to_value(&input)?;
    jobs.submit(
        "render",
        Some(project_id),
        Some(input.episode_id.clone()),
        payload,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::models::CreateProjectInput;
    use crate::storage::create_project;
    use std::path::PathBuf;
    use std::process::Command;
    use tempfile::tempdir;

    fn require_ffmpeg(connection: &Connection) -> PathBuf {
        let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)
            .ok()
            .filter(|path| path.is_file())
            .expect(
                "ffmpeg est requis pour les tests de rendu (installer ffmpeg ou lancer `bun run fetch:ffmpeg`)",
            );
        binaries::tool_path(connection, BinaryKind::Ffprobe)
            .ok()
            .filter(|path| path.is_file())
            .expect(
                "ffprobe est requis pour les tests de rendu (installer ffmpeg ou lancer `bun run fetch:ffmpeg`)",
            );
        ffmpeg
    }

    fn image(ffmpeg: &Path, path: &Path, color: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let status = Command::new(ffmpeg)
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("color=c={color}:s=1080x1920:d=1"),
                "-frames:v",
                "1",
                path.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn voice(ffmpeg: &Path, path: &Path, duration: i64) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let status = Command::new(ffmpeg)
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("sine=frequency=440:duration={duration}:sample_rate=48000"),
                "-ac",
                "2",
                "-c:a",
                "pcm_s16le",
                path.to_str().unwrap(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    #[cfg(unix)]
    fn cancelling_job_kills_long_process_and_removes_partial_output() {
        use std::time::{Duration, Instant};
        let dir = tempdir().unwrap();
        let partial = dir.path().join("partial.mp4");
        let context = JobContext::test_instance();
        let canceller = {
            let context = context.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                context.request_cancel();
            })
        };
        let mut command = Command::new("sh");
        command.args([
            "-c",
            "echo partial > \"$0\"; exec sleep 30",
            partial.to_str().unwrap(),
        ]);
        let start = Instant::now();
        let result = run_process(&mut command, Some(&context), Some(&partial));
        canceller.join().unwrap();
        let error = result.expect_err("process should be cancelled");
        assert_eq!(error.kind(), ErrorKind::Interrupted);
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "took {:?}",
            start.elapsed()
        );
        assert!(!partial.exists(), "partial output must be removed");
    }

    #[test]
    fn golden_render_is_deterministic_and_complete() {
        use crate::storyboard::{canonical_shot_image_relative, get_storyboard};
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffmpeg = require_ffmpeg(&connection);
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Golden".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let timestamp = chrono::Utc::now().to_rfc3339();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-golden', ?1, 1, 'Épisode golden', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-golden', 'ep-golden', 1, 'Scène', 'Trois plans fixes.', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden");
        let texts = [
            "Le baobab écoute les ancêtres.",
            "La rivière raconte l'histoire.",
            "Le vent répond doucement.",
        ];
        for (index, text) in texts.iter().enumerate() {
            let position = index as i64 + 1;
            let suffix = format!("{position:02}");
            let image_relative = canonical_shot_image_relative(1, position);
            let image_path = paths.project_dir(&project.id).join(&image_relative);
            std::fs::create_dir_all(image_path.parent().unwrap()).unwrap();
            std::fs::copy(fixture_dir.join(format!("shot-{suffix}.png")), &image_path).unwrap();
            let audio_relative = format!("media/audio/01-{suffix}.wav");
            let audio_path = paths.project_dir(&project.id).join(&audio_relative);
            std::fs::create_dir_all(audio_path.parent().unwrap()).unwrap();
            std::fs::copy(fixture_dir.join(format!("line-{suffix}.wav")), &audio_path).unwrap();
            let image_asset = format!("golden-image-{position}");
            let audio_asset = format!("golden-audio-{position}");
            connection
                .execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, width, height, created_at, updated_at) VALUES (?1, ?2, 'ep-golden', 'image', ?3, 'image/png', ?4, 108, 192, ?5, ?5)",
                    params![
                        image_asset,
                        project.id,
                        image_relative,
                        std::fs::metadata(&image_path).unwrap().len() as i64,
                        timestamp
                    ],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, created_at, updated_at) VALUES (?1, ?2, 'ep-golden', 'audio', ?3, 'audio/wav', ?4, 3000, ?5, ?5)",
                    params![
                        audio_asset,
                        project.id,
                        audio_relative,
                        std::fs::metadata(&audio_path).unwrap().len() as i64,
                        timestamp
                    ],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, audio_asset_id, created_at, updated_at) VALUES (?1, 'ep-golden', 'sc-golden', ?2, ?3, 3000, ?4, ?5, ?5)",
                    params![
                        format!("golden-line-{position}"),
                        position,
                        text,
                        audio_asset,
                        timestamp
                    ],
                )
                .unwrap();
            let start_ms = index as i64 * 3000;
            connection
                .execute(
                    "INSERT INTO storyboard_shots (id, episode_id, scene_id, position, start_ms, end_ms, duration_ms, description, prompt, prompt_hash, image_asset_id, image_generated_prompt_hash, crop_focus_x, crop_focus_y, created_at, updated_at) VALUES (?1, 'ep-golden', 'sc-golden', ?2, ?3, ?4, 3000, ?5, 'prompt golden', 'golden-hash', ?6, 'golden-hash', 0.5, 0.5, ?7, ?7)",
                    params![
                        format!("golden-shot-{position}"),
                        position,
                        start_ms,
                        start_ms + 3000,
                        text,
                        image_asset,
                        timestamp
                    ],
                )
                .unwrap();
        }
        let shots = get_storyboard(&connection, "ep-golden").unwrap().shots;
        assert_eq!(shots.len(), 3);
        for shot in &shots {
            assert!(
                (3000..=5000).contains(&shot.duration_ms),
                "durée de plan hors 3-5 s: {} ms",
                shot.duration_ms
            );
        }
        let mut progress = |_percent: f64, _message: &str| {};
        let result = render_episode(
            &connection,
            &paths,
            "ep-golden",
            Some(vec!["platform-tiktok".to_string()]),
            true,
            &mut progress,
            None,
        )
        .unwrap();
        assert!(result.errors.is_empty(), "errors: {:?}", result.errors);
        assert_eq!(result.outputs.len(), 1);
        let output = &result.outputs[0];
        assert!(Path::new(&output.path).is_file());
        assert!(output.qa.ok, "QA errors: {:?}", output.qa.errors);
        assert_eq!(output.qa.probe.width, 1080);
        assert_eq!(output.qa.probe.height, 1920);
        assert!((output.qa.probe.fps - 30.0).abs() < 0.2);
        assert_eq!(output.qa.probe.video_codec.as_deref(), Some("h264"));
        assert_eq!(output.qa.probe.audio_codec.as_deref(), Some("aac"));
        assert!(output.qa.probe.faststart);
        assert!(
            (output.qa.probe.duration_ms - 9000).abs() < 300,
            "durée {} ms",
            output.qa.probe.duration_ms
        );
        assert_eq!(output.qa.frames.len(), 3);
        assert!(output
            .qa
            .checks
            .iter()
            .any(|check| check.name == "subtitles_readable" && check.ok));
        let subtitle_path = paths.project_dir(&project.id).join("out/01-tiktok.ass");
        let subtitles = std::fs::read_to_string(&subtitle_path).unwrap();
        for text in texts {
            assert!(
                subtitles.contains(text),
                "sous-titre absent: {text} dans {subtitles}"
            );
        }
        let mix_path = paths.project_dir(&project.id).join("out/01-mix.wav");
        let lufs = crate::soundtrack::measure_integrated_lufs(&ffmpeg, &mix_path).unwrap();
        assert!(
            (lufs - (-16.0)).abs() < 3.0,
            "loudness hors cible: {lufs} LUFS"
        );
    }

    #[test]
    fn renders_valid_mp4_variants_from_manifest() {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let ffmpeg = require_ffmpeg(&connection);
        let project = create_project(
            &connection,
            &paths,
            CreateProjectInput {
                name: "Rendu".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let timestamp = chrono::Utc::now().to_rfc3339();
        connection
            .execute(
                "INSERT INTO episodes (id, project_id, number, title, created_at, updated_at) VALUES ('ep-1', ?1, 1, 'Épisode', ?2, ?2)",
                params![project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO scenes (id, episode_id, position, title, description, created_at, updated_at) VALUES ('sc-1', 'ep-1', 1, 'Scène', 'Awa marche vers le fleuve.', ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO lines (id, episode_id, scene_id, position, text, duration_ms, created_at, updated_at) VALUES ('li-1', 'ep-1', 'sc-1', 1, 'Awa marche vers le fleuve et regarde le baobab.', 10000, ?1, ?1)",
                params![timestamp],
            )
            .unwrap();
        let storyboard =
            crate::storyboard::generate_storyboard(&connection, &paths, "ep-1").unwrap();
        assert!(storyboard.shots.len() >= 3);
        let voice_path = paths.project_dir(&project.id).join("media/audio/01-01.wav");
        voice(&ffmpeg, &voice_path, 10);
        let voice_asset = "voice-asset";
        connection
            .execute(
                "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, bytes, duration_ms, created_at, updated_at) VALUES (?1, ?2, 'ep-1', 'audio', 'media/audio/01-01.wav', 'audio/wav', 10000, 10000, ?3, ?3)",
                params![voice_asset, project.id, timestamp],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE lines SET audio_asset_id = ?1 WHERE id = 'li-1'",
                params![voice_asset],
            )
            .unwrap();
        for (index, shot) in storyboard.shots.iter().enumerate() {
            let relative = crate::storyboard::canonical_shot_image_relative(1, shot.position);
            let path = paths.project_dir(&project.id).join(&relative);
            image(&ffmpeg, &path, ["#204060", "#406020", "#602040"][index % 3]);
            let asset_id = format!("image-{index}");
            connection
                .execute(
                    "INSERT INTO assets (id, project_id, episode_id, kind, relative_path, mime_type, created_at, updated_at) VALUES (?1, ?2, 'ep-1', 'image', ?3, 'image/png', ?4, ?4)",
                    params![asset_id, project.id, relative, timestamp],
                )
                .unwrap();
            connection
                .execute(
                    "UPDATE storyboard_shots SET image_asset_id = ?1, image_generated_prompt_hash = prompt_hash WHERE id = ?2",
                    params![asset_id, shot.id],
                )
                .unwrap();
        }
        crate::platform::update_project_animation(
            &connection,
            &paths,
            &project.id,
            crate::models::UpdateProjectAnimationInput {
                animation_preset_id: Some("anim-kinetic".into()),
                scenes: None,
            },
        )
        .unwrap();
        let platforms = vec![
            "platform-tiktok".to_string(),
            "platform-youtube-shorts".to_string(),
            "platform-instagram-reels".to_string(),
            "platform-facebook-reels".to_string(),
        ];
        let mut progress = |_percent: f64, _message: &str| {};
        let result = render_episode(
            &connection,
            &paths,
            "ep-1",
            Some(platforms),
            true,
            &mut progress,
            None,
        )
        .unwrap();
        assert_eq!(result.outputs.len(), 4, "errors: {:?}", result.errors);
        for output in &result.outputs {
            assert!(Path::new(&output.path).is_file());
            assert_eq!(output.width, 1080);
            assert_eq!(output.height, 1920);
            assert_eq!(output.fps, 30);
            assert!(output.qa.ok, "QA errors: {:?}", output.qa.errors);
            assert_eq!(output.qa.probe.width, 1080);
            assert_eq!(output.qa.probe.height, 1920);
            assert!((output.qa.probe.fps - 30.0).abs() < 0.2);
            assert_eq!(output.qa.probe.video_codec.as_deref(), Some("h264"));
            assert_eq!(output.qa.probe.audio_codec.as_deref(), Some("aac"));
            assert!(output.qa.probe.faststart);
            assert_eq!(output.qa.frames.len(), 3);
            assert!(output
                .qa
                .checks
                .iter()
                .any(|check| check.name == "black_frames"));
            assert!(output
                .qa
                .checks
                .iter()
                .any(|check| check.name == "freeze_frames"));
            assert!(output.qa.checks.iter().any(|check| check.name == "silence"));
            assert!(
                Path::new(&paths.project_dir(&project.id).join(&output.relative_path)).is_file()
            );
            assert!(
                Path::new(&paths.project_dir(&project.id).join(&output.metadata_path)).is_file()
            );
            assert!(output.qa.probe.duration_ms > 5000);
            assert!(
                (output.qa.probe.duration_ms - 10000).abs() < 800,
                "duration {}",
                output.qa.probe.duration_ms
            );
        }
        let subtitle_count = std::fs::read_dir(paths.project_dir(&project.id).join("out"))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().and_then(|e| e.to_str()) == Some("ass"))
            .count();
        assert_eq!(subtitle_count, 4);
        let preview = render_preview(&connection, &paths, "ep-1", "platform-tiktok").unwrap();
        assert!(preview.data_url.starts_with("data:video/mp4;base64,"));
        assert!(preview.bytes > 0);
        assert!(preview.duration_ms > 0);
    }
}
