//! Stage 2 gate tests, run against synthetic fixtures only — generated silence
//! in temp directories, never real music (AGENTS.md).

use music_core::{db, scan};
use lofty::tag::{ItemKey, Tag, TagType};

fn empty_tag() -> Tag {
    Tag::new(TagType::VorbisComments)
}

/// Minimal canonical PCM WAV: 44-byte header + `secs` seconds of silence.
fn write_wav(path: &std::path::Path, secs: u32) {
    let rate = 44_100u32;
    let samples = rate * secs;
    let data_bytes = samples * 2; // 16-bit mono
    let mut buf: Vec<u8> = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&rate.to_le_bytes());
    buf.extend_from_slice(&(rate * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    buf.extend(std::iter::repeat_n(0u8, data_bytes as usize));
    std::fs::write(path, buf).expect("write wav");
}

async fn pool() -> sqlx::sqlite::SqlitePool {
    let dir = tempfile::tempdir().expect("tempdir");
    // Forward slashes: a Windows `C:\...` path does not parse in a sqlite: URL.
    let url = format!("sqlite://{}", dir.path().join("test.db").display()).replace('\\', "/");
    // Keep the temp dir alive for the pool's lifetime by leaking the handle;
    // tests are short-lived and the OS reaps them.
    std::mem::forget(dir);
    db::open_and_migrate(&url).await.expect("migrate")
}

#[tokio::test]
async fn scan_imports_synthetics_and_ignores_non_audio() {
    let lib = tempfile::tempdir().expect("tempdir");
    write_wav(&lib.path().join("a.wav"), 1);
    write_wav(&lib.path().join("b.wav"), 2);
    std::fs::write(lib.path().join("notes.txt"), b"ignore me").expect("txt");

    let database = pool().await;
    let report = scan::scan(&database, lib.path()).await.expect("scan");

    assert_eq!(report.added, 2, "only audio files imported: {report:?}");
    assert_eq!(report.failed, 0);

    let track = db::track_by_path(&database, &lib.path().join("a.wav").to_string_lossy())
        .await
        .expect("query")
        .expect("a.wav row");
    assert_eq!(track.artists, vec!["Unknown Artist".to_string()]);
    assert!(!track.is_compilation);
    assert_eq!(track.duration_ms, Some(1_000));
}

#[tokio::test]
async fn unreadable_file_is_counted_not_fatal() {
    let lib = tempfile::tempdir().expect("tempdir");
    write_wav(&lib.path().join("good.wav"), 1);
    // Valid extension, garbage bytes: lofty must refuse it.
    std::fs::write(lib.path().join("bad.mp3"), b"not audio at all").expect("garbage");

    let database = pool().await;
    let report = scan::scan(&database, lib.path()).await.expect("scan must not fail");

    assert_eq!(report.added, 1);
    assert_eq!(report.failed, 1, "garbage counted as failed: {report:?}");
}

#[tokio::test]
async fn rescan_without_changes_writes_nothing() {
    let lib = tempfile::tempdir().expect("tempdir");
    write_wav(&lib.path().join("a.wav"), 1);
    let database = pool().await;

    scan::scan(&database, lib.path()).await.expect("first scan");
    let before = db::all_track_paths(&database).await.expect("paths");

    let report = scan::scan(&database, lib.path()).await.expect("second scan");
    assert_eq!(report.unchanged, 1, "{report:?}");
    assert_eq!(report.added, 0);
    assert_eq!(report.updated, 0);
    assert_eq!(report.removed, 0);
    assert_eq!(db::all_track_paths(&database).await.expect("paths"), before);
}

#[tokio::test]
async fn removed_file_disappears_on_rescan() {
    let lib = tempfile::tempdir().expect("tempdir");
    let a = lib.path().join("a.wav");
    write_wav(&a, 1);
    write_wav(&lib.path().join("b.wav"), 1);
    let database = pool().await;

    scan::scan(&database, lib.path()).await.expect("first scan");
    std::fs::remove_file(&a).expect("remove");

    let report = scan::scan(&database, lib.path()).await.expect("second scan");
    assert_eq!(report.removed, 1, "{report:?}");
    assert_eq!(report.unchanged, 1);
    assert!(db::track_by_path(&database, &a.to_string_lossy()).await.expect("query").is_none());
}

#[tokio::test]
async fn changed_file_is_updated() {
    let lib = tempfile::tempdir().expect("tempdir");
    let a = lib.path().join("a.wav");
    write_wav(&a, 1);
    let database = pool().await;

    scan::scan(&database, lib.path()).await.expect("first scan");
    // Different length => different size and mtime.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    write_wav(&a, 2);

    let report = scan::scan(&database, lib.path()).await.expect("second scan");
    assert_eq!(report.updated, 1, "{report:?}");
    let track = db::track_by_path(&database, &a.to_string_lossy()).await.expect("query").expect("row");
    assert_eq!(track.duration_ms, Some(2_000));
}

#[test]
fn fallback_chain_uses_track_artist_then_album_artist_then_unknown() {
    // TrackArtist present: it wins.
    let mut tag = empty_tag();
    tag.insert_text(ItemKey::TrackArtist, "Track Person".into());
    tag.insert_text(ItemKey::AlbumArtist, "Album Person".into());
    let (artists, album_artist, compilation) = scan::resolve_artists(&tag);
    assert_eq!(artists, vec!["Track Person".to_string()]);
    assert_eq!(album_artist.as_deref(), Some("Album Person"));
    assert!(compilation, "track artist differs from album artist");

    // No track artist: album artist fills in and is not a compilation.
    let mut tag = empty_tag();
    tag.insert_text(ItemKey::AlbumArtist, "Album Person".into());
    let (artists, _, compilation) = scan::resolve_artists(&tag);
    assert_eq!(artists, vec!["Album Person".to_string()]);
    assert!(!compilation);

    // Nothing at all: the explicit fallback.
    let tag = empty_tag();
    let (artists, album_artist, compilation) = scan::resolve_artists(&tag);
    assert_eq!(artists, vec!["Unknown Artist".to_string()]);
    assert_eq!(album_artist, None);
    assert!(!compilation);
}

#[test]
fn multi_artist_tag_splits_separators() {
    let mut tag = empty_tag();
    tag.insert_text(ItemKey::TrackArtist, "Artist A/Artist B".into());
    let (artists, _, _) = scan::resolve_artists(&tag);
    assert_eq!(artists, vec!["Artist A".to_string(), "Artist B".to_string()]);
}