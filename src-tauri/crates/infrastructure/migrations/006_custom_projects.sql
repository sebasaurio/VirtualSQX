-- 006_custom_projects.sql
-- Proyectos personalizados (.cfx) de StrategyQuant X: carpetas fuente,
-- proyectos, tareas, databanks, versiones (snapshots) e historial.

CREATE TABLE IF NOT EXISTS custom_project_folders (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    path          TEXT NOT NULL UNIQUE,
    name          TEXT NOT NULL,
    recursive     INTEGER NOT NULL DEFAULT 0,
    enabled       INTEGER NOT NULL DEFAULT 1,
    last_scan_at  INTEGER
);

CREATE TABLE IF NOT EXISTS custom_projects (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    folder_id         INTEGER NOT NULL REFERENCES custom_project_folders(id) ON DELETE CASCADE,
    file_path         TEXT NOT NULL UNIQUE,
    file_name         TEXT NOT NULL,
    display_name      TEXT NOT NULL,
    sqx_version       TEXT,
    task_count        INTEGER NOT NULL DEFAULT 0,
    active_task_count INTEGER NOT NULL DEFAULT 0,
    file_hash         TEXT,
    file_size         INTEGER,
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL,
    last_seen_at      INTEGER NOT NULL,
    notes             TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_custom_projects_folder
    ON custom_projects (folder_id);

CREATE TABLE IF NOT EXISTS custom_project_tasks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id    INTEGER NOT NULL REFERENCES custom_projects(id) ON DELETE CASCADE,
    position      INTEGER NOT NULL,
    task_type     TEXT NOT NULL,
    name          TEXT NOT NULL,
    title         TEXT,
    active        INTEGER NOT NULL DEFAULT 0,
    sample_name   TEXT,
    task_xml_file TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_project_tasks_project
    ON custom_project_tasks (project_id);

CREATE TABLE IF NOT EXISTS custom_project_databanks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id  INTEGER NOT NULL REFERENCES custom_projects(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    name        TEXT NOT NULL,
    view        TEXT,
    sync_type   TEXT
);

CREATE INDEX IF NOT EXISTS idx_custom_project_databanks_project
    ON custom_project_databanks (project_id);

CREATE TABLE IF NOT EXISTS custom_project_versions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id  INTEGER NOT NULL REFERENCES custom_projects(id) ON DELETE CASCADE,
    version_no  INTEGER NOT NULL,
    file_hash   TEXT NOT NULL,
    size_bytes  INTEGER NOT NULL,
    source      TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    data        BLOB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_project_versions_project
    ON custom_project_versions (project_id);

CREATE TABLE IF NOT EXISTS custom_project_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id  INTEGER NOT NULL REFERENCES custom_projects(id) ON DELETE CASCADE,
    action      TEXT NOT NULL,
    detail      TEXT,
    created_at  INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_custom_project_history_project
    ON custom_project_history (project_id);
