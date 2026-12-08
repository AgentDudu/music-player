//! Stage 1 exit criterion: a schema test round-trips a `Track` with missing
//! tags. In-memory SQLite; nothing touches a real library.

use music_core::db;
use music_core::models::{Playlist, Track};
use sqlx::Row;

async fn test_pool() -> sqlx::SqlitePool {
    db::open_and_migrate("sqlite::memory:")
        .await
        .expect("migrations run on a fresh in-memory database")
}

#[tokio::test]
async fn bare_track_round_trips() {
    let pool = test_pool().await;
    let track = Track::bare(r"/music/invented/artist/album/01 invented.mp3");

    let id = db::upsert_track(&pool, &track).await.expect("insert");
    let loaded = db::track_by_path(&pool, &track.path)
        .await
        .expect("select")
        .expect("row exists");

    assert_eq!(loaded.id, id);
    assert_eq!(loaded.path, track.path);
    // Missing tags stay missing — no invented defaults at the schema layer.
    assert_eq!(loaded.title, None);
    assert_eq!(loaded.album, None);
    assert!(loaded.artists.is_empty());
    assert!(loaded.genres.is_empty());
    assert_eq!(loaded.album_artist, None);
    assert_eq!(loaded.duration_ms, None);
}

#[tokio::test]
async fn tagged_track_round_trips_json_columns() {
    let pool = test_pool().await;
    let mut track = Track::bare(r"/music/invented/artist/album/02 invented.mp3");
    track.title = Some("Invented".into());
    track.album = Some("Imaginary Ideas".into());
    track.artists = vec!["Nobody".into(), "The Somebodyts".into()];
    track.album_artist = Some("Various Inventors".into());
    track.genres = vec!["Electronic".into()];
    track.duration_ms = Some(213_000);
    track.track_number = Some(2);
    track.disc_number = Some(1);
    track.year = Some(1994);

    db::upsert_track(&pool, &track).await.expect("insert");
    let loaded = db::track_by_path(&pool, &track.path)
        .await
        .expect("select")
        .expect("row exists");

    assert_eq!(loaded, track_with_id(loaded.id, &track));
}

#[tokio::test]
async fn upsert_by_path_updates_instead_of_duplicating() {
    let pool = test_pool().await;
    let mut track = Track::bare(r"/music/invented/song.mp3");
    let id1 = db::upsert_track(&pool, &track).await.expect("insert");

    track.title = Some("Retitled".into());
    let id2 = db::upsert_track(&pool, &track).await.expect("upsert");

    assert_eq!(id1, id2, "same path must keep the same row");
    let loaded = db::track_by_path(&pool, &track.path)
        .await
        .expect("select")
        .expect("row");
    assert_eq!(loaded.title.as_deref(), Some("Retitled"));
}

#[tokio::test]
async fn playlist_round_trips_and_reimport_updates() {
    let pool = test_pool().await;
    let playlist = Playlist {
        id: 0,
        name: "Invented Mix".into(),
        track_ids: vec![3, 1, 4, 1, 5],
        import_path: Some(r"/playlists/invented.m3u".into()),
    };
    let id = db::upsert_playlist(&pool, &playlist).await.expect("insert");

    // Re-import with a new order under the same import path updates the row.
    let mut renamed = playlist.clone();
    renamed.name = "Invented Mix (updated)".into();
    renamed.track_ids = vec![5, 4];
    db::upsert_playlist(&pool, &renamed).await.expect("upsert");

    let rows: Vec<Playlist> = sqlx::query("SELECT id, name, track_ids, import_path FROM playlists")
        .fetch_all(&pool)
        .await
        .expect("select")
        .into_iter()
        .map(|r| {
            let ids: String = r.get("track_ids");
            Playlist {
                id: r.get("id"),
                name: r.get("name"),
                track_ids: serde_json::from_str(&ids).expect("valid JSON"),
                import_path: r.get("import_path"),
            }
        })
        .collect();

    assert_eq!(rows.len(), 1, "conflict on name must not duplicate");
    assert_eq!(rows[0].id, id);
    assert_eq!(rows[0].track_ids, vec![5, 4]);
}

#[tokio::test]
async fn settings_round_trip() {
    let pool = test_pool().await;
    music_core::settings::set(&pool, "volume", "0.8")
        .await
        .expect("set");
    music_core::settings::set(&pool, "volume", "0.5")
        .await
        .expect("overwrite");
    let value = music_core::settings::get(&pool, "volume")
        .await
        .expect("get");
    assert_eq!(value.as_deref(), Some("0.5"));
    assert!(
        music_core::settings::get(&pool, "missing")
            .await
            .expect("get")
            .is_none()
    );
}

fn track_with_id(id: i64, t: &Track) -> Track {
    let mut owned = t.clone();
    owned.id = id;
    owned
}
