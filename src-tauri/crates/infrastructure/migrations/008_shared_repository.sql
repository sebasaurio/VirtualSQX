CREATE TABLE IF NOT EXISTS shared_repository_config (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    hub_url     TEXT NOT NULL DEFAULT ''
);

INSERT OR IGNORE INTO shared_repository_config (id, hub_url)
VALUES (1, '');
