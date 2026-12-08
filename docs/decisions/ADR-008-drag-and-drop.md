# ADR-008: Drag-and-drop — HTML5 DnD in-page, native handlers off

Date: 2026-12-07
Status: Accepted
Related: ADR-005, `docs/spikes/shell-results.md`

## Decision

In-page reordering (track lists, queue, playlists) uses **HTML5 drag-and-drop events**, and the
Tauri window sets **`"dragDropEnabled": false`** so the native file-drop handler does not swallow
them.

## Why

- Both webview shells hijack HTML5 drag events while their native drop handler is installed —
  Tauri (tauri#15138) and Dioxus Desktop via wry (dioxus#3680) show the identical paradox: the
  browser reports "drop forbidden" for in-page drags. The spike confirmed both fixes work: the
  config flag for Tauri, `with_disable_drag_drop_handler(true)` for Dioxus Desktop.
- HTML5 DnD is already proven for row reordering in the spike (~40 lines: `draggable`,
  `dragstart`/`dragover`/`drop`), needs no dependency, and the reorder logic is plain list
  mutation in a signal.

## The trade being made

`dragDropEnabled: false` disables **native file-into-window drops**. If the product wants "drop
folders or files to add to the library", that must arrive through Tauri's file-plugin API instead
of HTML5 DnD — the two systems cannot coexist on one window. This is deferred to the playlist/DnD
work (Stage 5): decide there whether library import via drag matters enough to rebuild reordering
on pointer events, or whether plugin-based import is sufficient.

## Alternatives rejected

- **Pointer-event reordering (mouse down/move/up by hand).** Works everywhere with no config
  flags, but hand-builds drag visuals, auto-scroll near edges, and touch behavior — strictly more
  code than HTML5 DnD for the same result, and the hijack problem has a known one-line fix.
- **A DnD component library.** No maintained Dioxus equivalent exists (same finding as ADR-007);
  the spike's hand-rolled version is sufficient at this scale.

## Consequences

- Every Tauri window that hosts a reorderable list must carry `dragDropEnabled: false`; this lives
  in `tauri.conf.json`, so it survives frontend rebuilds but must be remembered for new windows.
- External file import design is an explicit open question for Stage 5, not an accident.
