-- When the user took a finished agent off its chat's agent list. It stays off after a
-- restart until a turn of it starts later; null for an agent never put away.
ALTER TABLE threads ADD COLUMN cleared_at INTEGER CHECK (cleared_at IS NULL OR cleared_at >= 0);
