# ADR-006: UI framework — Dioxus 0.7

Date: 2026-12-07
Status: Accepted
Related: ADR-005 (shell), `docs/spikes/shell-results.md`

## Decision

Build the UI in **Dioxus 0.7** (signals, function components, plain CSS), compiled to WASM and
hosted in the Tauri v2 window chosen in ADR-005.

## Why

- The whole stack stays Rust: the same language as `core` and `playback`, matching the crate-layout
  decision. Types and test habits carry across the IPC boundary.
- Dioxus is the closest thing to React in the Rust world (hooks, components, props), so the
  plan's UI patterns transfer, and its CSS story is plain CSS.
- The spike proved the two things the project actually needs from a UI framework — a smooth
  5,000-row windowed list and drag-to-reorder — with ~150 lines of hand-written code and no
  component library.

## Alternatives rejected

- **React + Tauri.** The mature ecosystem (virtualized lists, DnD libraries) is real, but it puts
  a JavaScript codebase next to the Rust one for UI logic the plan wants in Rust, and doubles the
  toolchain. Rejected on stack cohesion, not capability.
- **Leptos / Yew / Sycamore.** Comparable React-alikes for the WASM target. Dioxus was chosen for
  its first-party desktop story (the same components ran natively in the Option B spike, which made
  the shell comparison cheap) and its larger activity signal at decision time. None of the three
  offers anything the spike showed we need; revisiting costs little because the UI is hand-rolled.
- **Native GUI toolkits (Slint, egui, GTK4 + relm4).** Covered by fallback C in ADR-005: they
  hand-build accessibility, DnD, and virtualization — exactly what the spike showed is cheap in a
  webview.

## Consequences

- Frontend is a wasm crate; `dx build` must run before the Tauri host build. CI and build scripts
  encode that order.
- No component library is vendored. When a real need appears (tree views, context menus), evaluate
  then — the plan already assumes hand-rolling until measured otherwise.
