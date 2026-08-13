-- Migración 004: instrumento y broker por estrategia (desde el `.sqx`).
ALTER TABLE strategies ADD COLUMN instrument TEXT;
ALTER TABLE strategies ADD COLUMN broker TEXT;