-- Phase 4: media library favorites, image review and soundtrack settings.

ALTER TABLE assets ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0;
ALTER TABLE storyboard_shots ADD COLUMN review_status TEXT NOT NULL DEFAULT 'pending';
ALTER TABLE storyboard_shots ADD COLUMN review_flags_json TEXT NOT NULL DEFAULT '[]';

CREATE TABLE soundtracks (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    episode_id TEXT NOT NULL UNIQUE REFERENCES episodes(id) ON DELETE CASCADE,
    mode TEXT NOT NULL DEFAULT 'none' CHECK (mode IN ('none', 'synth', 'music')),
    asset_id TEXT REFERENCES assets(id) ON DELETE SET NULL,
    loop_music INTEGER NOT NULL DEFAULT 1,
    ducking INTEGER NOT NULL DEFAULT 1,
    voice_volume_db REAL NOT NULL DEFAULT 0.0,
    music_volume_db REAL NOT NULL DEFAULT -14.0,
    fade_in_ms INTEGER NOT NULL DEFAULT 1000,
    fade_out_ms INTEGER NOT NULL DEFAULT 1500,
    synth_frequency_hz INTEGER NOT NULL DEFAULT 55,
    synth_noise_level REAL NOT NULL DEFAULT 0.08,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_soundtracks_project ON soundtracks(project_id);
