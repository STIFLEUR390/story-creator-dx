-- Phase 6: project archive flag, dashboard overview and desktop UX.

ALTER TABLE projects ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0;
CREATE INDEX idx_projects_archived ON projects(is_archived);
