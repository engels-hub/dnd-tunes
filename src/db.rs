use rusqlite::Connection;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("DND_TUNES_HOME") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share"));
    base.join("dnd-tunes")
}

pub fn config_dir() -> PathBuf {
    if let Ok(p) = std::env::var("DND_TUNES_HOME") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("dnd-tunes")
}

pub fn open() -> Result<Connection, String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let conn = Connection::open(dir.join("library.db")).map_err(|e| e.to_string())?;
    // Small memory footprint; WAL lets the MCP process and the web UI share the file.
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;
         PRAGMA cache_size=-2000; PRAGMA temp_store=FILE; PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS tracks(
            uri TEXT PRIMARY KEY, name TEXT NOT NULL, artist TEXT NOT NULL DEFAULT '',
            album TEXT NOT NULL DEFAULT '', duration_ms INTEGER NOT NULL DEFAULT 0,
            isrc TEXT, image TEXT               -- image: album art URL, '' = looked up, none found
         ) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS track_tags(
            uri TEXT NOT NULL REFERENCES tracks(uri) ON DELETE CASCADE,
            tag TEXT NOT NULL,
            status INTEGER NOT NULL DEFAULT 0,   -- 0 proposed, 1 approved
            source TEXT NOT NULL DEFAULT 'claude', -- claude | user | features | audio | cluster
            PRIMARY KEY(uri, tag)
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS idx_tag ON track_tags(tag, status);
         CREATE TABLE IF NOT EXISTS scenes(
            id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE,
            description TEXT NOT NULL DEFAULT '',
            spotify_id TEXT                      -- NULL = draft, set = live on Spotify
         );
         CREATE TABLE IF NOT EXISTS scene_tracks(
            scene_id INTEGER NOT NULL REFERENCES scenes(id) ON DELETE CASCADE,
            uri TEXT NOT NULL REFERENCES tracks(uri) ON DELETE CASCADE,
            pos INTEGER NOT NULL,
            PRIMARY KEY(scene_id, uri)
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS idx_st_uri ON scene_tracks(uri);
         -- Layer 1: ReccoBeats audio features (found=0 means looked up, not known there)
         CREATE TABLE IF NOT EXISTS features(
            uri TEXT PRIMARY KEY REFERENCES tracks(uri) ON DELETE CASCADE,
            found INTEGER NOT NULL, energy REAL, valence REAL, danceability REAL, acousticness REAL,
            instrumentalness REAL, speechiness REAL, tempo REAL, loudness REAL
         ) WITHOUT ROWID;
         -- Layer 2: local Essentia analysis of a 30 s preview (ok=0 means failed / no preview)
         CREATE TABLE IF NOT EXISTS audio(
            uri TEXT PRIMARY KEY REFERENCES tracks(uri) ON DELETE CASCADE,
            ok INTEGER NOT NULL, emb BLOB, instrumental REAL, aggressive REAL, relaxed REAL,
            moodtheme TEXT, error TEXT
         ) WITHOUT ROWID;
         -- Layer 3: latest clustering run
         CREATE TABLE IF NOT EXISTS clusters(id INTEGER PRIMARY KEY, label TEXT NOT NULL DEFAULT '', space TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS track_cluster(
            uri TEXT PRIMARY KEY REFERENCES tracks(uri) ON DELETE CASCADE,
            cluster INTEGER NOT NULL REFERENCES clusters(id) ON DELETE CASCADE, dist REAL NOT NULL
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS idx_tc ON track_cluster(cluster);
         -- What the user set by hand. A row here also locks the track: no proposals, no removals.
         CREATE TABLE IF NOT EXISTS edits(
            uri TEXT PRIMARY KEY REFERENCES tracks(uri) ON DELETE CASCADE,
            energy REAL, valence REAL, tempo REAL    -- NULL = use the looked-up value
         ) WITHOUT ROWID;
         PRAGMA user_version=4;",
    )
    .map_err(|e| e.to_string())?;
    // v1 -> v2: album art column (no-op error if it already exists)
    let _ = conn.execute("ALTER TABLE tracks ADD COLUMN image TEXT", []);
    // v2 -> v3: scene groups ('' = ungrouped) and the order of scenes inside a group
    let _ = conn.execute("ALTER TABLE scenes ADD COLUMN grp TEXT NOT NULL DEFAULT ''", []);
    let _ = conn.execute("ALTER TABLE scenes ADD COLUMN pos INTEGER NOT NULL DEFAULT 0", []);
    Ok(conn)
}
