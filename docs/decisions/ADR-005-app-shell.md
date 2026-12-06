# ADR-005: Application shell — Tauri v2 host with a Dioxus WASM frontend

Date: 2026-12-07
Status: Accepted
Supersedes: none
Related: shell spike results in `docs/spikes/shell-results.md`

## Context

The plan carried two viable shells (Option A: Tauri v2 + Dioxus WASM as default, Option B: Dioxus
Desktop only) and required a spike before choosing. The spike built both: the same 5,000-row
hand-rolled virtualized list with keyboard navigation and drag-to-reorder, judged by a human
driving both windows.

## Decision

Build the product on **Option A: a Tauri v2 host application with a Dioxus 0.7 WASM frontend**.
Decoding and audio output stay in Rust crates (`core`, `playback`) reached through Tauri commands;
the frontend never touches SQLite or an audio device.

Evidence from the spike:

- Both shells render a 5,000-row windowed list smoothly with keyboard nav and drag-reorder. No
  functional gap separates them; the differentiators are the boring tail and build friction.
- Tauri ships the OS-integration plugins this project needs anyway: single instance, window state,
  file associations, menus, sleep blocker (playback must not sleep the machine). Option B means
  hand-rolling every one of them on `wry`.
- The spike's measured costs against Tauri are real but small and one-time: a wasm frontend build
  step, two crates to keep in sync, and one IPC boundary.

## Known traps (must be carried into product code)

1. **Windows drag hijack.** Tauri's native file-drop handler swallows HTML5 drag events
   (tauri#15138); the same happens in Dioxus Desktop via wry (dioxus#3680). For any window that
   needs in-page drag-and-drop, set `"dragDropEnabled": false` in the Tauri window config. This
   also gives up native file-into-window drops — if the product wants "drop folders to add to
   library", that must go through Tauri's plugin API, not HTML5 DnD, or the flag must stay on and
   in-page reordering uses pointer events instead. Decide when Stage 5 starts.
2. **Scroll-into-view must move the DOM.** A reactive scroll-position signal alone never scrolls;
   capture the container's `MountedData` and call its `scroll()` API (browser clamps out-of-range
   offsets).
3. **Windowing is hand-rolled.** ~60 lines (absolute-positioned rows, `scroll` event → visible
   range). No maintenance-grade Dioxus virtualized-list library exists; the spike proved the
   hand-rolled version is smooth at 5,000 rows. Re-measure only if lists grow past ~50k rows.

## Alternatives rejected

- **Option B — Dioxus Desktop only.** Genuinely leaner to build (one `cargo build`, no IPC
  boundary) and it passed the spike, but every OS-integration piece (installer, associations,
  window state, sleep blocker, single instance) becomes hand-rolled on `wry`. Rejected on the
  integration tail, not on runtime behavior. Revisit only if Tauri's toolchain becomes a
  maintenance problem.
- **Fallback C — native toolkit (Slint, GTK4 + relm4).** Rejected earlier and by the spike: the
  hand-rolled list was fine in a webview, and a native toolkit hand-builds accessibility,
  drag-and-drop, and virtualization — the exact things the spike showed are cheap in a webview.
- **React/Electron or Tauri + React.** Abandoned when Dioxus was chosen as the UI framework: it
  keeps the whole stack Rust, matching the crate-layout decision, at the cost of the missing
  component ecosystem (mitigated by finding above: the needed pieces are small).

## Consequences

- `crates/app` becomes a Tauri host crate: `tauri.conf.json`, capabilities, command surface; the
  Dioxus frontend is a wasm crate built by `dx` before the host builds.
- Build scripts must encode the frontend-build-then-host-build order; CI starts here.
- The drag-hijack decision above is deferred to Stage 5 with the queue/playlist DnD work.
