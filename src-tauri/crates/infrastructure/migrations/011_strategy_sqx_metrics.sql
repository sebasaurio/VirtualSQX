-- 010_strategy_sqx_metrics.sql
-- Métricas que SQX guardó en el `.sqx` (blob SQStats del settings.xml), en JSON.

ALTER TABLE strategies ADD COLUMN sqx_metrics TEXT NOT NULL DEFAULT '[]';