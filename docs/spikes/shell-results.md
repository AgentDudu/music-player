# Shell spike results

Two minimal windows rendering the same workload: a hand-rolled virtualized list of 5,000 synthetic
rows with keyboard navigation (↑/↓, Home, End) and drag-to-reorder. No product code; both spikes
are throwaway.

| | Option A: Tauri v2 + Dioxus WASM (`spikes/shell-tauri/`) | Option B: Dioxus Desktop (`spikes/shell-desktop/`) |
|---|---|---|
| Dioxus version | 0.7.10 frontend (wasm), Tauri 2 | 0.7.10, native binary |
| Build steps | `dx build --release` (wasm, ~2 min cold) then `cargo build` in `src-tauri/` | one `cargo build` |
| Build friction | Handcrafted ICO rejected by RC.EXE — had to pull the official template icon; two crates and a wasm toolchain to keep in sync | none |
| 5,000-row windowed list | Smooth; header shows the rendered window range over 5,000 | Smooth; same |
| Keyboard nav | Works after the scroll fix (below) | Works after the scroll fix (below) |
| Drag-to-reorder | **Broken by default** — Tauri's native file-drop handler swallows HTML5 drag events (tauri#15138). Fixed with `"dragDropEnabled": false` in `tauri.conf.json` (a config change) | **Broken by default** — same hijack via wry (dioxus#3680). Fixed with `.with_disable_drag_drop_handler(true)` in code |

## Findings that changed the decision

1. **Virtualization is not the differentiator.** A hand-rolled ~40-row window over 5,000 absolute-
   positioned rows is smooth in both shells. The plan's worry about missing React-grade list
   components is real but affordable: ~60 lines of windowing code, no library.
2. **Both webview shells have the same Windows drag-hijack trap.** HTML5 drag events never reach
   the page while the native drop handler is installed. The fixes differ only in where they live:
   Tauri — a config flag; Dioxus Desktop — a builder call in `main()`. Neither is a reason to
   reject either shell, but product code must remember it or drag-and-drop silently dies on
   Windows.
3. **Scroll-into-view must move the real DOM.** Driving a `scroll_top` signal alone never scrolls
   anything; the first Tauri test showed Home/End selecting rows that were off-screen. Fixed by
   capturing the container's `MountedData` on mount and calling its `scroll()` API on selection
   change (browser clamps past-the-end offsets, and the resulting scroll event feeds the
   windowing signal). This is Dioxus-framework knowledge, shell-independent.
4. **OS-integration tail is untouched by the spike but decides the default.** Tauri ships plugins
   for single-instance, window state, file associations, menus, and sleep blockers; Dioxus Desktop
   makes us hand-roll all of them. The spike found no functional gap that flips that balance.

## Verdict

Both shells pass. Option A (Tauri v2 + Dioxus WASM) is chosen for the product — the spike's only
costs against it were build friction, while its benefits (installer, OS integration plugins) are
the parts this project would otherwise hand-build. Recorded as ADR-005.

## Reproduction

```
# Option B
cargo run --manifest-path spikes/shell-desktop/Cargo.toml

# Option A (frontend wasm first, then the Tauri host)
cd spikes/shell-tauri/frontend && dx build --release
cargo run --manifest-path spikes/shell-tauri/src-tauri/Cargo.toml
```

Test script, both windows: arrow keys / Home / End navigate with the selection always visible;
fast scrolling stays smooth with the header showing a ~40-row window; dragging a row onto another
reorders the list.