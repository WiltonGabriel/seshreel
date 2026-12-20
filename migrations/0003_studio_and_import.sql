-- Studio presets, Short/Long classification, user context, and per-app overrides
ALTER TABLE episodes ADD COLUMN user_context TEXT;
ALTER TABLE episodes ADD COLUMN is_short INTEGER NOT NULL DEFAULT 0;
ALTER TABLE episodes ADD COLUMN thumbnail_headline TEXT;
ALTER TABLE episodes ADD COLUMN edit_plan_json TEXT;

ALTER TABLE games ADD COLUMN editing_preset_override TEXT;
ALTER TABLE games ADD COLUMN thumbnail_style_override TEXT;
ALTER TABLE games ADD COLUMN youtube_privacy_override TEXT;
