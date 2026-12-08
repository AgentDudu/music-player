# ADR-007: List virtualization — hand-rolled windowing

Date: 2026-12-07
Status: Accepted
Related: ADR-005, ADR-006, `docs/spikes/shell-results.md`

## Decision

Virtualize long lists with a **hand-rolled windowed renderer**: a fixed-height spacer div sets the
scroll extent, the `scroll` event updates a visible-range signal, and only rows in
`first..last` (range ± overscan) are rendered as absolutely positioned elements. ~60 lines, no
dependency.

## Why

- The spike measured it: 5,000 rows, smooth scrolling and navigation in both shell options, with a
  header showing the rendered window (~40 rows). The exit criterion was "no jank"; it passed.
- No maintenance-grade Dioxus virtualized-list component exists (checked at decision time; the
  React-grade libraries the reference app uses have no Dioxus equivalents). A dependency here would
  be unmaintained code on day one.
- Fixed row height is a real constraint of music-list UIs (track/album/artist rows are uniform),
  which is what makes the simple version sufficient. Variable-height rows would need measurement
  and a different design — not a current need.

## Threshold for revisiting

Re-measure and reconsider a library or a smarter renderer when any of these appears: lists beyond
~50k rows, variable row heights, or jank on low-end hardware. The windowing code is isolated to
one component and replaceable without touching data flow.

## Alternatives rejected

- **A Dioxus virtualized-list crate.** None is maintained at the level the project needs; adopting
  an abandoned dependency is worse than 60 lines we own.
- **Render all rows (no windowing).** 5,000 DOM nodes is survivable but 50k+ libraries are not;
  the spike showed windowing costs almost nothing, so the lazy option is also the cheap one.

## Consequences

- Row components must not assume they are always mounted; selection and scroll position live in
  signals above the list.
- Keyboard scroll-into-view must call the real DOM scroll API on the container (ADR-005 trap 2),
  never just update state.