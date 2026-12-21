-- Phase 5: platform encoding presets, subtitle styles, animation presets and render settings.

ALTER TABLE platform_presets ADD COLUMN video_codec TEXT NOT NULL DEFAULT 'libx264';
ALTER TABLE platform_presets ADD COLUMN audio_codec TEXT NOT NULL DEFAULT 'aac';
ALTER TABLE platform_presets ADD COLUMN audio_sample_rate INTEGER NOT NULL DEFAULT 48000;
ALTER TABLE platform_presets ADD COLUMN bitrate_kbps INTEGER NOT NULL DEFAULT 8000;
ALTER TABLE platform_presets ADD COLUMN faststart INTEGER NOT NULL DEFAULT 1;

CREATE TABLE subtitle_styles (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL UNIQUE REFERENCES projects(id) ON DELETE CASCADE,
    font_name TEXT NOT NULL DEFAULT 'DejaVu Sans',
    font_size INTEGER NOT NULL DEFAULT 64,
    outline INTEGER NOT NULL DEFAULT 4,
    margin_v INTEGER NOT NULL DEFAULT 180,
    bold INTEGER NOT NULL DEFAULT 1,
    primary_color TEXT NOT NULL DEFAULT '&H00FFFFFF',
    outline_color TEXT NOT NULL DEFAULT '&H00101010',
    alignment INTEGER NOT NULL DEFAULT 2,
    max_chars INTEGER NOT NULL DEFAULT 42,
    max_lines INTEGER NOT NULL DEFAULT 2,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE animation_presets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    motion_style TEXT NOT NULL DEFAULT 'zoom_in',
    transition_style TEXT NOT NULL DEFAULT 'fade',
    subtitle_template TEXT NOT NULL DEFAULT 'base',
    overlay_template TEXT NOT NULL DEFAULT 'none',
    is_builtin INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

ALTER TABLE projects ADD COLUMN animation_preset_id TEXT REFERENCES animation_presets(id) ON DELETE SET NULL;
ALTER TABLE scenes ADD COLUMN motion_style TEXT NOT NULL DEFAULT 'auto';
ALTER TABLE scenes ADD COLUMN transition_style TEXT NOT NULL DEFAULT 'auto';

CREATE INDEX idx_subtitle_styles_project ON subtitle_styles(project_id);
