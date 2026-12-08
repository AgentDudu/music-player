//! Row models. `artists` and `genres` are stored as JSON text columns; the
//! schema mirrors the shape the reference application proved (see ADR-010).

use serde::{Deserialize, Serialize};

/// A single library track. `path` is the unique key; every other field can be
/// missing on real files, which is exactly what the schema test exercises.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: Option<String>,
    pub album: Option<String>,
    /// Tag order: display artists, in file order. Empty when tags are missing.
    pub artists: Vec<String>,
    pub album_artist: Option<String>,
    pub genres: Vec<String>,
    pub duration_ms: Option<i64>,
    pub track_number: Option<i64>,
    pub disc_number: Option<i64>,
    pub year: Option<i64>,
    /// File size and mtime in whole seconds — the identity an incremental rescan
    /// uses to decide a file is unchanged. None until first scanned.
    pub file_size: Option<i64>,
    pub mtime: Option<i64>,
    /// True when the album looks like a compilation (various artists).
    pub is_compilation: bool,
}

impl Track {
    /// A track with nothing but a path — the shape unreadable or tag-less files
    /// produce. Scanning (Stage 2) fills the rest or keeps the fallbacks.
    pub fn bare(path: impl Into<String>) -> Self {
        Self {
            id: 0,
            path: path.into(),
            title: None,
            album: None,
            artists: Vec::new(),
            album_artist: None,
            genres: Vec::new(),
            duration_ms: None,
            track_number: None,
            disc_number: None,
            year: None,
            file_size: None,
            mtime: None,
            is_compilation: false,
        }
    }
}

/// A playlist. Track order is the JSON array's order; `import_path` is unique
/// so re-importing the same .m3u updates instead of duplicating.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub track_ids: Vec<i64>,
    pub import_path: Option<String>,
}