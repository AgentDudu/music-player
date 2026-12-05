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
| Code written | Throwaway spikes only: `spikes/decode/` (decode+seek+speed probe, seek-state probe, fixture generator) and `spikes/output/` (cpal device/pause/volume/device-change probe). No product crates yet. |
| Branch | `develop` is the integration point: PR #1 (attribution + format scope), PR #2 (decode spike + ADRs + WAV-header fix), and the output-spike PR are merged. Work happens on `feature/*` branches. |
| Recent commits | `2c6d1e5` output spike, `53bce2f` pause-toggle fix |
| Cargo workspace | Not created; spikes are standalone crates under `spikes/` |
| Decisions recorded (ADRs) | 4 in `docs/decisions/`: decode library, supported formats, seek and position, output stack |
| Spike evidence | `docs/spikes/decode-results.md`, `docs/spikes/output-results.md` with reproduction commands |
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

## Not decided yet — the open question

The UI shell. Three options and their trade-offs are in the plan:

- **A (default).** Tauri v2 + Dioxus WASM frontend. Packaging and OS integration already solved.
- **B.** Dioxus Desktop only. Leaner, no IPC layer, but more OS integration to build ourselves.
- **C.** Native toolkit (Slint, or GTK4 + relm4). Only if A and B both fail; costs hand-built
  accessibility, drag-and-drop, and list virtualization.

The shell choice is not a preference call — it is the output of the first spike, which also has to
prove the audio stack. Nothing else should be built before that spike answers.

## Next action, in order

1. Spike shell: minimal window rendering a virtualized list of ~5,000 rows with keyboard
   navigation and drag-to-reorder, in both option A (Tauri + Dioxus) and option B (Dioxus Desktop).
2. Write the remaining ADRs in `docs/decisions/` for: shell, UI framework, list virtualization,
   drag-and-drop, i18n, database.
3. Only then start the workspace and core crate.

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
