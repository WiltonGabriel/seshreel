-- Add app_kind ('game' | 'app') to games and per-upload processing_options_json to episodes.
ALTER TABLE games ADD COLUMN app_kind TEXT NOT NULL DEFAULT 'game';
ALTER TABLE episodes ADD COLUMN processing_options_json TEXT;
