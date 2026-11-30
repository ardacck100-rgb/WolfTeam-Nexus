-- WolfTeam Nexus initial schema.
-- Timestamps are stored as RFC 3339 UTC strings (sortable, human readable).

CREATE TABLE IF NOT EXISTS matches (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    played_at     TEXT    NOT NULL,
    kills         INTEGER NOT NULL CHECK (kills >= 0),
    deaths        INTEGER NOT NULL CHECK (deaths >= 0),
    assists       INTEGER NOT NULL CHECK (assists >= 0),
    headshots     INTEGER NOT NULL CHECK (headshots >= 0),
    duration_secs INTEGER NOT NULL CHECK (duration_secs >= 0),
    outcome       TEXT    NOT NULL CHECK (outcome IN ('win', 'lose', 'draw')),
    weapon        TEXT    NOT NULL DEFAULT '',
    map           TEXT    NOT NULL DEFAULT '',
    mode          TEXT    NOT NULL DEFAULT '',
    notes         TEXT    NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_matches_played_at ON matches (played_at);

CREATE TABLE IF NOT EXISTS aim_sessions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    played_at       TEXT    NOT NULL,
    mode            TEXT    NOT NULL,
    score           INTEGER NOT NULL,
    hits            INTEGER NOT NULL,
    misses          INTEGER NOT NULL,
    accuracy        REAL    NOT NULL,
    avg_reaction_ms REAL    NOT NULL,
    best_combo      INTEGER NOT NULL,
    duration_secs   REAL    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_aim_mode_played ON aim_sessions (mode, played_at);

CREATE TABLE IF NOT EXISTS goals (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    kind       TEXT NOT NULL,
    target     REAL NOT NULL CHECK (target > 0),
    created_at TEXT NOT NULL,
    UNIQUE (kind, target)
);

CREATE TABLE IF NOT EXISTS favorites (
    kind    TEXT NOT NULL,
    item_id TEXT NOT NULL,
    PRIMARY KEY (kind, item_id)
);

CREATE TABLE IF NOT EXISTS profile (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    nickname        TEXT NOT NULL DEFAULT '',
    server          TEXT NOT NULL DEFAULT '',
    favorite_weapon TEXT NOT NULL DEFAULT '',
    favorite_wolf   TEXT NOT NULL DEFAULT '',
    bio             TEXT NOT NULL DEFAULT '',
    avatar_path     TEXT NOT NULL DEFAULT '',
    cover_path      TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS guides (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    kind       TEXT    NOT NULL,
    title      TEXT    NOT NULL,
    body       TEXT    NOT NULL,
    link       TEXT,
    saved      INTEGER NOT NULL DEFAULT 0,
    created_at TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS news_cache (
    guid         TEXT PRIMARY KEY,
    title        TEXT NOT NULL,
    link         TEXT NOT NULL,
    summary      TEXT NOT NULL DEFAULT '',
    source       TEXT NOT NULL,
    published_at TEXT,
    fetched_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_news_published ON news_cache (published_at);
