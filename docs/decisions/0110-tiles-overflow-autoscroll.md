# 0110 — Tiles scrolls along its own flow axis

Status: **Accepted** (2026-12-29). Amends ADR 0098 (overflow model) and ADR 0099 (decision 6,
scrollbars as CSS-only surface).

## Context

ADR 0098/0099 separated geometry overflow (`grow` / `wrap` / `wrap-reverse` / `stack`) from a
scroll viewport and left scrolling to generic `.scrolly` / `.scrollx` traits. In practice a
`tiles` with a bounded container clipped its content until the author added another CSS class,
even though the node already knows its item axis and its `overflow` mode. Setting `overflow`
was therefore not enough to make the list usable: one intent required a parameter plus CSS
micro-tuning.

## Decision

A `tiles` node is its own scroll viewport on the axis its items flow on. The renderer sets
`overflow-y: auto` or `overflow-x: auto` from the effective shape and direction; no
`.scrolly` / `.scrollx` class is needed on the node. `tiles` also takes `min-width: 0` and
`min-height: 0` so a flex/grid parent can bound it.

- 1D `dir: col*` (default) with `grow` → `overflow-y: auto`.
- 1D `dir: row*` with `grow` → `overflow-x: auto`.
- 1D card wall (`min_column` + `overflow: wrap`) → `overflow-y: auto`.
- 1D `overflow: wrap` / `wrap-reverse` with `dir: col*` → `overflow-x: auto`; with
  `dir: row*` → `overflow-y: auto` (lines run on the cross axis).
- 1D `overflow: stack` → `overflow: auto` (the axis switches at the breakpoint).
- 2D grid (`fields`) with `dir: col*` → `overflow-y: auto`; with `dir: row*` →
  `overflow-x: auto`.

`overflow: auto` only shows a scrollbar when the parent actually bounds the node and the
content exceeds it; the geometry field `attrs.overflow` keeps its existing meaning and values.
No wire field changes and no protocol bump. `scrolly` / `scrollx` remain available generic
traits for frames and for product CSS that explicitly wants to override the tiles viewport
(for example `overflow: visible`).

## Consequences

- `attrs.follow` works on a bounded `tiles` without adding a scroll class.
- ADR 0099 decision 6 is amended: scrollbars are still a CSS surface, but `tiles` owns its
  viewport automatically instead of delegating that to a separate user-written class.
- `examples/yaml/43.glyph-gallery.yaml` uses only `overflow: wrap`, `min_column`, and a
  bounded root; the card wall scrolls on its own.
