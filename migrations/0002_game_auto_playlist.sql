-- Per-game optional YouTube private playlist (enabled by default)
ALTER TABLE games ADD COLUMN auto_playlist INTEGER NOT NULL DEFAULT 1;
