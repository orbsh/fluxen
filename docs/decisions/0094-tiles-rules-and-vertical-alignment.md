# 0094 — Table rules and vertical alignment in 2D `tiles`

Status: **Accepted** (2026-12-24, implemented). Verified: `cargo test --workspace` green (55 test
targets, 0 failed), `extensions/devtools/build.sh` + `decoder.test.mjs` OK; Chromium probes under
§Measured.

## Context

A two-dimensional `tiles` (one with `attrs.fields`) is a grid: the container owns the field tracks,
each entry and the header are `subgrid` rows (ADR 0031 §4, ADR 0035). Its inner borders did not
line up, for two independent reasons measured on a 600 px table:

1. **Horizontal rules were drawn per cell, but the column gap belongs to the container.** Every
   `.tiles-cell` carried `border-bottom: 0.05em solid var(--border-color)` and `.tiles.d2` set
   `column-gap: 0.5em`; a cell stops at its track edge, so every horizontal line broke into
   segments with 9.5 px holes between columns. Header cells had the same break.
2. **`Field.align` shrank the cell box.** `justify-self: center|end` sized the grid item to its
   content: on the same table the right-aligned cell measured 19.13 px wide inside a 120 px track,
   so its bottom border drew 19.13 px.

Beyond the misalignment: there were no vertical rules and no outer border at all, horizontal
alignment ignored header cells (`text-align: left` was hard-coded), and vertical alignment was a
fixed `.tiles-row { align-items: center }` with no per-field control.

The two CSS techniques suggested for grid gaps do not fit this structure. Background gradients on
the container need equal track widths and a known row count; fluxen tracks are arbitrary per-field
CSS sizes (`minmax(0,1fr) 6rem auto`) and rows are dynamic list items, and a container background
paints under opaque cells. Per-cell `outline` plus `overflow: hidden` clips outer edges in half
instead of omitting them, overlaps outlines across a zero row gap, and clips focus rings and
shadows inside the table. Only the principle carries over: a rule belongs to the structure that
spans the gap, never to a content-sized box.

## Decision

```yaml
attrs:
  rules: [outer-horizontal, outer-vertical, inner-horizontal, inner-vertical]  # any subset; absent/[] = none
  fields:
  - {key: num, width: 6rem, align: end, valign: center}
```

1. **`TilesAttr.rules: Option<Vec<Rule>>`** — a closed set of four words, any subset (16
   combinations), order insignificant. Physical screen orientation: `outer-horizontal` is the top
   and bottom edge, `outer-vertical` the left and right edge, `inner-horizontal` the boundary
   between adjacent rows, `inner-vertical` the boundary between adjacent fields. Absent or `[]`
   draws nothing; there is no implicit line. Under `dir: row*` the table is transposed and the
   words keep their screen meaning: horizontal rules separate field rows, vertical rules separate
   entry columns.
2. **Rules are drawn on structural boxes, not content boxes.** The entry-axis boundary (a
   horizontal rule in `dir: col*`, a vertical one in `dir: row*`) is a border on the row/entry box
   (`.tiles-row`, `.tiles-head`/`.tiles-hlayer`), which spans the whole cross axis — continuous
   across the field gap. The field-axis boundary is a 1 px pseudo-element (`::before`) centred in
   the container gap — a cell box stops at its track edge. Outer rules are borders on the
   container. Stroke: body rules `0.05em solid var(--border-color)`, the header's boundary line
   `0.1em solid var(--fg)` (its group/leaf layer line stays light).
3. **The header's strong line is an inner rule of the entry axis** — `inner-horizontal` in
   `dir: col*`, `inner-vertical` in `dir: row*`. It is drawn where the leaf layer faces the entries.
   When `wrap-reverse` — or a reversed direction, which lays the header out last too — moves the
   header to the far side, the grid order of the layers flips and the strong boundary moves to the
   layer's other edge; the group layer stays outermost. With no inner rule there is no header line.
4. **Each header layer is its own box** (`.tiles-hlayer` inside `.tiles-head`): a line between two
   header layers is continuous across the column gaps only when it lives on a box that spans them.
   `head_view` emits one `.tiles-hlayer.group` when `layers: 2` and one `.tiles-hlayer.leaf`.
   A column rule does not run through a spanning group cell: a span has no internal boundary in the
   DOM; the boundary appears in the leaf layer and the body.
5. **Alignment lives inside a full-track cell.** `.tiles-cell` always fills its field track; no
   `justify-self` shrinks it. `Field.align` (horizontal, existing; absent = `start`) and a new
   `Field.valign: start | center | end` (vertical; absent = `center`, matching the old row centering)
   become own class tokens (`align-end`, `valign-center`) on the cell, and CSS places the content
   inside it (column flex + `text-align`). Header leaf cells carry and follow the field's tokens;
   spanning group cells keep the start alignment.
6. **Class tokens (ADR 0091/0093).** Rules are own semantic tokens on the tiles root in declaration
   order: `rules-outer-horizontal`, `rules-outer-vertical`, `rules-inner-horizontal`,
   `rules-inner-vertical`. Cells and leaf header cells carry `align-*` / `valign-*`. Inline styles
   are gone.
7. **Wire cost.** `TilesAttr` had exactly eight optional fields (one-byte presence bitmap); `rules`
   is the ninth, widening that bitmap to two bytes for every tiles frame. `Field.valign` is the
   fifth optional (still one byte). Both change the binary wire shape: `content::PROTOCOL_VERSION`
   11 → 12, `extensions/devtools/acc_decoder.wasm` rebuilt, and reflux must re-sync its schema/SDK
   and `bindings/acc-py` after the release.
8. **Examples.** `examples/yaml/06.table.yaml` gains `rules: [inner-horizontal]` to keep its look
   (header rule + row separators, now continuous); new `examples/yaml/31.table-rules.yaml` shows all
   four rules with `dir: col` and `dir: row`, and `valign`/`align` combinations.

## Why Not

- **Container background gradients / per-cell `outline` + `overflow: hidden`** — rejected above
  (arbitrary tracks, dynamic rows, clipping).
- **Class-only rules (`attrs.class: [rules-…]`)** — rules are component state on the wire, not a
  consumer class: producers choose variants through typed attrs (ADR 0093 owns the own-word region).
- **Table-level alignment defaults** — alignment belongs to the field (the track's owner) and
  already existed as `Field.align`; a table-level copy would be a second source that can disagree
  with the field.
- **Shrinking cells to align content (old `justify-self`)** — alignment must not change the box a
  rule is drawn on; the box is the track.

## Consequences

- Every tiles frame's binary encoding grows by one presence byte; protocol version 12. Devtools
  decoder/extension rebuilt; reflux schema regeneration and `_acc.so` rebuild follow the release.
- The default look changes: a table with no `rules` draws no row/header lines (cells are plain).
  `06.table.yaml` names `[inner-horizontal]` to keep its previous appearance.
- Header cells are wrapped in `.tiles-hlayer` (group/leaf) instead of sitting directly in
  `.tiles-head`; selectors styling header cells use `.tiles-head .tiles-hcell` or the header hook.
- Fields no longer emit inline `justify-self`; every `.tiles-cell`/leaf header cell carries
  `align-*` and `valign-*` tokens.

## Measured (Chromium probes, stage :3113, trunk release dist)

`t1` — `dir: col`, all four rules, header, fields `[a 6rem align:end valign:start, b 6rem
align:center valign:center, c valign:end]`:

- container 431.2×227, borders 2 px (`--fg`) on all four sides; header leaf layer 48 px
  with `border-bottom: 2px solid` `--fg`; second `.tiles-row` `border-top: 1px solid` `--fg` (first
  row none); header/body lines span the full 429.2 px inner width.
- cells are 120 / 120 / 169.2 px wide — equal to their tracks even with `align: end` (the old
  19.13 px shrink is gone); `align-end` content right edge 295.4 = cell right edge, `align-center`
  content centre 365.4 = cell centre; `valign-start` content top 67 (cell top 59 + 8 px padding),
  `valign-center` content top 101 (cell 59..181, 38 px tall content centred at 120).
- `::before` column rule on cell 2: 1 px × cell height (`--fg`), `left: -5.5px` in the 10 px
  column gap (track 1 ends 260.4, track 2 starts 270.4, line 264.9..265.9 = gap centre); header
  leaf cells carry the same rule.

`t2` — `dir: row`, all four rules, header + two entries, 3 columns of 143.1 px:
header leaf layer `border-right: 2px solid --fg`; second entry `border-left: 1px solid --fg`; field
row boundary is `border-top: 1px --fg` on the second cell of each entry and on the second leaf header cell
(y 293, continuous across entries); cells fill 143.1×55 px boxes.

`t3` — two-layer header (`price/retail`, `price/list`), `rules: [outer-vertical, inner-horizontal]`:
container `border-left/right: 2px` (`--fg`); group layer `border-bottom: 1px` (y 349+47), leaf
layer `border-bottom: 2px` (y 406+48); header 250 px wide = tracks 120+120+gap 10.

`w1` — `dir: col`, `wrap: wrap-reverse`, `rules: [outer-horizontal, inner-horizontal]`, 2-layer
header: entries first, header at y 120..225 with leaf layer on top (`border-top: 2px --fg`) and
group layer below (`border-top: 1px`); row 2 `border-top: 1px`; container top/bottom 2 px
(`--fg`).

`w2` — `dir: row`, `wrap: wrap-reverse`, `rules: [outer-vertical, inner-vertical]`: entries left,
header at x 424.7..494 with leaf layer left (`border-left: 2px --fg`) and group right
(`border-left: 1px`); second entry `border-left: 1px`; container left/right 2 px (`--fg`).

Combinations: `w3` `rules: [outer-horizontal]` → only container top/bottom 2 px (`--fg`), no header/row/cell
rule; `w4` `rules: [inner-vertical]` (col) → only the `::before` column rule, no header line;
`w5` `rules: [inner-vertical]` (row) → header `border-right: 2px` + second entry `border-left: 1px`;
`t4` no rules → every border 0 and no `::before`. Reversed directions (`col-reverse`,
`row-reverse`) place the header at the bottom/right with the strong boundary on its body-facing edge
(`border-top: 2px` / `border-left: 2px`). Zero console errors; `FAILED: none`.
