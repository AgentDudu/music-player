-- Initial schema. Migrations are append-only once merged (AGENTS.md).
-- JSON columns avoid join-heavy normalization for data always read whole.

CREATE TABLE tracks (
    id            INTEGER PRIMARY KEY,
    path          TEXT    NOT NULL UNIQUE,
    title         TEXT,
    album         TEXT,
    artists       TEXT    NOT NULL DEFAULT '[]',  -- JSON array of strings
    album_artist  TEXT,
    genres        TEXT    NOT NULL DEFAULT '[]',  -- JSON array of strings
    duration_ms   INTEGER,
    track_number  INTEGER,
    disc_number   INTEGER,
    year          INTEGER
);

CREATE INDEX idx_tracks_album ON tracks(album);

CREATE TABLE playlists (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    track_ids   TEXT    NOT NULL DEFAULT '[]',  -- JSON array of track ids, order = play order
    import_path TEXT    UNIQUE
);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);