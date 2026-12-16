-- 008_backtest_results.sql
-- Resultados de backtest importados desde reportes HTML de MetaTrader (MT4/MT5),
-- marcas bueno/malo por métrica, objetivos del usuario y tags por reporte.

CREATE TABLE IF NOT EXISTS backtest_results (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    strategy_id       INTEGER REFERENCES strategies(id) ON DELETE SET NULL,
    custom_project_id INTEGER REFERENCES custom_projects(id) ON DELETE SET NULL,
    source            TEXT NOT NULL DEFAULT 'UNKNOWN',
    symbol            TEXT,
    timeframe         TEXT,
    model             TEXT,
    test_from         TEXT,
    test_to           TEXT,
    deposit           REAL,
    metrics           TEXT NOT NULL DEFAULT '[]',
    raw_labels        TEXT NOT NULL DEFAULT '[]',
    file_path         TEXT NOT NULL UNIQUE,
    file_name         TEXT NOT NULL,
    file_hash         TEXT,
    verdict           TEXT NOT NULL DEFAULT 'PENDING',
    notes             TEXT NOT NULL DEFAULT '',
    imported_at       INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_backtest_results_strategy
    ON backtest_results (strategy_id);
CREATE INDEX IF NOT EXISTS idx_backtest_results_project
    ON backtest_results (custom_project_id);
CREATE INDEX IF NOT EXISTS idx_backtest_results_imported
    ON backtest_results (imported_at DESC);

CREATE TABLE IF NOT EXISTS backtest_result_marks (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    result_id  INTEGER NOT NULL REFERENCES backtest_results(id) ON DELETE CASCADE,
    metric_key TEXT NOT NULL,
    is_good    INTEGER NOT NULL,
    note       TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE (result_id, metric_key)
);

CREATE INDEX IF NOT EXISTS idx_backtest_result_marks_result
    ON backtest_result_marks (result_id);

CREATE TABLE IF NOT EXISTS backtest_result_tags (
    backtest_result_id INTEGER NOT NULL REFERENCES backtest_results(id) ON DELETE CASCADE,
    tag_id             INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (backtest_result_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_backtest_result_tags_tag
    ON backtest_result_tags (tag_id);

CREATE TABLE IF NOT EXISTS backtest_targets (
    metric_key TEXT PRIMARY KEY,
    operator   TEXT NOT NULL,
    value      REAL NOT NULL
);