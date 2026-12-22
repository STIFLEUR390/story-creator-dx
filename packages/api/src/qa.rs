use std::path::Path;
use std::process::Command;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::binaries::{self, BinaryKind};
use crate::error::{ApiError, ApiResult};
use crate::models::{QaCheck, QaFrame, RenderProbe, RenderQaReport, SubtitleResult};
use crate::platform;
use crate::storage::StoragePaths;

fn parse_fps(rate: &str) -> f64 {
    if let Some((num, den)) = rate.split_once('/') {
        let num: f64 = num.parse().unwrap_or(0.0);
        let den: f64 = den.parse().unwrap_or(1.0);
        if den > 0.0 {
            return num / den;
        }
    }
    rate.parse().unwrap_or(0.0)
}

fn faststart_check(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    let read = file.read(&mut buffer).unwrap_or(0);
    let bytes = &buffer[..read];
    let moov = bytes.windows(4).position(|window| window == b"moov");
    let mdat = bytes.windows(4).position(|window| window == b"mdat");
    match (moov, mdat) {
        (Some(moov), Some(mdat)) => moov < mdat,
        (Some(_), None) => true,
        _ => false,
    }
}

#[derive(Debug, Default, PartialEq)]
struct QaAnomalies {
    black_count: usize,
    black_duration_s: f64,
    freeze_count: usize,
    freeze_duration_s: f64,
    silence_count: usize,
    silence_duration_s: f64,
}

fn parse_duration_events(stderr: &str, keys: &[&str]) -> (usize, f64) {
    let mut count = 0usize;
    let mut total = 0.0f64;
    for line in stderr.lines() {
        for key in keys {
            let Some((_, rest)) = line.split_once(key) else {
                continue;
            };
            let token = rest.trim().split_whitespace().next().unwrap_or("");
            if let Ok(value) = token.parse::<f64>() {
                if value.is_finite() && value > 0.0 {
                    count += 1;
                    total += value;
                    break;
                }
            }
        }
    }
    (count, total)
}

fn parse_anomalies(stderr: &str) -> QaAnomalies {
    let (black_count, black_duration_s) = parse_duration_events(stderr, &["black_duration:"]);
    let (freeze_count, freeze_duration_s) = parse_duration_events(
        stderr,
        &["lavfi.freezedetect.freeze_duration:", "freeze_duration:"],
    );
    let (silence_count, silence_duration_s) = parse_duration_events(stderr, &["silence_duration:"]);
    QaAnomalies {
        black_count,
        black_duration_s,
        freeze_count,
        freeze_duration_s,
        silence_count,
        silence_duration_s,
    }
}

fn analyze_anomalies(ffmpeg: &Path, video: &Path) -> Result<QaAnomalies, String> {
    let output = Command::new(ffmpeg)
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(video)
        .args([
            "-vf",
            "blackdetect=d=0.5:pix_th=0.10,freezedetect=n=-60dB:d=1.0",
            "-af",
            "silencedetect=noise=-50dB:d=2.0",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|error| format!("ffmpeg QA: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .chars()
            .take(300)
            .collect());
    }
    Ok(parse_anomalies(&String::from_utf8_lossy(&output.stderr)))
}

fn extract_frame(
    ffmpeg: &Path,
    video: &Path,
    target: &Path,
    time_seconds: f64,
) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let output = Command::new(ffmpeg)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-ss",
            &format!("{time_seconds:.3}"),
            "-i",
            &video.to_string_lossy(),
            "-frames:v",
            "1",
            "-q:v",
            "2",
            &target.to_string_lossy(),
        ])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr)
            .chars()
            .take(300)
            .collect())
    }
}

pub fn validate_render(
    connection: &Connection,
    paths: &StoragePaths,
    episode_id: &str,
    platform_id: &str,
    video_path: &Path,
    subtitles: Option<&SubtitleResult>,
) -> ApiResult<RenderQaReport> {
    let platform = platform::get_platform(connection, platform_id)?;
    let ffprobe = binaries::tool_path(connection, BinaryKind::Ffprobe)?;
    let probe_output = Command::new(&ffprobe)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(video_path)
        .output()
        .map_err(|error| ApiError::new("FFPROBE_ERROR", format!("ffprobe QA: {error}")))?;
    if !probe_output.status.success() {
        return Err(ApiError::new(
            "FFPROBE_ERROR",
            String::from_utf8_lossy(&probe_output.stderr)
                .chars()
                .take(500)
                .collect::<String>(),
        ));
    }
    let payload: Value = serde_json::from_slice(&probe_output.stdout)
        .map_err(|error| ApiError::new("FFPROBE_ERROR", format!("JSON ffprobe: {error}")))?;
    let streams = payload
        .get("streams")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let video_stream = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("video"));
    let audio_stream = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("audio"));
    let duration_s: f64 = payload
        .get("format")
        .and_then(|format| format.get("duration"))
        .and_then(Value::as_str)
        .and_then(|value| value.parse().ok())
        .or_else(|| {
            video_stream
                .and_then(|stream| stream.get("duration"))
                .and_then(Value::as_str)
                .and_then(|value| value.parse().ok())
        })
        .unwrap_or(0.0);
    let width = video_stream
        .and_then(|stream| stream.get("width"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let height = video_stream
        .and_then(|stream| stream.get("height"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let fps = video_stream
        .and_then(|stream| stream.get("r_frame_rate"))
        .and_then(Value::as_str)
        .map(parse_fps)
        .unwrap_or(0.0);
    let video_codec = video_stream
        .and_then(|stream| stream.get("codec_name"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let audio_codec = audio_stream
        .and_then(|stream| stream.get("codec_name"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let bitrate_kbps = payload
        .get("format")
        .and_then(|format| format.get("bit_rate"))
        .and_then(Value::as_str)
        .and_then(|value| value.parse::<f64>().ok())
        .map(|value| (value / 1000.0).round() as i64)
        .unwrap_or(0);
    let duration_ms = (duration_s * 1000.0).round() as i64;
    let faststart = faststart_check(video_path);

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut checks = Vec::new();
    let dimensions_ok = width == platform.width && height == platform.height;
    checks.push(QaCheck {
        name: "dimensions".to_string(),
        ok: dimensions_ok,
        message: format!(
            "{width}x{height} (attendu {}x{})",
            platform.width, platform.height
        ),
    });
    if !dimensions_ok {
        errors.push(format!(
            "Dimensions non conformes: {width}x{height}, attendu {}x{}",
            platform.width, platform.height
        ));
    }
    let fps_ok = (fps - platform.fps as f64).abs() <= 0.2;
    checks.push(QaCheck {
        name: "fps".to_string(),
        ok: fps_ok,
        message: format!("{fps:.2} fps (attendu {})", platform.fps),
    });
    if !fps_ok {
        errors.push(format!(
            "FPS non conforme: {fps:.2} (attendu {})",
            platform.fps
        ));
    }
    let video_ok = video_codec.as_deref() == Some("h264");
    checks.push(QaCheck {
        name: "video_codec".to_string(),
        ok: video_ok,
        message: video_codec.clone().unwrap_or_else(|| "absent".to_string()),
    });
    if !video_ok {
        errors.push("Flux vidéo H.264 absent".to_string());
    }
    let audio_ok = audio_codec.as_deref() == Some("aac");
    checks.push(QaCheck {
        name: "audio_codec".to_string(),
        ok: audio_ok,
        message: audio_codec.clone().unwrap_or_else(|| "absent".to_string()),
    });
    if !audio_ok {
        errors.push("Flux audio AAC absent".to_string());
    }
    let duration_in_range = duration_s >= platform.min_duration_s as f64
        && duration_s <= platform.max_duration_s as f64 + 2.0;
    checks.push(QaCheck {
        name: "duration".to_string(),
        ok: duration_in_range,
        message: format!(
            "{duration_s:.2} s (cible {}-{} s)",
            platform.min_duration_s, platform.max_duration_s
        ),
    });
    if !duration_in_range {
        warnings.push(format!(
            "Durée {duration_s:.1}s hors cible {}-{}s",
            platform.min_duration_s, platform.max_duration_s
        ));
    }
    let bitrate_ok = platform.bitrate_kbps <= 0
        || (bitrate_kbps as f64 - platform.bitrate_kbps as f64).abs()
            <= platform.bitrate_kbps as f64 * 0.6;
    checks.push(QaCheck {
        name: "bitrate".to_string(),
        ok: bitrate_ok,
        message: format!("{} kb/s (cible {})", bitrate_kbps, platform.bitrate_kbps),
    });
    if !bitrate_ok {
        warnings.push("Bitrate éloigné de la cible plateforme".to_string());
    }
    checks.push(QaCheck {
        name: "faststart".to_string(),
        ok: faststart,
        message: if faststart {
            "moov avant mdat".to_string()
        } else {
            "moov absent/après mdat".to_string()
        },
    });
    if !faststart {
        warnings.push("Faststart non détecté (moov après mdat)".to_string());
    }

    if let Some(subtitles) = subtitles {
        let subtitle_ok = subtitles
            .events
            .iter()
            .filter(|event| !event.line_id.starts_with("overlay-"))
            .all(|event| event.text.chars().count() <= 200);
        checks.push(QaCheck {
            name: "subtitles_readable".to_string(),
            ok: subtitle_ok,
            message: format!("{} événement(s) sous-titres", subtitles.events.len()),
        });
        if !subtitle_ok {
            errors.push("Sous-titres trop longs/illisibles".to_string());
        }
        let margin_ok = subtitles.style.margin_v >= 100;
        checks.push(QaCheck {
            name: "subtitles_safe_zone".to_string(),
            ok: margin_ok,
            message: format!("MarginV {}", subtitles.style.margin_v),
        });
        if !margin_ok {
            warnings.push("Marge de sous-titres insuffisante dans la safe zone".to_string());
        }
    }

    let shot_durations: Vec<(i64, Option<i64>)> = {
        let mut statement = connection.prepare(
            "SELECT position, duration_ms FROM storyboard_shots WHERE episode_id = ?1 ORDER BY position ASC",
        )?;
        let rows =
            statement.query_map(params![episode_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        result
    };
    let shot_timing_ok = shot_durations.iter().all(|(_, duration)| {
        duration
            .map(|value| (2500..=6000).contains(&value))
            .unwrap_or(true)
    });
    checks.push(QaCheck {
        name: "shot_durations".to_string(),
        ok: shot_timing_ok,
        message: format!("{} plan(s) entre 2.5 et 6 s", shot_durations.len()),
    });
    if !shot_timing_ok {
        warnings.push("Certains plans ne durent pas entre 2.5 et 6 s".to_string());
    }

    let watermark_flags: i64 = connection
        .query_row(
            "SELECT count(*) FROM storyboard_shots WHERE episode_id = ?1 AND review_flags_json LIKE '%watermark%'",
            params![episode_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if watermark_flags > 0 {
        warnings.push("Filigrane signalé dans la revue visuelle".to_string());
    }
    let review_issues: i64 = connection
        .query_row(
            "SELECT count(*) FROM storyboard_shots WHERE episode_id = ?1 AND (review_flags_json LIKE '%off_topic%' OR review_flags_json LIKE '%duplicate%')",
            params![episode_id],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if review_issues > 0 {
        warnings.push("Images hors-sujet/doublons signalées à la revue".to_string());
    }

    let ffmpeg = binaries::tool_path(connection, BinaryKind::Ffmpeg)?;
    match analyze_anomalies(&ffmpeg, video_path) {
        Ok(anomalies) => {
            checks.push(QaCheck {
                name: "black_frames".to_string(),
                ok: anomalies.black_count == 0,
                message: if anomalies.black_count == 0 {
                    "Aucun plan noir détecté".to_string()
                } else {
                    format!(
                        "{} plan(s) noir(s) ({:.1} s)",
                        anomalies.black_count, anomalies.black_duration_s
                    )
                },
            });
            if anomalies.black_count > 0 {
                warnings.push(format!(
                    "Plans noirs détectés : {} ({:.1} s)",
                    anomalies.black_count, anomalies.black_duration_s
                ));
            }
            checks.push(QaCheck {
                name: "freeze_frames".to_string(),
                ok: anomalies.freeze_count == 0,
                message: if anomalies.freeze_count == 0 {
                    "Aucune image figée détectée".to_string()
                } else {
                    format!(
                        "{} image(s) figée(s) ({:.1} s)",
                        anomalies.freeze_count, anomalies.freeze_duration_s
                    )
                },
            });
            if anomalies.freeze_count > 0 {
                warnings.push(format!(
                    "Images figées détectées : {} ({:.1} s)",
                    anomalies.freeze_count, anomalies.freeze_duration_s
                ));
            }
            checks.push(QaCheck {
                name: "silence".to_string(),
                ok: anomalies.silence_count == 0,
                message: if anomalies.silence_count == 0 {
                    "Aucun silence > 2 s détecté".to_string()
                } else {
                    format!(
                        "{} silence(s) > 2 s ({:.1} s)",
                        anomalies.silence_count, anomalies.silence_duration_s
                    )
                },
            });
            if anomalies.silence_count > 0 {
                warnings.push(format!(
                    "Silences audio détectés : {} ({:.1} s)",
                    anomalies.silence_count, anomalies.silence_duration_s
                ));
            }
        }
        Err(error) => warnings.push(format!(
            "Analyse black/freeze/silence indisponible : {error}"
        )),
    }

    let mut frames = Vec::new();
    if duration_s > 0.5 {
        let timestamp = chrono::Utc::now().format("%Y%m%d%H%M%S").to_string();
        let frame_dir = paths
            .project_dir(&project_id_for_episode(connection, episode_id)?)
            .join("out/qa");
        for (label, fraction) in [("10", 0.10), ("50", 0.50), ("90", 0.90)] {
            let time = (duration_s * fraction).max(0.0);
            let file_name = format!("{timestamp}-{label}.png");
            let target = frame_dir.join(&file_name);
            match extract_frame(&ffmpeg, video_path, &target, time) {
                Ok(()) => frames.push(QaFrame {
                    time_ms: (time * 1000.0).round() as i64,
                    relative_path: format!("out/qa/{file_name}"),
                    path: target.to_string_lossy().to_string(),
                }),
                Err(error) => warnings.push(format!("Extraction frame {label}% échouée: {error}")),
            }
        }
    }
    checks.push(QaCheck {
        name: "key_frames".to_string(),
        ok: !frames.is_empty(),
        message: format!("{} frame(s) extraite(s)", frames.len()),
    });
    if frames.is_empty() {
        warnings.push("Aucune frame clé extraite".to_string());
    }

    Ok(RenderQaReport {
        ok: errors.is_empty(),
        probe: RenderProbe {
            duration_ms,
            width,
            height,
            fps,
            video_codec,
            audio_codec,
            bitrate_kbps,
            faststart,
        },
        frames,
        checks,
        errors,
        warnings,
    })
}

fn project_id_for_episode(connection: &Connection, episode_id: &str) -> ApiResult<String> {
    connection
        .query_row(
            "SELECT project_id FROM episodes WHERE id = ?1",
            params![episode_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Episode '{episode_id}' not found")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ffmpeg_frame_rates() {
        assert!((parse_fps("30/1") - 30.0).abs() < 0.001);
        assert!((parse_fps("30000/1001") - 29.97).abs() < 0.01);
        assert_eq!(parse_fps("0/0"), 0.0);
    }

    #[test]
    fn parses_black_freeze_and_silence_detections() {
        let sample = "\
[blackdetect @ 0x1] black_start:0 black_end:0.8 black_duration:0.8
[blackdetect @ 0x1] black_start:4 black_end:4.5 black_duration:0.5
[freezedetect @ 0x2] lavfi.freezedetect.freeze_start: 1.0
[freezedetect @ 0x2] lavfi.freezedetect.freeze_duration: 1.5
[freezedetect @ 0x2] lavfi.freezedetect.freeze_end: 2.5
[silencedetect @ 0x3] silence_start: 0
[silencedetect @ 0x3] silence_end: 2.3 | silence_duration: 2.3
";
        let anomalies = parse_anomalies(sample);
        assert_eq!(anomalies.black_count, 2);
        assert!((anomalies.black_duration_s - 1.3).abs() < 0.001);
        assert_eq!(anomalies.freeze_count, 1);
        assert!((anomalies.freeze_duration_s - 1.5).abs() < 0.001);
        assert_eq!(anomalies.silence_count, 1);
        assert!((anomalies.silence_duration_s - 2.3).abs() < 0.001);
    }
}
