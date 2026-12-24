# 0096 — A one-dimensional card wall: `tiles.attrs.min_column`

Status: **Accepted** (2026-12-24, implemented). Verified: `cargo test --workspace` green,
`extensions/devtools/build.sh` + `decoder.test.mjs` OK; Chromium probe under §Measured.

## Context

A card wall — equal columns that wrap when the container is narrow — is written all over CSS as

```css
display: grid;
gap: 1rem;
grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
```

Fluxen has two `tiles` shapes: a **1D list** (`d1`, items are ordinary nodes, laid out by flex with
`dir` + `wrap`) and a **2D grid** (`d2`, `fields` present, items are `entry` nodes projected into
field tracks with a header and rules). The 1D list can wrap, but its flex items are sized by
content; it cannot say "equal columns, each at least N wide". The 2D grid is a different data
shape (`entry` + `fields`) and cannot hold arbitrary card nodes. `frame` has a raw `grid` map, but
it is a data area, not a list: it has no list slot, keyed rows, templates or `window`/`step`.

So the common wall needs a raw CSS template today, even though it is one of the most repeated
layouts in an application. The field is worth naming; the tempting name `1.5d` is not.

## Decision

1. **It is still one dimension.** `1.5d` would name a dimension, but `d1`/`d2` in this vocabulary
   are the **data shape** (no fields vs fields), not a layout rank. A wall has no `entry`, no
   field projection and no header: it stays `tiles d1`, a list of arbitrary nodes. The new word is
   an arrangement of that list, not a third data shape.

2. **`TilesAttr.min_column: Option<String>`** (appended after `rules`), a CSS length. Present on a
   `tiles` without `fields` enables the wall. Absent stays off the wire. The value is written as
   the custom property `--tile-min-column` on the container; the component emits own token `wall`
   and takes the shared `grid` trait instead of `flex` + direction/wrap traits.

3. **The wall's CSS is the common declaration, with one safeguard:**

   ```css
   .tiles.d1.wall:not(.rot) {
       grid-template-columns: repeat(
           auto-fill,
           minmax(min(var(--tile-min-column, 100%), 100%), 1fr)
       );
   }
   ```

   `min(..., 100%)` prevents a column from overflowing a container narrower than the declared
   minimum. `auto-fill` keeps every column equal, including a partial last row (empty cells stay at
   the end); a wall that wants to stretch its last row or size cards by content keeps using the
   existing flex `d1` (`dir: row` + `wrap`). Row heights stretch by default; the shared alignment
   traits (`ac-*` / `ai-*` / `jc-*` / `ji-*`) still apply, and the gap is the existing `gap-*`
   trait. `.rot` (window size 1) keeps its one-cell stack instead of getting auto columns.

4. **Contradictory combinations are refused at load** by `min_column_conflict` in
   `stage/src/proto.rs`: an empty `min_column`; non-empty `fields` (2D wins by being a different
   data shape, so it is refused with this field); a `dir` other than `row`; or a `wrap` other than
   `wrap`. The wall flows row-major with its own rows; no second axis or reverse spelling is
   invented here. Direct JSON frames that bypass stage still render (fields wins; a bad dir/wrap
   is ignored with a warning) rather than blanking the page.

5. **Wire cost is one optional bit.** `min_column` is the tenth optional field of `TilesAttr`; the
   presence bitmap already has two bytes, so its width does not move. The field still changes the
   action schema: `content::PROTOCOL_VERSION` goes 12 → 13 (ADR 0084), the DevTools decoder wasm is
   rebuilt, and downstream hosts re-sync schema/SDK and `bindings/acc-py` after the next release.

### Rejected alternatives

- **`1.5d` as a third dimension token.** It would make readers think there is a third data shape;
  `fields` is what separates `d1` from `d2`, and this field does not touch it.
- **Reusing `frame` + `attrs.grid`.** A list needs rows with identity, append/remove, templates and
  windows; wrapping `tiles` in a `frame` would copy that machinery and add a wrapper.
- **`auto_fill` as the attribute name.** That names a CSS keyword rather than the thing the frame
  knows: the minimum column width. `min_column` reads as the number that will appear in
  `minmax(min(<value>, 100%), 1fr)`.
- **A `wrap: wall` value.** `wrap` says how lines wrap, not how a column track is sized; overloading
  it would make `wrap-reverse` and `nowrap` ambiguous. A separate field keeps `dir`/`wrap` untouched.

## Measured

Filled from the Chromium probe of `examples/yaml/32.tiles-wall.yaml` (stage :3133, trunk release
dist):

- five cards with `min_column: 14rem` in the demo frame: computed `display: grid`; at a 1100px
  frame width, three equal tracks of 346.66px, cards A–C on the first row and D/E on the second,
  the last cell empty; computed gap 20px from `gap-xl` (1rem at the default root size).
- class string is `--tiles-- tiles d1 wall _ grid __ gap-xl`; inline style carries
  `--tile-min-column: 14rem;`; no `flex` or `col` trait is emitted.
- narrow container: at 180px frame width (160px content), one track of 160px,
  `scrollWidth == clientWidth` (no horizontal overflow).
- a `window: {size: 1}` wall emits `tiles d1 wall window rot _ grid __`, keeps `display: grid`
  with one 1080px column and the two `.slide` wrappers (`off` / `active`) rather than auto columns.
