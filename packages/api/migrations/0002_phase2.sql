-- Phase 2: provider priorities, project provider selection and locations.

ALTER TABLE projects ADD COLUMN provider_id TEXT REFERENCES provider_configs(id) ON DELETE SET NULL;
ALTER TABLE provider_configs ADD COLUMN priority INTEGER NOT NULL DEFAULT 100;
ALTER TABLE provider_configs ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1;

CREATE TABLE locations (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT,
    visual_markers TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_locations_project ON locations(project_id);
CREATE INDEX idx_provider_configs_priority ON provider_configs(priority);
