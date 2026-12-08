//! Database access: pool creation, migrations, and the track/playlist queries.
//! This is the only module in the crate that speaks SQL.

use std::str::FromStr;

use sqlx::Row;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};

use crate::error::Result;
use crate::models::{Playlist, Track};

/// Open (creating if needed) the database at `url` and run pending migrations.
pub async fn open_and_migrate(url: &str) -> Result<SqlitePool> {
    // create_if_missing: a first run on a machine has no database file yet.
    let options = sqlx::sqlite::SqliteConnectOptions::from_str(url)?
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    tracing::info!("database ready at {url}");
    Ok(pool)
}

/// Insert or update a track keyed by path. Returns the row id.
pub async fn upsert_track(pool: &SqlitePool, track: &Track) -> Result<i64> {
    let artists = serde_json::to_string(&track.artists)?;
    let genres = serde_json::to_string(&track.genres)?;
    sqlx::query(
        "INSERT INTO tracks (path, title, album, artists, album_artist, genres,
                             duration_ms, track_number, disc_number, year,
                             file_size, mtime, is_compilation)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(path) DO UPDATE SET
             title = excluded.title, album = excluded.album, artists = excluded.artists,
             album_artist = excluded.album_artist, genres = excluded.genres,
             duration_ms = excluded.duration_ms, track_number = excluded.track_number,
             disc_number = excluded.disc_number, year = excluded.year,
             file_size = excluded.file_size, mtime = excluded.mtime,
             is_compilation = excluded.is_compilation",
    )
    .bind(&track.path)
    .bind(&track.title)
    .bind(&track.album)
    .bind(artists)
    .bind(&track.album_artist)
    .bind(genres)
    .bind(track.duration_ms)
    .bind(track.track_number)
    .bind(track.disc_number)
    .bind(track.year)
    .bind(track.file_size)
    .bind(track.mtime)
    .bind(track.is_compilation)
    .execute(pool)
    .await?;
    let id: i64 = sqlx::query("SELECT id FROM tracks WHERE path = ?")
        .bind(&track.path)
        .fetch_one(pool)
        .await?
        .get("id");
    Ok(id)
}

/// Fetch one track by its unique path.
pub async fn track_by_path(pool: &SqlitePool, path: &str) -> Result<Option<Track>> {
    let row = sqlx::query("SELECT * FROM tracks WHERE path = ?")
        .bind(path)
        .fetch_optional(pool)
        .await?;
    row.map(|r| Ok(track_from_row(&r))).transpose()
}

fn track_from_row(row: &sqlx::sqlite::SqliteRow) -> Track {
    let is_compilation: bool = row.get("is_compilation");
    Track {
        id: row.get("id"),
        path: row.get("path"),
        title: row.get("title"),
        album: row.get("album"),
        // NOT NULL columns with a '[]' default: unparseable content degrades to empty.
        artists: serde_json::from_str(&row.get::<String, _>("artists")).unwrap_or_default(),
        album_artist: row.get("album_artist"),
        genres: serde_json::from_str(&row.get::<String, _>("genres")).unwrap_or_default(),
        duration_ms: row.get("duration_ms"),
        track_number: row.get("track_number"),
        disc_number: row.get("disc_number"),
        year: row.get("year"),
        file_size: row.get("file_size"),
        mtime: row.get("mtime"),
        is_compilation,
    }
}

/// Every stored track path — the rescan's baseline for removal detection.
pub async fn all_track_paths(pool: &SqlitePool) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar::<_, String>("SELECT path FROM tracks ORDER BY id")
        .fetch_all(pool)
        .await?)
}

/// Remove a track by path; used when a rescan finds the file is gone.
pub async fn delete_track(pool: &SqlitePool, path: &str) -> Result<()> {
    sqlx::query("DELETE FROM tracks WHERE path = ?")
        .bind(path)
        .execute(pool)
        .await?;
    Ok(())
}

/// Insert or update a playlist. Re-importing the same .m3u (same `import_path`)
/// updates the existing row; hand-made playlists have no import_path and simply
/// insert, so duplicate names are possible there by design.
pub async fn upsert_playlist(pool: &SqlitePool, playlist: &Playlist) -> Result<i64> {
    let track_ids = serde_json::to_string(&playlist.track_ids)?;
    sqlx::query(
        "INSERT INTO playlists (name, track_ids, import_path) VALUES (?, ?, ?)
         ON CONFLICT(import_path) DO UPDATE SET
             name = excluded.name, track_ids = excluded.track_ids",
    )
    .bind(&playlist.name)
    .bind(track_ids)
    .bind(&playlist.import_path)
    .execute(pool)
    .await?;
    let id: i64 = sqlx::query(
        "SELECT id FROM playlists WHERE import_path = ? OR name = ? ORDER BY id LIMIT 1",
    )
    .bind(&playlist.import_path)
    .bind(&playlist.name)
    .fetch_one(pool)
    .await?
    .get("id");
    Ok(id)
}
