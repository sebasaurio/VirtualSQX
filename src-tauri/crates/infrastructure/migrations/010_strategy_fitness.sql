-- 009_strategy_fitness.sql
-- Fitness que SQX reportó al generar la estrategia (del settings.xml del .sqx).

ALTER TABLE strategies ADD COLUMN fitness_is REAL;
ALTER TABLE strategies ADD COLUMN fitness_fs REAL;
ALTER TABLE strategies ADD COLUMN fitness_oos REAL;