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
| Code written | None. Planning documents only. |
| Last commit | `docs: add implementation plan and repository workflow rules` |
| Branches | `main` and `develop` exist, both pushed to `origin`, at the same commit |
| Cargo workspace | Not created yet |
| Decisions recorded (ADRs) | None yet — `docs/decisions/` does not exist |
| Tests, CI, installers | None |
| `LICENSE` | Missing; needs your copyright name before it is added |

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

## Not decided yet — the open question

The UI shell. Three options and their trade-offs are in the plan:

- **A (default).** Tauri v2 + Dioxus WASM frontend. Packaging and OS integration already solved.
- **B.** Dioxus Desktop only. Leaner, no IPC layer, but more OS integration to build ourselves.
- **C.** Native toolkit (Slint, or GTK4 + relm4). Only if A and B both fail; costs hand-built
  accessibility, drag-and-drop, and list virtualization.

The shell choice is not a preference call — it is the output of the first spike, which also has to
prove the audio stack. Nothing else should be built before that spike answers.

## Next action, in order

1. Create `feature/` branch off `develop`.
2. Spike decode: `symphonia` on real mp3, m4a, flac, wav, ogg with working seek and playback-rate
   change. Enable `isomp4`, `aac` and `mp3` feature flags — Symphonia ships royalty-free formats
   only by default. Known gap: `3gp` is not in its container list; decide whether to drop the
   format or handle it separately.
3. Spike output: `cpal` (or `rodio`) open/close, pause/resume, volume, device change mid-playback.
4. Spike shell: minimal window rendering a virtualized list of ~5,000 rows with keyboard
   navigation and drag-to-reorder, in both option A and option B.
5. Write the ADRs in `docs/decisions/` for: shell, audio stack, UI framework, list virtualization,
   drag-and-drop, i18n, database.
6. Only then start the workspace and core crate.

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

These came from reading, not from running, and the spikes exist to check them:

- Symphonia's `isomp4` + `aac` path is assumed to handle real m4a files under seeking and speed
  changes. Unproven here.
- `3gp` support is assumed to be a gap in Symphonia. Not confirmed against a real file.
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
