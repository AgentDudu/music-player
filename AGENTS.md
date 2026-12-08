# AGENTS.md — Working Rules for this Repository

Read `HANDOFF.md` first in every session, then `docs/IMPLEMENTATION_PLAN.md`. The plan defines
scope, stage exit criteria and architecture decisions; the handoff carries session state forward.
Refresh `HANDOFF.md` before ending a session: what was done, what was decided, the next action,
what was verified by running it, and what is still only believed.

## Scope discipline

- Build only what the current stage's exit criteria require.
- Ideas outside the current stage go into the plan's *Deferred* list. Do not implement them.
- Museeks (upstream: `github.com/martpie/museeks`) is a behavioral reference, not a source of files.
  Do not copy code, migrations, or assets from it without the attribution step in `LICENSE` first.

## Gitflow

- `main` — released, tagged states only. Never commit feature work directly to `main`.
- `develop` — integration branch. All feature work merges here by pull request.
- `feature/<short-name>` — opened from `develop`, merged into `develop` by PR.
- `release/<x.y.z>` — opened from `develop` for release preparation; merged into both `develop`
  and `main`, then tagged `v<x.y.z>`.
- `hotfix/<short-name>` — opened from `main` for a production fix; merged into both `main` and
  `develop`.
- Cut a tagged release at the end of each stage so a working app always exists. Exception agreed
  2026-12-07: no tags until the first runnable app (Stage 4); stages before that are marked by
  merged PRs only.
- Do not force-push, rewrite pushed history, or delete a branch that a PR depends on.

## Commit messages

Conventional Commits, and nothing else:

```
feat(core): group tracks by album artist with compilation detection
fix(playback): re-open audio device after a device change mid-playback
refactor(core): move tag fallback into the track builder
test(core): cover missing-tag and empty-artist fallbacks
docs: record audio stack choice
chore: add cargo workspace and lint configuration
```

- Type from: `feat`, `fix`, `refactor`, `test`, `docs`, `chore`, `perf`, `ci`, `build`, `revert`.
- Scope to the crate or subsystem that changed (`core`, `playback`, `app`, `i18n`, `ci`).
- Describe what changed and why. Body only when the reason is not obvious from the title.
- **Stage and phase names are banned** in commit messages, PR titles, and branch names. No
  `stage-3`, `phase 2`, "milestone", "as planned in stage X". A commit must read correctly to
  someone who has never seen the plan.
- One commit per atomic change. Do not batch unrelated work into one commit.

## Before every commit

1. `git status` then `git diff` and `git diff --staged` — read the whole diff you are about to commit.
2. No blind `git add -A`/`git add .` of unreviewed files; stage deliberately.
3. Confirm nothing sensitive is staged (see below).
4. Confirm the diff contains no stray debug output, commented-out code, or generated artifacts.
5. Run the checks for what you touched:
   - Rust changes: `cargo test` (and `cargo clippy` when the change is non-trivial).
   - Frontend changes: type/lint checks for the chosen shell, plus the app actually running.
6. Never commit a failing test to record a failing state; fix it or leave the work uncommitted.

## Never commit

- Tokens, API keys, credentials, `.env` files, private keys, auth headers.
- Absolute personal filesystem paths (`C:\Users\<you>\...`), usernames, machine identifiers.
- Real music files, cover art, or any part of a personal music library as test fixtures.
- Build outputs, `target/`, `node_modules/`, generated caches.
- Content from the reference repository that is not licensed and attributed.

Test fixtures are synthetic: generated audio, invented track names, temp directories.

## Pull requests

- PR body states: what changed, why, how it was verified, and what was not verified.
- Keep PRs to one concern. Split when a diff crosses crate boundaries without a reason.
- Do not merge your own PR without the stated verification actually run.
- Summarize verification honestly: a passing `cargo test` and what was checked by hand.

## Code conventions

- Keep business logic in `crates/core` and `crates/playback`. The UI shell never touches SQLite or
  an audio device directly.
- Prefer readability over cleverness except in decode/output hot paths.
- Migrations are append-only once merged. Never edit a merged migration; add a new one.
- Prefer `DEFAULT` column values over backfills — a rescan is cheaper than a migration script.
- Every hard-to-reverse choice gets an ADR in `docs/decisions/` with the alternatives rejected.
- One writer per worktree at a time. If working in parallel, isolate each lane in its own worktree.
