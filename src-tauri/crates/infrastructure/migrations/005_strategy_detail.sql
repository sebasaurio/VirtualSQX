-- Migración 005: detalle de la estrategia extraído del `.sqx`:
-- indicadores de entrada/salida, firma de bloques, gestión de dinero,
-- SL/PT globales, motor y nombre legible del instrumento.

ALTER TABLE strategies ADD COLUMN instrument_name TEXT;
ALTER TABLE strategies ADD COLUMN instrument_base TEXT;
ALTER TABLE strategies ADD COLUMN engine TEXT;
ALTER TABLE strategies ADD COLUMN entry_indicators TEXT;
ALTER TABLE strategies ADD COLUMN exit_indicators TEXT;
ALTER TABLE strategies ADD COLUMN money_management TEXT;
ALTER TABLE strategies ADD COLUMN lot_size REAL;
ALTER TABLE strategies ADD COLUMN global_sl REAL;
ALTER TABLE strategies ADD COLUMN global_pt REAL;
ALTER TABLE strategies ADD COLUMN logic_blocks TEXT;