//! Library scanning (Stage 2): parallel walk, tag reading without cover art,
//! the artist fallback chain real files need, and incremental add/update/remove.
//!
//! Validity guards: non-audio extensions are ignored; files lofty cannot parse
//! are counted as failed, never fatal — one bad file must not stop a scan.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use lofty::{
    file::{AudioFile, TaggedFile, TaggedFileExt},
    prelude::Accessor,
    read_from_path,
    tag::{ItemKey, Tag},
};
use rayon::prelude::*;

use crate::{
    db,
    error::{Error, Result},
    models::Track,
};

/// Formats Stage 3 playback must handle (ADR-002). Scanning accepts the same set.
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "aac", "flac", "ogg", "wav"];

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// What tag reading produced, before database concerns. Pure and testable —
/// the fallback chain is a function of tags, not of files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagData {
    pub title: Option<String>,
    pub album: Option<String>,
    pub artists: Vec<String>,
    pub album_artist: Option<String>,
    pub genres: Vec<String>,
    pub duration_ms: Option<i64>,
    pub track_number: Option<i64>,
    pub disc_number: Option<i64>,
    pub year: Option<i64>,
    pub is_compilation: bool,
}

/// The fallback chain: display artists = TrackArtist tags (split on the common
/// multi-artist separators), else AlbumArtist, else the single "Unknown Artist".
/// Compilation = an explicit compilation flag, or an album artist that is not
/// one of the track artists (the Various-Artists shape).
pub fn resolve_artists(tag: &Tag) -> (Vec<String>, Option<String>, bool) {
    let mut artists: Vec<String> = tag
        .get_strings(ItemKey::TrackArtist)
        .flat_map(|value| value.split(['/', '\0']))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    artists.sort();
    artists.dedup();

    let album_artist = tag
        .get_string(ItemKey::AlbumArtist)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let flagged = tag
        .get(ItemKey::FlagCompilation)
        .and_then(|item| item.value().text())
        .is_some_and(|t| matches!(t.to_lowercase().as_str(), "1" | "true" | "yes"));

    // A compilation only when tagged track artists disagree with the album artist;
    // an empty track-artist list is the untagged case the fallback below covers.
    let is_compilation = flagged
        || match (&album_artist, artists.first()) {
            (Some(aa), Some(_)) => !artists.iter().any(|a| a == aa),
            _ => false,
        };

    let fallback = if artists.is_empty() {
        vec![album_artist
            .clone()
            .unwrap_or_else(|| "Unknown Artist".to_string())]
    } else {
        artists
    };
    (fallback, album_artist, is_compilation)
}

/// Map one parsed file (tags + audio properties) into display data.
pub fn map_tagged(tagged: &TaggedFile) -> TagData {
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let (artists, album_artist, is_compilation) = match tag {
        Some(t) => resolve_artists(t),
        None => (vec!["Unknown Artist".to_string()], None, false),
    };
    TagData {
        title: tag.and_then(|t| t.title().map(String::from)),
        album: tag.and_then(|t| t.album().map(String::from)),
        artists,
        album_artist,
        genres: tag
            .map(|t| {
                t.get_strings(ItemKey::Genre)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        duration_ms: i64::try_from(tagged.properties().duration().as_millis()).ok(),
        track_number: tag.and_then(|t| t.track()).map(i64::from),
        disc_number: tag.and_then(|t| t.disk()).map(i64::from),
        year: tag.and_then(|t| t.date()).map(|d| i64::from(d.year)),
        is_compilation,
    }
}

/// Read one file's tags. Never reads cover art — the picture API stays untouched.
pub fn read_tag_data(path: &Path) -> Result<TagData> {
    let tagged = read_from_path(path)
        .map_err(|e| Error::Tag(format!("{}: {e}", path.display())))?;
    Ok(map_tagged(&tagged))
}

fn file_identity(path: &Path) -> Option<(i64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some((i64::try_from(meta.len()).ok()?, i64::try_from(mtime).ok()?))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScanReport {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub removed: usize,
    pub failed: usize,
}

struct Candidate {
    path: PathBuf,
    data: TagData,
    identity: (i64, i64),
}

/// Scan `root` into the database. Idempotent: files whose size and mtime match
/// the stored row are skipped entirely; files in the DB that are gone from disk
/// are deleted. Unreadable files are counted, not fatal.
pub async fn scan(pool: &sqlx::sqlite::SqlitePool, root: &Path) -> Result<ScanReport> {
    if !root.is_dir() {
        return Err(Error::Other(format!(
            "scan root is not a directory: {}",
            root.display()
        )));
    }

    // Walk on the calling thread, tag-read in parallel; DB work stays async.
    let paths: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        // Closures, not Result::ok: `Result` here is this crate's alias.
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_audio_file(e.path()))
        .map(|e| e.path().to_path_buf())
        .collect();

    let candidates: Vec<Candidate> = paths
        .par_iter()
        .filter_map(|path| {
            let identity = file_identity(path)?;
            match read_tag_data(path) {
                Ok(data) => Some(Candidate {
                    path: path.to_path_buf(),
                    data,
                    identity,
                }),
                Err(e) => {
                    tracing::warn!("unreadable file skipped: {e}");
                    None
                }
            }
        })
        .collect();

    let failed = paths.len() - candidates.len();

    // Baseline for removal detection and unchanged checks, keyed by path.
    let mut stored: HashMap<String, Track> = HashMap::new();
    for path in db::all_track_paths(pool).await? {
        if let Some(track) = db::track_by_path(pool, &path).await? {
            stored.insert(path, track);
        }
    }

    let mut report = ScanReport {
        failed,
        ..Default::default()
    };

    for candidate in &candidates {
        let path_str = candidate.path.to_string_lossy().into_owned();
        match stored.remove(&path_str) {
            // Unchanged identity: skip the row entirely — a no-op rescan writes nothing.
            Some(track)
                if track.file_size == Some(candidate.identity.0)
                    && track.mtime == Some(candidate.identity.1) =>
            {
                report.unchanged += 1;
            }
            Some(mut track) => {
                apply_data(&mut track, candidate);
                db::upsert_track(pool, &track).await?;
                report.updated += 1;
            }
            None => {
                let mut track = Track::bare(&path_str);
                apply_data(&mut track, candidate);
                db::upsert_track(pool, &track).await?;
                report.added += 1;
            }
        }
    }

    // Whatever remains in the map was not seen on disk: the file is gone.
    for (path, track) in stored {
        let _ = path;
        db::delete_track(pool, &track.path).await?;
        report.removed += 1;
    }

    tracing::info!("scan of {} done: {report:?}", root.display());
    Ok(report)
}

fn apply_data(track: &mut Track, candidate: &Candidate) {
    track.title = candidate.data.title.clone();
    track.album = candidate.data.album.clone();
    track.artists = candidate.data.artists.clone();
    track.album_artist = candidate.data.album_artist.clone();
    track.genres = candidate.data.genres.clone();
    track.duration_ms = candidate.data.duration_ms;
    track.track_number = candidate.data.track_number;
    track.disc_number = candidate.data.disc_number;
    track.year = candidate.data.year;
    track.is_compilation = candidate.data.is_compilation;
    track.file_size = Some(candidate.identity.0);
    track.mtime = Some(candidate.identity.1);
}