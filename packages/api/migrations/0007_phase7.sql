-- Phase 7: pronunciation lexicon per project and offline TTS metadata.

CREATE TABLE pronunciation_rules (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    source TEXT NOT NULL,
    replacement TEXT NOT NULL,
    mode TEXT NOT NULL DEFAULT 'orthographic' CHECK (mode IN ('orthographic', 'ipa')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (project_id, source)
);

CREATE INDEX idx_pronunciation_rules_project ON pronunciation_rules(project_id);
