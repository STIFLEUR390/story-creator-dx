use chrono::Utc;
use rusqlite::params;
use rusqlite::OptionalExtension;

use argon2::password_hash::PasswordHasher;

use crate::error::ApiResult;

const DEFAULT_AUTH_USER: &str = "admin";
const DEFAULT_AUTH_PASSWORD: &str = "story-creator";

const DEFAULT_STYLE_SUFFIX: &str = "sans texte, sans filigrane, sans signature, aucun objet moderne, aucun anachronisme, cohérence des tenues et des visages";

pub fn seed_defaults(connection: &rusqlite::Connection) -> ApiResult<()> {
    let timestamp = Utc::now().to_rfc3339();
    seed_default_account(connection, &timestamp)?;
    // Built-in offline TTS provider (Kokoro-82M embedded) and FR voice profile.
    connection.execute(
        "INSERT OR IGNORE INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES ('local-kokoro', 'TTS local (Kokoro)', 'local://kokoro', 'local-kokoro', '{\"text\":[],\"image\":[],\"tts\":[\"kokoro-82m\"]}', '{\"text\":false,\"image\":false,\"tts\":true,\"vision\":false}', 0, 0, 1, ?1, ?1)",
        params![timestamp],
    )?;
    // Migrate the removed Piper defaults to Kokoro without touching unrelated providers.
    connection.execute(
        "DELETE FROM voice_profiles WHERE id IN ('voice-preset-local-siwis', 'voice-preset-local-mls', 'voice-preset-local-gilles')",
        [],
    )?;
    connection.execute(
        "UPDATE voice_profiles SET provider_id = 'local-kokoro', model = 'kokoro-82m', voice = 'ff_siwis', params_json = '{\"response_format\":\"wav\"}', updated_at = ?1 WHERE provider_id = 'local-piper'",
        params![timestamp],
    )?;
    connection.execute("DELETE FROM provider_configs WHERE id = 'local-piper'", [])?;
    connection.execute(
        "INSERT OR IGNORE INTO voice_profiles (id, project_id, name, provider_id, model, voice, language, instructions, params_json, created_at, updated_at) VALUES ('voice-preset-local-kokoro', NULL, 'Narrateur local — Siwis (Kokoro, recommandée)', 'local-kokoro', 'kokoro-82m', 'ff_siwis', 'fr', 'Voix locale hors ligne Kokoro-82M, stable d''une vidéo à l''autre.', '{\"response_format\":\"wav\"}', ?1, ?1)",
        params![timestamp],
    )?;
    let already_seeded: Option<String> = connection
        .query_row(
            "SELECT value FROM settings WHERE key = 'defaults_seeded_v1'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if already_seeded.as_deref() == Some("1") {
        // Keep the shipped default in sync with the deployed FreeLLMAPI endpoint
        // without overriding a value the user customized.
        connection.execute(
            "UPDATE provider_configs SET base_url = 'https://ia-freellmapi.applix.fr/v1', updated_at = ?1 WHERE id = 'freellmapi' AND base_url = 'http://localhost:3001/v1'",
            params![Utc::now().to_rfc3339()],
        )?;
        // The deployed FreeLLMAPI media catalog routes speech/images through
        // model "auto"; migrate the old provider-specific preset placeholders.
        connection.execute(
            "UPDATE voice_profiles SET model = 'auto', updated_at = ?1 WHERE provider_id = 'freellmapi' AND model IN ('elevenlabs/eleven-multilingual-v2', 'google/gemini-2.5-flash-preview-tts', 'azure/mai-voice-1')",
            params![Utc::now().to_rfc3339()],
        )?;
        if let Some(models_json) = connection
            .query_row(
                "SELECT models_json FROM provider_configs WHERE id = 'openrouter'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            if let Ok(mut models) = serde_json::from_str::<serde_json::Value>(&models_json) {
                if let Some(tts) = models.get_mut("tts").and_then(|value| value.as_array_mut()) {
                    let mut changed = false;
                    for entry in tts.iter_mut() {
                        if entry.as_str() == Some("openai/gpt-audio-mini") {
                            *entry = serde_json::Value::String("fish-audio/s3-pro:free".into());
                            changed = true;
                        }
                    }
                    if changed {
                        connection.execute(
                            "UPDATE provider_configs SET models_json = ?1, updated_at = ?2 WHERE id = 'openrouter'",
                            params![
                                serde_json::to_string(&models)?,
                                Utc::now().to_rfc3339()
                            ],
                        )?;
                    }
                }
            }
        }
        seed_platform_and_animation_defaults(connection, &Utc::now().to_rfc3339())?;
        return Ok(());
    }
    let timestamp = Utc::now().to_rfc3339();

    // Provider profiles: FreeLLMAPI first, OpenRouter as fallback.
    connection.execute(
        "INSERT OR IGNORE INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 10, 1, ?7, ?7)",
        params![
            "freellmapi",
            "FreeLLMAPI (priorité)",
            "https://ia-freellmapi.applix.fr/v1",
            "openai-compatible",
            r#"{"text":["auto","auto:smart","auto:fast","auto:balanced"],"image":["auto"],"tts":["auto"]}"#,
            r#"{"text":true,"image":true,"tts":true,"vision":true}"#,
            timestamp
        ],
    )?;
    connection.execute(
        "INSERT OR IGNORE INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 20, 1, ?7, ?7)",
        params![
            "openrouter",
            "OpenRouter (secours)",
            "https://openrouter.ai/api/v1",
            "openrouter",
            r#"{"text":["openrouter/auto"],"image":["google/gemini-2.5-flash-image"],"tts":["fish-audio/s3-pro:free"]}"#,
            r#"{"text":true,"image":true,"tts":true,"vision":true}"#,
            timestamp
        ],
    )?;

    let styles = [
        (
            "style-african-cinematic",
            "Peinture africaine cinématographique",
            "Huiles riches, lumière dorée de l'heure bleue, textures artisanales, motifs culturels authentiques.",
            "peinture africaine cinématographique, huiles riches, lumière dorée de l'heure bleue, textures artisanales, composition verticale cinématographique",
        ),
        (
            "style-photoreal",
            "Photoréaliste",
            "Rendu photographique réaliste, lumière naturelle et détails fins.",
            "photographie réaliste, objectif 35mm, lumière naturelle cinématographique, détail fin, profondeur de champ, composition verticale",
        ),
        (
            "style-engraving",
            "Estampe",
            "Gravure à l'encre, hachures fines et palette limitée.",
            "estampe gravée à l'encre, hachures fines, palette limitée, papier texturé, composition verticale",
        ),
        (
            "style-watercolor",
            "Aquarelle narrative",
            "Lavis lumineux, contours souples et papier grain fin.",
            "aquarelle narrative, lavis lumineux, contours souples, papier grain fin, composition verticale",
        ),
        (
            "style-animation-2d",
            "Animation 2D",
            "Illustration animée stylisée, aplats de couleur et lignes nettes.",
            "illustration animée 2D stylisée, aplats de couleur, lignes nettes, éclairage chaleureux, composition verticale",
        ),
    ];
    for (id, name, description, prefix) in styles {
        connection.execute(
            "INSERT OR IGNORE INTO style_presets (id, name, description, prompt_prefix, prompt_suffix, is_builtin, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            params![id, name, description, prefix, DEFAULT_STYLE_SUFFIX, timestamp],
        )?;
    }

    let platforms = [
        (
            "platform-tiktok",
            "tiktok",
            "TikTok",
            r#"{"top":120,"bottom":420,"left":60,"right":60}"#,
        ),
        (
            "platform-youtube-shorts",
            "youtube-shorts",
            "YouTube Shorts",
            r#"{"top":140,"bottom":380,"left":60,"right":60}"#,
        ),
        (
            "platform-instagram-reels",
            "instagram-reels",
            "Instagram Reels",
            r#"{"top":140,"bottom":400,"left":60,"right":60}"#,
        ),
        (
            "platform-facebook-reels",
            "facebook-reels",
            "Facebook Reels",
            r#"{"top":120,"bottom":420,"left":60,"right":60}"#,
        ),
    ];
    for (id, slug, name, safe_zones) in platforms {
        connection.execute(
            "INSERT OR IGNORE INTO platform_presets (id, slug, name, aspect_ratio, width, height, fps, min_duration_s, max_duration_s, safe_zones_json, metadata_json, is_builtin, created_at, updated_at) VALUES (?1, ?2, ?3, '9:16', 1080, 1920, 30, 30, 90, ?4, '{}', 1, ?5, ?5)",
            params![id, slug, name, safe_zones, timestamp],
        )?;
    }

    let voices = [
        (
            "voice-preset-fr-elevenlabs",
            "Français — FreeLLMAPI (voix chaleureuse)",
            "auto",
            "nova",
            "Narration française chaleureuse, débit naturel, articulation soignée.",
        ),
        (
            "voice-preset-fr-gemini",
            "Français — FreeLLMAPI (voix posée)",
            "auto",
            "alloy",
            "Voix posée et claire, idéale pour un conte oral.",
        ),
        (
            "voice-preset-fr-azure",
            "Français — FreeLLMAPI (voix douce)",
            "auto",
            "shimmer",
            "Voix féminine douce et expressive.",
        ),
    ];
    for (id, name, model, voice, instructions) in voices {
        connection.execute(
            "INSERT OR IGNORE INTO voice_profiles (id, project_id, name, provider_id, model, voice, language, instructions, params_json, created_at, updated_at) VALUES (?1, NULL, ?2, 'freellmapi', ?3, ?4, 'fr', ?5, '{\"speed\":1.0,\"response_format\":\"mp3\"}', ?6, ?6)",
            params![id, name, model, voice, instructions, timestamp],
        )?;
    }

    connection.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('defaults_seeded_v1', '1', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![timestamp],
    )?;

    seed_platform_and_animation_defaults(connection, &timestamp)?;
    Ok(())
}

fn seed_default_account(connection: &rusqlite::Connection, timestamp: &str) -> ApiResult<()> {
    let has_account: Option<String> = connection
        .query_row("SELECT id FROM accounts LIMIT 1", [], |row| row.get(0))
        .optional()?;
    if has_account.is_some() {
        return Ok(());
    }
    let username = std::env::var("STORY_CREATOR_AUTH_USER")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_AUTH_USER.to_string());
    let password = std::env::var("STORY_CREATOR_AUTH_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_AUTH_PASSWORD.to_string());
    let salt =
        argon2::password_hash::SaltString::generate(&mut argon2::password_hash::rand_core::OsRng);
    let hash = argon2::Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| crate::error::ApiError::internal(format!("Hash du compte: {error}")))?
        .to_string();
    connection.execute(
        "INSERT OR IGNORE INTO accounts (id, username, password_hash, created_at, updated_at) VALUES ('account-default', ?1, ?2, ?3, ?3)",
        params![username, hash, timestamp],
    )?;
    Ok(())
}

fn seed_platform_and_animation_defaults(
    connection: &rusqlite::Connection,
    timestamp: &str,
) -> ApiResult<()> {
    let platforms = [
        (
            "platform-tiktok",
            r#"{"ui":{"top":120,"bottom":420,"left":60,"right":60},"subtitles":{"marginV":220},"cta":{"bottom":420}}"#,
            r##"{"title":"Conte vertical","description":"Un conte court à regarder en boucle.","hashtags":["#conte","#storytelling","#tiktok"]}"##,
        ),
        (
            "platform-youtube-shorts",
            r#"{"ui":{"top":140,"bottom":380,"left":60,"right":60},"subtitles":{"marginV":200},"cta":{"bottom":380}}"#,
            r##"{"title":"Conte en quelques secondes","description":"Un épisode de conte oral en format vertical.","hashtags":["#conte","#shorts","#youtubeshorts"]}"##,
        ),
        (
            "platform-instagram-reels",
            r#"{"ui":{"top":140,"bottom":400,"left":60,"right":60},"subtitles":{"marginV":220},"cta":{"bottom":400}}"#,
            r##"{"title":"Conte du jour","description":"Un conte à partager en Reels.","hashtags":["#conte","#reels","#instagram"]}"##,
        ),
        (
            "platform-facebook-reels",
            r#"{"ui":{"top":120,"bottom":420,"left":60,"right":60},"subtitles":{"marginV":220},"cta":{"bottom":420}}"#,
            r##"{"title":"Conte à découvrir","description":"Un conte oral en vidéo courte.","hashtags":["#conte","#reels","#facebook"]}"##,
        ),
    ];
    for (id, safe_zones, metadata) in platforms {
        connection.execute(
            "UPDATE platform_presets SET aspect_ratio = '9:16', width = 1080, height = 1920, fps = 30, min_duration_s = 30, max_duration_s = 90, safe_zones_json = ?1, metadata_json = ?2, video_codec = 'libx264', audio_codec = 'aac', audio_sample_rate = 48000, bitrate_kbps = 8000, faststart = 1, updated_at = ?3 WHERE id = ?4 AND is_builtin = 1",
            params![safe_zones, metadata, timestamp, id],
        )?;
    }

    let animations = [
        (
            "anim-cinematic",
            "Cinématique — zoom lent",
            "Zoom avant doux, transitions en fondu, titre + CTA sobres.",
            "zoom_in",
            "fade",
            "base",
            "title_cta",
        ),
        (
            "anim-documentary",
            "Documentaire — pan",
            "Panoramique latéral, transitions glissées, surlignage des sous-titres.",
            "pan_left",
            "slideleft",
            "highlight",
            "title",
        ),
        (
            "anim-dynamic",
            "Dynamique — parallaxe",
            "Mouvement de parallaxe simulé, transitions dissolve, sous-titres accentués.",
            "parallax",
            "dissolve",
            "bold",
            "cta",
        ),
        (
            "anim-kinetic",
            "Kinétique — sous-titres animés",
            "Zoom arrière et transitions circulaires, sous-titres kinétiques.",
            "zoom_out",
            "circleopen",
            "kinetic",
            "kinetic_overlay",
        ),
    ];
    for (id, name, description, motion, transition, subtitle, overlay) in animations {
        connection.execute(
            "INSERT OR IGNORE INTO animation_presets (id, name, description, motion_style, transition_style, subtitle_template, overlay_template, is_builtin, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8)",
            params![id, name, description, motion, transition, subtitle, overlay, timestamp],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    use rusqlite::Connection;

    #[test]
    fn seeds_default_account_hashed_and_idempotently() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        for (_, sql) in [
            (1, include_str!("../migrations/0001_init.sql")),
            (2, include_str!("../migrations/0002_phase2.sql")),
            (3, include_str!("../migrations/0003_phase3.sql")),
            (4, include_str!("../migrations/0004_phase4.sql")),
            (5, include_str!("../migrations/0005_phase5.sql")),
            (6, include_str!("../migrations/0006_phase6.sql")),
            (7, include_str!("../migrations/0007_phase7.sql")),
        ] {
            connection.execute_batch(sql).unwrap();
        }
        seed_defaults(&connection).unwrap();
        seed_defaults(&connection).unwrap();

        let count: i64 = connection
            .query_row("SELECT count(*) FROM accounts", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let (username, hash): (String, String) = connection
            .query_row("SELECT username, password_hash FROM accounts", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(username, "admin");
        assert!(hash.starts_with("$argon2id$"));
        assert_ne!(hash, "story-creator");
        let parsed = PasswordHash::new(&hash).unwrap();
        assert!(Argon2::default()
            .verify_password(b"story-creator", &parsed)
            .is_ok());

        let providers: i64 = connection
            .query_row("SELECT count(*) FROM provider_configs", [], |row| {
                row.get(0)
            })
            .unwrap();
        let styles: i64 = connection
            .query_row("SELECT count(*) FROM style_presets", [], |row| row.get(0))
            .unwrap();
        let platforms: i64 = connection
            .query_row("SELECT count(*) FROM platform_presets", [], |row| {
                row.get(0)
            })
            .unwrap();
        let voices: i64 = connection
            .query_row("SELECT count(*) FROM voice_profiles", [], |row| row.get(0))
            .unwrap();
        assert!(providers >= 3);
        assert!(
            connection
                .query_row(
                    "SELECT count(*) FROM provider_configs WHERE id = 'local-piper'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap()
                == 0
        );
        assert!(connection
            .query_row(
                "SELECT count(*) FROM provider_configs WHERE id = 'local-kokoro' AND kind = 'local-kokoro'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
            == 1);
        assert_eq!(styles, 5);
        assert_eq!(platforms, 4);
        assert!(voices >= 4);
        assert_eq!(voices, 4);
    }

    #[test]
    fn migrates_removed_piper_defaults_to_kokoro() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        for sql in [
            include_str!("../migrations/0001_init.sql"),
            include_str!("../migrations/0002_phase2.sql"),
            include_str!("../migrations/0003_phase3.sql"),
            include_str!("../migrations/0004_phase4.sql"),
            include_str!("../migrations/0005_phase5.sql"),
            include_str!("../migrations/0006_phase6.sql"),
            include_str!("../migrations/0007_phase7.sql"),
        ] {
            connection.execute_batch(sql).unwrap();
        }
        connection
            .execute(
                "INSERT INTO provider_configs (id, name, base_url, kind, models_json, capabilities_json, is_default, priority, enabled, created_at, updated_at) VALUES ('local-piper', 'TTS local (Piper)', 'local://piper', 'local-piper', '{}', '{}', 0, 0, 1, 't', 't')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO voice_profiles (id, project_id, name, provider_id, model, voice, language, params_json, created_at, updated_at) VALUES ('voice-preset-local-siwis', NULL, 'Piper', 'local-piper', 'piper', 'fr_FR-siwis-medium', 'fr', '{}', 't', 't')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO voice_profiles (id, project_id, name, provider_id, model, voice, language, params_json, created_at, updated_at) VALUES ('custom-local', NULL, 'Custom', 'local-piper', 'piper', 'fr_FR-siwis-medium', 'fr', '{}', 't', 't')",
                [],
            )
            .unwrap();

        seed_defaults(&connection).unwrap();

        let old_provider: i64 = connection
            .query_row(
                "SELECT count(*) FROM provider_configs WHERE id = 'local-piper'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(old_provider, 0);
        let custom: (String, String, String) = connection
            .query_row(
                "SELECT provider_id, model, voice FROM voice_profiles WHERE id = 'custom-local'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            custom,
            (
                "local-kokoro".to_string(),
                "kokoro-82m".to_string(),
                "ff_siwis".to_string()
            )
        );
        let seeded_kokoro: i64 = connection
            .query_row(
                "SELECT count(*) FROM voice_profiles WHERE id = 'voice-preset-local-kokoro'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(seeded_kokoro, 1);
    }
}
