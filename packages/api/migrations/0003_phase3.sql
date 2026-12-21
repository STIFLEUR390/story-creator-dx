-- Phase 3: project bible fields and storyboard shots.

ALTER TABLE projects ADD COLUMN tone TEXT;
ALTER TABLE projects ADD COLUMN era TEXT;
ALTER TABLE projects ADD COLUMN palette TEXT;

CREATE TABLE storyboard_shots (
    id TEXT PRIMARY KEY,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    scene_id TEXT REFERENCES scenes(id) ON DELETE SET NULL,
    position INTEGER NOT NULL,
    start_ms INTEGER NOT NULL DEFAULT 0,
    end_ms INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    description TEXT NOT NULL DEFAULT '',
    prompt TEXT NOT NULL,
    prompt_hash TEXT NOT NULL,
    image_asset_id TEXT REFERENCES assets(id) ON DELETE SET NULL,
    image_generated_prompt_hash TEXT,
    crop_focus_x REAL NOT NULL DEFAULT 0.5,
    crop_focus_y REAL NOT NULL DEFAULT 0.5,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_storyboard_shots_episode ON storyboard_shots(episode_id);
CREATE INDEX idx_storyboard_shots_scene ON storyboard_shots(scene_id);
