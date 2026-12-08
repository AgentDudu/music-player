# ADR-010: Database — SQLite via sqlx

Date: 2026-12-07
Status: Accepted
Related: `docs/IMPLEMENTATION_PLAN.md` (crate layout), HANDOFF

## Decision

Persist the library in **SQLite**, accessed through **`sqlx`** (async, compile-time-checked
queries where practical). One database file in the per-user app-data directory. Migrations are
plain SQL files, applied in order at startup, **append-only once merged** — editing a merged
migration is banned by `AGENTS.md`.

## Why

- A music library is relational-ish but small and read-heavy: tracks, albums, artists, playlists.
  SQLite is embedded (no daemon, one file the user can back up), transactional, and fast enough
  that scanning tens of thousands of files is I/O-bound on disk, not on the store.
- `sqlx` is async, which composes with the tokio-based playback stack, and its compile-time query
  checking catches schema drift at build time. The alternative async story in Rust (rusqlite is
  sync-only) fights the playback runtime.
- The schema mirrors the shape the reference application proved: `tracks` with `path UNIQUE` and
  JSON `artists`/`genres` columns, `playlists` with a JSON track-id array and a unique
  `import_path`. JSON columns avoid join-heavy normalization for data that is always read whole.

## Schema conventions

- New columns get `DEFAULT` values instead of backfills: a rescan rebuilds derived data cheaper
  than any migration script, and a rescan is a supported user action anyway.
- Migrations are numbered and never edited after merge; a wrong migration is corrected by a new
  one.
- The database file lives in the OS app-data directory (via the `directories` crate or Tauri's
  path API), never next to the music.

## Alternatives rejected

- **rusqlite.** Sync API; every call would block or need a thread pool bridged onto tokio by hand.
  Solid crate, wrong runtime shape.
- **Diesel.** Full ORM with its own migration tool and query builder; more machinery than a
  library catalog needs, and codegen complicates the build.
- **Embedded key-value stores (sled, redb).** Wrong shape: playlists-as-ordered-arrays and
  artist/album grouping are queries, not key lookups, and we would hand-roll what SQLite gives
  free.
- **Postgres/MySQL server.** A desktop player has no server to talk to. Non-starter.

## Consequences

- `crates/core` owns the schema, migrations, and all queries; no other crate touches SQL.
- Compile-time checked queries need the database (or `SQLX_OFFLINE` with checked-in `.sqlx`
  metadata) at build time — CI setup must account for this from the first schema PR.
- Scan/rescan writes go through one code path so the "rescan is cheap" assumption stays true.
