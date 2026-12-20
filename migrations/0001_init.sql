-- SeshReel initial SQLite schema

CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    applied_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key         TEXT PRIMARY KEY,
    value_json  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS secrets (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS oauth_credentials (
    provider        TEXT PRIMARY KEY,
    client_id       TEXT NOT NULL,
    client_secret   TEXT NOT NULL,
    access_token    TEXT,
    refresh_token   TEXT,
    expires_at      TEXT,
    account_email   TEXT,
    channel_title   TEXT,
    updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS games (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    name                 TEXT NOT NULL UNIQUE,
    slug                 TEXT NOT NULL UNIQUE,
    executables_json     TEXT NOT NULL DEFAULT '[]',
    match_cmdline        INTEGER NOT NULL DEFAULT 1,
    enabled              INTEGER NOT NULL DEFAULT 1,
    destination_override TEXT CHECK (destination_override IN ('youtube', 'local')),
    youtube_playlist_id  TEXT,
    next_episode_number  INTEGER NOT NULL DEFAULT 1,
    custom_ai_prompt     TEXT,
    local_folder_name    TEXT,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id                  TEXT PRIMARY KEY,
    game_id             INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    trigger_mode        TEXT NOT NULL CHECK (trigger_mode IN ('watcher', 'cli_wrapper', 'manual')),
    state               TEXT NOT NULL CHECK (state IN ('recording', 'processing', 'done', 'discarded', 'failed')),
    obs_launched_by_us  INTEGER NOT NULL DEFAULT 0,
    started_at          TEXT NOT NULL,
    ended_at            TEXT,
    total_duration_secs INTEGER NOT NULL DEFAULT 0,
    error_module        TEXT,
    error_code          TEXT,
    error_message       TEXT,
    error_action        TEXT,
    created_at          TEXT NOT NULL,
    updated_at          TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS segments (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    segment_index   INTEGER NOT NULL,
    file_path       TEXT NOT NULL,
    duration_secs   REAL,
    size_bytes      INTEGER,
    status          TEXT NOT NULL CHECK (status IN ('recording', 'recorded', 'merged', 'discarded', 'missing')),
    started_at      TEXT NOT NULL,
    ended_at        TEXT,
    UNIQUE(session_id, segment_index)
);

CREATE TABLE IF NOT EXISTS episodes (
    id                       TEXT PRIMARY KEY,
    session_id               TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    game_id                  INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    episode_number           INTEGER NOT NULL,
    state                    TEXT NOT NULL CHECK (state IN ('recording', 'processing', 'uploading', 'done', 'failed')),
    substate                 TEXT,
    source_file_path         TEXT NOT NULL,
    final_file_path          TEXT,
    duration_secs            INTEGER NOT NULL DEFAULT 0,
    file_size_bytes          INTEGER NOT NULL DEFAULT 0,
    frames_dir               TEXT,
    frames_manifest_json     TEXT,
    ai_provider_used         TEXT,
    title                    TEXT,
    description              TEXT,
    chapters_json            TEXT,
    tags_json                TEXT,
    memory_summary           TEXT,
    thumbnail_frame_index    INTEGER,
    thumbnail_path           TEXT,
    destination              TEXT NOT NULL CHECK (destination IN ('youtube', 'local')),
    youtube_video_id         TEXT,
    youtube_playlist_item_id TEXT,
    youtube_upload_uri       TEXT,
    youtube_bytes_uploaded   INTEGER NOT NULL DEFAULT 0,
    local_file_deleted       INTEGER NOT NULL DEFAULT 0,
    retry_count              INTEGER NOT NULL DEFAULT 0,
    error_module             TEXT,
    error_code               TEXT,
    error_message            TEXT,
    error_action             TEXT,
    recorded_at              TEXT NOT NULL,
    completed_at             TEXT,
    created_at               TEXT NOT NULL,
    updated_at               TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_episodes_memory
    ON episodes (game_id, state, episode_number DESC);
CREATE INDEX IF NOT EXISTS idx_episodes_queue
    ON episodes (state, created_at ASC);

CREATE TABLE IF NOT EXISTS youtube_quota_ledger (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    quota_date  TEXT NOT NULL,
    episode_id  TEXT REFERENCES episodes(id) ON DELETE SET NULL,
    operation   TEXT NOT NULL,
    units       INTEGER NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_quota_date ON youtube_quota_ledger (quota_date);

CREATE TABLE IF NOT EXISTS event_logs (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp        TEXT NOT NULL,
    level            TEXT NOT NULL CHECK (level IN ('trace', 'debug', 'info', 'warn', 'error')),
    module           TEXT NOT NULL,
    message          TEXT NOT NULL,
    error_code       TEXT,
    suggested_action TEXT,
    session_id       TEXT,
    episode_id       TEXT,
    fields_json      TEXT
);

CREATE INDEX IF NOT EXISTS idx_logs_ts ON event_logs (timestamp DESC);
CREATE INDEX IF NOT EXISTS idx_logs_filter ON event_logs (level, module, timestamp DESC);
