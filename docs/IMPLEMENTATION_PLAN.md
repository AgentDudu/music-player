# Implementation Plan — Rust Music Player

A cross-platform desktop music player that replicates Museeks' feature set, implemented
from scratch in Rust with its own architecture and git history.

## Goal

Feature parity with Museeks, no more:

- Library scanning and auto-refresh of `mp3`, `mp4`/`m4a`/`aac`, `flac`, `wav`, `ogg` (Vorbis).
  Opus and `3gp` are out of scope: the decoder named below ships neither an Opus nor an AMR codec.
- Playlists, including `.m3u` import/export
- Queue management, shuffle, loop
- Cover art, dark theme, playback-speed control
- Sleep-mode blocker, file associations, single-instance
- Cross-platform packaging: Linux, macOS, Windows

## Non-goals

Equalizers, DSP, lyrics, podcast support, cloud sync, plugin APIs, a customization system.
Each stage ends when its exit criteria pass — adding a feature during a stage is out of scope
and gets logged under [Deferred](#deferred).

## Reference

Feature behavior is modeled on the upstream Museeks repository (`github.com/martpie/museeks`). Its
logic is used as a specification, not vendored: no files are copied from it. Where a decision from it
is adopted deliberately (tag fallback rules, `DEFAULT`-column migrations instead of backfills),
the reasoning is restated in the plan and credited — Museeks is MIT-licensed, so derived code is
allowed with attribution, and attribution belongs in `LICENSE` before any code is derived — that
attribution now exists in `LICENSE`, including the schema shape, the DEFAULT-column migration
style, the tag fallback chain, and the gettext-compatible `.po` translation format it translates.

## Architecture

The default shape is a Rust core with no business logic in the UI layer:

```
crates/
  core/        # library scanning, metadata, DB, playlists, settings — no UI, no IPC
  playback/    # decode, output, seek, volume, speed, queue/shuffle/loop state
  app/         # UI shell, views, i18n, OS integration
docs/
  decisions/   # one ADR per hard-to-reverse choice
```

`core` and `playback` are plain Rust crates callable from any frontend. The UI never talks to
SQLite or to an audio device directly. This keeps the shell decision reversible, which is the
point: the expensive part of this project is the UI, so it should not become load-bearing.

Decoding and output are deliberately kept in Rust (`symphonia` decode, `cpal` output) rather than
streaming raw files to the webview and letting the platform media stack play them, which is what
Museeks does today through a local HTTP range server. Streaming was rejected because the queue,
seek, and playback-speed behavior is specified to be authoritative in Rust; the alternative and the
reasons for rejecting it belong in the audio ADR.

### Shell decision (Stage 0 output)

Two viable shells, both keeping decoding and audio output in Rust:

| Option | What it is | Cost |
|---|---|---|
| **A. Tauri v2 + Dioxus WASM frontend** (default) | Proven packaging, single-instance, window state, file associations, menu, sleep blocker all have existing Tauri plugin precedent. Dioxus is the closest thing to React (hooks, components, props) and its CSS story is plain CSS. | One IPC boundary to maintain; a WASM build step. |
| **B. Dioxus Desktop only** | Same UI framework, `wry` webview underneath, Rust functions called directly — no IPC layer, no command allow-lists. | Do more OS integration ourselves; packaging is less battle-tested. |

Option A is the default because OS integration and installers are the boring tail of this project
and Tauri already solves them. Option B is genuinely leaner and gets evaluated in Stage 0 rather
than assumed. If neither holds up, fallback C is a native toolkit (Slint, or GTK4 + relm4) with a
Rust UI instead of a webview — accepted only with its cost recorded: hand-built accessibility,
drag-and-drop, and virtualized lists.

Checked against the current ecosystem: the mature virtualized-list and drag-reorder components the
reference application depends on are React-only, and no maintenance-grade Dioxus equivalent is
published. The shell spike therefore measures a hand-rolled windowed list and hand-rolled reorder in
both A and B, and that cost goes into the UI ADR rather than being assumed away.

## Stage 0 — Feasibility spikes and recorded decisions

Purpose: make the kill/no-kill decision before writing anything that has to be deleted. Every
spike is throwaway code on a `feature/` branch, merged only as a decision record.

1. **Decode spike.** `symphonia` decoding of mp3, m4a, flac, wav, ogg with `seek` + playback-rate
   change. Symphonia ships royalty-free formats only by default, so `isomp4`, `aac`, and `mp3`
   feature flags must be enabled explicitly — confirmed against 0.6.1, whose default set is flac,
   ogg, wav, pcm, vorbis, adpcm, mkv plus metadata readers. Fixtures are synthetic files generated
   into a scratch directory, never a real music library. Format scope is cut in ADR-002: Opus and
   `3gp` are dropped. Measured against 0.6.1: Opus is rejected by the decoder and a `3gp` file
   carrying AMR is rejected by the demuxer, but a `3gp` file carrying AAC **does** demux and decode
   as ISO base media — the gap is the AMR codec, not the container.
2. **Output spike.** `cpal` (or `rodio`) device open/close, pause/resume, volume, and behavior on
   a device change mid-playback.
3. **Shell spike.** Minimal window in both Option A and Option B, rendering a virtualized list of
   ~5,000 rows with keyboard navigation, plus drag-to-reorder within that list. Done in
   `spikes/shell-tauri/` and `spikes/shell-desktop/`; both pass. Virtualization is hand-rolled and
   smooth in both; both webview shells need the Windows drag-hijack workaround (tauri#15138 /
   dioxus#3680) for in-page DnD; scroll-into-view must move the real DOM, not a signal. Chosen:
   Tauri v2 host + Dioxus WASM frontend (ADR-005).
4. **ADR-001 … ADR-010** in `docs/decisions/`: decode library (001), supported formats (002),
   seek and position (003), audio stack (004), shell (005), UI framework (006), list
   virtualization (007), drag-and-drop (008), i18n (009), database (010). The set is complete.

**Decode spike results** (`docs/spikes/decode-results.md`, ADR-001, ADR-002, ADR-003):

- All five formats decode with correct sample rate, channels and duration on synthetic fixtures.
- FLAC, WAV and Vorbis seek to a bit-identical result. AAC in m4a corrupts only the first buffer
  after a seek. **MP3 corrupts every buffer after an in-place seek**, and `decoder.reset()` after a
  seek turns MP3 output into digital silence.
- The playback engine therefore keeps position in decoded samples and forward-decodes to the target
  for MP3: measured at 1-2 ms per 3 s of audio, so ~150-300 ms to reach any point in a 5 minute track.
- Speed change is a resampling step in `crates/playback`, not a decoder feature. Length ratios are
  exact; the human listening gate on the generated WAVs passed 2026-12-06.
- The decode exit criterion is met only because of the forward-decode fallback: MP3 seeking does not
  work in place.

**Output spike results** (`docs/spikes/output-results.md`, ADR-004):

- cpal 0.18.2 opens, plays, natively pauses (0 frames consumed), and applies callback gain on the
  real WASAPI device — which runs at 192 kHz, so all device parameters must come from the
  negotiated config, never constants.
- A device change mid-playback surfaces as a stream error, not a crash; rebuilding on the current
  default resumes playback. cpal has no hot-plug API, so recovery is error-driven.
- rodio is rejected: it hides the stream lifetime and error surface the recovery path needs.

**Exit criteria:** every decision has a written ADR with the rejected alternatives and why; the
decode spike plays at least mp3, m4a, flac and ogg with working seek and speed control; the shell
spike renders a 5,000-row list without jank. If decode or list virtualization fails, the project
stops here and says so — that outcome is a success, not a failure.

**Timebox:** 2–4 working days of agent work, gated by a human listening to and driving the spikes.

## Stage 1 — Workspace and core skeleton

Cargo workspace, `core` crate, SQLite schema via `sqlx`, settings persistence, error type,
logging. Schema mirrors the shape Museeks uses: a `tracks` table with `path UNIQUE`, `artists`
and `genres` as JSON columns, and a `playlists` table with a JSON track-id array and a unique
`import_path`. New columns get `DEFAULT` values instead of backfills — a user re-scans their
library, so backfills buy nothing. Migrations are append-only once merged; editing a merged
migration is not allowed.

**Exit criteria:** `cargo test` passes; a schema test round-trips a `Track` with missing tags.

## Stage 2 — Library scanning and metadata

Parallel scan (`walkdir` + `rayon`), tag reading with `lofty` and cover art explicitly *not* read
during scan (scan speed matters more than convenience), and the tag fallback chain that real
files require: TrackArtist → AlbumArtist → "Unknown Artist", plus `album_artist` and
compilation detection. Incremental refresh: add, remove, and update on file changes. Validity
guards for unreadable and non-audio files.

**Exit criteria:** scanning a real multi-genre library produces sane artist/album grouping;
rescanning an unchanged library changes nothing; unit tests cover the tag fallback chain.

## Stage 3 — Playback engine

Decode → output pipeline in `playback`: play/pause/stop, seek, volume, playback speed, end-of-track
transitions, shuffle and loop modes, and a queue that is authoritative in Rust rather than in the
UI. Sleep-blocker enable/disable tied to playback state.

**Exit criteria:** a CLI or headless harness drives the full queue behavior without any UI; a human
confirms no artifacts on seek, speed change, device switch, or track transition.

## Stage 4 — UI shell and library views

Navigation, virtualized track/album/artist lists, search/filter, sort, selection, context menus,
keyboard shortcuts, dark theme, window state. This is the largest stage and the one most likely to
slip: each view lands behind a PR and is run by a human before the next one starts.

**Exit criteria:** browse a full library, open album/artist views, play from any list, all reachable
by keyboard.

## Stage 5 — Playlists, queue UI, drag-and-drop

Playlist CRUD, queue view, drag-and-drop reordering in both, `.m3u` import and export using an
existing `.m3u` parser rather than a hand-written one.

**Exit criteria:** reorder survives app restart; exported `.m3u` re-imports to the same order.

## Stage 6 — Covers, settings, i18n

Cover extraction (embedded first, then sibling-file fallback), settings UI (library folders, theme,
default view, sleep blocker), and translations. Translations reuse gettext-compatible `.po` files
so Museeks' existing translated strings can be adapted rather than retranslated.

**Exit criteria:** at minimum English plus one other language renders correctly; a missing
translation falls back to English without breaking layout.

## Stage 7 — OS integration

File associations, single instance, application menu, notification of library changes, restore
last session, tray or menu-based controls where the platform expects them.

**Exit criteria:** double-clicking an audio file opens the app and plays it; a second launch
focuses the running instance.

## Stage 8 — Hardening and release

Accessibility pass (screen-reader labels, focus order), performance pass on a large library, CI
build + test + package for Linux/macOS/Windows, installers, release notes, version bump, tagged
release.

**Exit criteria:** a tagged release with installers for all three platforms and a clean
accessibility pass.

## Working conventions

Full rules live in [`AGENTS.md`](../AGENTS.md). The load-bearing ones:

- **Gitflow.** `main` holds releases only, `develop` is the integration branch, work happens on
  `feature/*` branches opened from `develop` and merged by pull request into `develop`. Releases
  use `release/*`, production fixes use `hotfix/*`. Every stage ends by cutting `develop` into a
  tagged release so a working app always exists.
- **Conventional Commits.** `feat`, `fix`, `refactor`, `test`, `docs`, `chore`, `perf`, `ci` with a
  scope when it helps (`feat(core):`, `feat(playback):`). Commit messages describe *what changed and
  why*. Stage and phase names never appear in a commit message, branch name prose, or PR title.
- **Review the diff before committing.** `git diff` and `git diff --staged` before every commit;
  no blind `git add -A` of unreviewed files.
- **Nothing sensitive in the repository.** No tokens, no `.env`, no absolute personal paths, no
  library contents or user media, no private machine identifiers. Test fixtures are synthetic or
  clearly non-personal.

## Risk register

| Risk | Impact | Mitigation |
|---|---|---|
| Audio format gaps (edge-case `m4a`, no Opus or AMR decoder in the chosen stack) | A requested format stops working | Decode spike on synthetic files; formats dropped loudly and recorded in an ADR rather than shipped broken |
| Upstream MP3 defects are inherited (Symphonia #274 seek noise, #402 encoder delay, #563 coarse-seek divide-by-zero) | Seeks click, jump, or produce silence on real files | Forward-decode fallback per ADR-003; re-run the decode spike on a real library before the playback stage closes; pin the decoder version |
| No mature drag-and-drop / list virtualization in Rust UI | Stage 5 stalls; large libraries feel slow | Stage 0 spike; accept a hand-rolled implementation with its cost written in an ADR |
| UI polish and accessibility tail | Project never ships | Stage 4 PR-per-view cadence with human verification; no polish deferral to Stage 8 only |
| Agent-written UI that renders plausibly but is subtly wrong | Focus handling, a11y labels, queue order wrong | Every stage names a human-verified exit criterion; verification is scheduled work, not a final cleanup |
| Feature creep during a stage | Schedule slips | Non-goals list; new ideas go to Deferred with no code written |

## Deferred

Recorded here, never implemented without an explicit decision: equalizer, lyrics, gapless
playback, network streaming, media keys beyond what the platform requires, plugin API, theming
beyond a dark/light pair.

## Rough schedule

Stage 0 is 2–4 agent-days and is the only stage where the decision quality is decided. Volume-heavy
stages (1, 2, 6) compress well. Stage 4 and Stage 8 are gated by human review and hardware
behavior, so they do not compress much. Plan on roughly 4–6 weeks of calendar time for a tagged
Stage 8 release, with Stage 0 able to end the project early at low cost.
