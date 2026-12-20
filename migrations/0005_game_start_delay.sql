-- Add optional per-game/app recording start delay (seconds) to skip login/loading screens.
ALTER TABLE games ADD COLUMN start_delay_secs_override INTEGER;
