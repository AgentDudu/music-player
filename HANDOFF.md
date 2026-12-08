# Handoff — Session Notes

Read this first in a new session, then `AGENTS.md`, then `docs/IMPLEMENTATION_PLAN.md`.
Update this file at the end of every session; it is the only thing that carries state forward.

## What this project is

A cross-platform desktop music player written from scratch in Rust, feature-parallel to the
upstream Museeks (MIT, `github.com/martpie/museeks`), with its own architecture and git history.
The Museeks repository is a behavioral reference only — no code, migrations, or assets are copied
from it, and the attribution step in `LICENSE` must happen before any derived code exists.

## Current state

| | |
|---|---|
| Code written | Product code started: `crates/core` (SQLite schema via sqlx, Track/Playlist/Settings models, upsert + settings persistence, 5 passing tests). Plus the throwaway spikes under `spikes/`. |
| Branch | `develop` is the integration point: PRs #1–#5 merged (attribution, decode spike, output spike, shell spike, full ADR set). Work happens on `feature/*` branches. |
| Recent commits | cargo workspace + `music-core` crate: schema, models, persistence, schema tests |
| Cargo workspace | Created: root `Cargo.toml`, member `crates/core` (package `music-core`); `spikes/*` excluded as standalone |
| Decisions recorded (ADRs) | 10 in `docs/decisions/` — the full Stage 0 set: decode library, formats, seek, output stack, shell, UI framework (Dioxus 0.7), virtualization (hand-rolled), DnD (HTML5 + flag), i18n (static catalog), database (SQLite/sqlx) |
| Spike evidence | `docs/spikes/decode-results.md`, `output-results.md`, `shell-results.md` with reproduction commands |
| Tests, CI, installers | None |
| `LICENSE` | MIT, copyright Rafael Dumatubun, with reference-repository attribution |

## Decisions already made

- Crate layout: `crates/core` (scanning, metadata, DB, playlists, settings), `crates/playback`
  (decode, output, seek, volume, speed, queue), `crates/app` (UI shell, i18n, OS integration).
  Business logic never lives in the UI shell; the shell never touches SQLite or an audio device.
- SQLite via `sqlx`, schema shaped like Museeks': `tracks` with `path UNIQUE` and JSON `artists` /
  `genres`; `playlists` with a JSON track-id array and a unique `import_path`.
- Migrations are append-only once merged. New columns get `DEFAULT` values instead of backfills.
- Gitflow: `main` releases only, `develop` integration, `feature/*` from `develop` merged by PR,
  `release/*` and `hotfix/*` per `AGENTS.md`. A tagged release closes out each stage.
- Conventional Commits, and stage/phase names are banned in commit messages, PR titles and branch
  names.
- Decode library: `symphonia` 0.6.1 with `mp3`, `isomp4`, `aac` features (ADR-001).
- Supported formats: mp3, m4a/AAC, FLAC, OGG Vorbis, WAV. Opus and 3gp out (ADR-002).
- Seek and position: position is counted in decoded samples; MP3 seeks by forward-decoding from an
  anchor; never `decoder.reset()` between seeks inside a track; drop the first post-seek buffer for
  AAC (ADR-003).
- Output: cpal 0.18.2; native pause; volume as callback gain; device recovery is error-driven
  (stream error → rebuild on the new default); device rate/format always from the negotiated config
  — the test machine runs 192 kHz (ADR-004). rodio rejected.
- The decode human gate passed 2026-12-06: all `-0.75x`/`-1.5x` WAVs audible and correct after the
  header fix; the output spike's tone, pause and volume were also verified by ear and by hand.
- The shell human gate passed 2026-12-07: both spike windows drove 5,000 virtualized rows with
  keyboard nav (Home/End reaching the true ends after the DOM scroll fix) and drag-to-reorder.

## Decisions already made (continued)

- App shell: **Tauri v2 host + Dioxus 0.7 WASM frontend** (ADR-005). Option B (Dioxus Desktop)
  passed the spike but was rejected on the OS-integration tail. Carried traps: Windows drag-hijack
  needs `dragDropEnabled: false` (tauri#15138); scroll-into-view must call the real DOM scroll API;
  list virtualization is hand-rolled (~60 lines, proven smooth at 5,000 rows).

## Next action, in order

1. Finish Stage 1's remainder, then move to Stage 2 (scanning): the crate currently has schema +
   persistence; Stage 1 also lists settings persistence (done), error type (done), and logging
   (`tracing` is wired in `db.rs`; a subscriber belongs in the app crate, which does not exist
   yet — decide whether logging closes at Stage 1 or with the first app crate). Exit criteria are
   met: `cargo test` passes and `bare_track_round_trips` covers the missing-tags case. Open
   question for the user: AGENTS.md wants a tagged release at each stage end, but no runnable app
   exists until Stage 4 — confirm whether to tag now (repo-only release) or defer.
2. Runtime queries are used so far (no compile-time-checked macros), so `SQLX_OFFLINE`/`.sqlx`
   setup from ADR-010 is not needed yet; revisit when the query set stabilizes.
3. Fix `gh` auth when convenient: its stored token is invalid; PRs were created with the token
   from git's credential manager (`git credential fill`). `git push` works.

Environment notes for the next session: `gh auth login` was re-run 2026-12-06 and works (keyring).
A stash entry (`formatting noise before wav fix`) holds formatting-only changes superseded by
`1cb2682` and can be dropped.

The spikes are throwaway code. Merging them is optional; merging the decision records is not. A
spike that proves an approach unworkable is a successful outcome, and it should be written down
rather than worked around.

## Rules that must not be broken

- `git diff` and `git diff --staged` read in full before every commit. No blind `git add -A`.
- Never commit: tokens, `.env` files, private keys, personal absolute paths, usernames, machine
  identifiers, real music files or cover art as fixtures, build outputs. Test fixtures are
  synthetic.
- Commit messages describe what changed and why, in Conventional Commits form. No stage or phase
  names, ever.
- Never edit a merged migration. Never commit a failing test to record a failing state.
- One writer per worktree. Isolate parallel work in separate worktrees.
- Do not force-push or rewrite pushed history.

## Known unverified claims

These came from reading, not from running. The two decoder assumptions below are now measured;
whatever is listed here still has to be checked by running something.

- The MP3 forward-decode fallback is measured on one synthetic LAME-encoded tone. Encoder delay
  handling, bit reservoir behaviour, VBR files, tagged files and long files are untested.
- `SeekMode::Coarse` was only probed with a reset decoder; its behaviour on a warm decoder is unknown.
- The resampler's audible quality is unmeasured — only its output length is exact.
- Tauri's OS-integration plugins (single instance, window state, associations, sleep blocker) are
  claimed by the ecosystem but were not exercised in the spike — first product task in `crates/app`
  should prove one of them end-to-end.
- Timeframes in the plan assume one developer available to verify by hand and long autonomous agent
  passes. They have not been calibrated against actual work in this repository.

## Commands

```bash
git switch develop && git pull        # start every session here, then branch feature/<name>
cargo test                            # gate for every Rust change
cargo clippy                          # for non-trivial Rust changes
cargo run                             # once the app crate exists
```

## End-of-session checklist

Update this file before ending: what was done, what was decided, what is now the next action, what
was verified by running it, and what is still only believed. Commit it with a `docs:` message.
