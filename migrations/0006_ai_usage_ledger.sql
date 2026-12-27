-- SeshReel AI usage and token quota ledger

CREATE TABLE IF NOT EXISTS ai_usage_ledger (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    usage_date     TEXT NOT NULL,
    provider       TEXT NOT NULL,
    model          TEXT NOT NULL,
    operation      TEXT NOT NULL,
    episode_id     TEXT REFERENCES episodes(id) ON DELETE SET NULL,
    input_tokens   INTEGER NOT NULL DEFAULT 0,
    output_tokens  INTEGER NOT NULL DEFAULT 0,
    total_tokens   INTEGER NOT NULL DEFAULT 0,
    is_estimated   INTEGER NOT NULL DEFAULT 0,
    status         TEXT NOT NULL DEFAULT 'ok',
    error_code     TEXT,
    error_message  TEXT,
    created_at     TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ai_usage_date ON ai_usage_ledger (usage_date);
