-- 007_custom_project_tags.sql
-- Favoritos y tags para proyectos personalizados.

ALTER TABLE custom_projects ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS custom_project_tags (
    custom_project_id INTEGER NOT NULL REFERENCES custom_projects(id) ON DELETE CASCADE,
    tag_id            INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (custom_project_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_custom_project_tags_tag
    ON custom_project_tags (tag_id);