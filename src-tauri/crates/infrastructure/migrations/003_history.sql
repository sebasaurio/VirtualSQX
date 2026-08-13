-- Migración 003: historial por estrategia (auditoría de cambios).
-- Registra qué le ha pasado a cada estrategia: tags, carpetas, colecciones,
-- estado, notas, aperturas, etc.

CREATE TABLE IF NOT EXISTS strategy_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    strategy_id INTEGER NOT NULL REFERENCES strategies(id) ON DELETE CASCADE,
    action      TEXT NOT NULL,
    detail      TEXT,
    created_at  INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_strategy_history_strategy
    ON strategy_history(strategy_id, created_at DESC);