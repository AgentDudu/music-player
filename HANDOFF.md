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
| Code written | Throwaway spike only: `spikes/decode/` (decode+seek+speed probe, seek-state probe, fixture generator). No product crates yet. |
| Branch | `develop` is the integration point: PR #1 (attribution + format scope) and PR #2 (decode spike + ADRs + WAV-header fix) are merged and pushed |
| Recent commits | `fda6522` merge of the decode spike; includes the WAV-header fix (`f4cbe26`) |
| Cargo workspace | Not created; the spike is a standalone crate under `spikes/decode/` |
| Decisions recorded (ADRs) | 3 in `docs/decisions/`: decode library, supported formats, seek and position |
| Spike evidence | `docs/spikes/decode-results.md` with the reproduction commands |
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

## Not decided yet — the open question

The UI shell. Three options and their trade-offs are in the plan:

- **A (default).** Tauri v2 + Dioxus WASM frontend. Packaging and OS integration already solved.
- **B.** Dioxus Desktop only. Leaner, no IPC layer, but more OS integration to build ourselves.
- **C.** Native toolkit (Slint, or GTK4 + relm4). Only if A and B both fail; costs hand-built
  accessibility, drag-and-drop, and list virtualization.

The shell choice is not a preference call — it is the output of the first spike, which also has to
prove the audio stack. Nothing else should be built before that spike answers.

## Next action, in order

1. Re-run the human gate on the decode spike. The first pass failed because every `-0.75x`/`-1.5x`
   WAV had a corrupt header (8-byte `usize` length field); fixed in `f4cbe26` and all 12 files now
   parse with Python's `wave` module. Regenerate with
   `cargo run --release --manifest-path spikes/decode/Cargo.toml --bin decode-spike -- scratch/fixtures`
   and listen to `tone.*-0.75x.wav` / `tone.*-1.5x.wav`.
2. Spike output: `cpal` (or `rodio`) open/close, pause/resume, volume, device change mid-playback.
   `rodio` is now a weaker candidate than `cpal` because its seek path resets the decoder, which the
   decode spike measured as digital silence on MP3.
3. Spike shell: minimal window rendering a virtualized list of ~5,000 rows with keyboard
   navigation and drag-to-reorder, in both option A and option B.
4. Write the remaining ADRs in `docs/decisions/` for: shell, UI framework, list virtualization,
   drag-and-drop, i18n, database.
5. Only then start the workspace and core crate.

Environment notes for the next session: `gh`'s stored token is invalid (`gh auth login` needed);
git's credential manager works, and its token can be exported as `GH_TOKEN` for `gh` API calls.
A stash entry (`formatting noise before wav fix`) holds formatting-only changes and can be dropped.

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
- Whether a maintained Rust crate exists for virtualized lists and drag-to-reorder in the chosen
  shell is unknown; a hand-rolled version is the fallback and its cost is not yet estimated.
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
