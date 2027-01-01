# 0099 — Tiles wire axes: overflow, header side, follow

Status: **Accepted** (2026-12-24). Implements ADR 0098's model in concrete fields. Amended by
ADR 0100 (built-in window indicator) and ADR 0110 (tiles scrolls automatically on its flow axis). Protocol 17: this ADR first landed as protocol 15 with the
axis-switch value named `rotate`; the value was renamed to `stack` before release (protocol 16 was
the indicator round, 17 is the rename), with no `rotate` alias kept.

## Context

ADR 0098 separated overflow into orthogonal axes and left concrete wire names to a follow-up. The
old `TilesAttr.wrap` carried two different things: 1D line wrapping and the 2D header's side
(`wrap-reverse` moved the header below/right). `min_column` was an ad-hoc 1D wall field, and
tail-follow was an implicit side effect of `window` being absent. This ADR makes those fields say
what they mean.

## Decision

1. **Replace `wrap` with `overflow`.** `TilesAttr.overflow` is a closed enum:

       wrap | wrap-reverse | grow | stack

   - `wrap` — cross-axis expansion (new lines); `wrap-reverse` mirrors the lines.
   - `grow` — main-axis expansion: no wrap; the layout keeps one line and grows along the main
     axis; a host/parent scroll or clip trait decides how the larger extent is seen.
   - `stack` — axis-switch expansion. Currently for a 1D list whose `dir` is `row` or
     `row-reverse`: when the tile's inline size is below the CSS breakpoint (default `24rem`,
     written in `component.css`), its direct items take a full line, stacking along the other
     axis. A `dir` of `col*` with `stack` is refused at load. (Renamed from `rotate` before
     release: `rotate` borrowed CSS transform vocabulary and misdescribed the layout; `stack`
     names the actual result.)
   - Absent default is `grow` for both shapes: a list grows along its main axis unless it says
     otherwise. A 1D list uses `wrap` explicitly when lines should be added on the cross axis. A
     2D grid accepts only `overflow: grow` (or absent); `wrap`, `wrap-reverse` and `stack` are
     refused at load because entries already span their grid tracks. The old `attrs.wrap` key is
     retired and refused at load, with the replacement named in the error.

2. **`min_column` is a parameter of the cross-axis wrap, not an overflow mode.** It stays
   `TilesAttr.min_column` (a CSS length) but is valid only for a 1D list whose `overflow` is
   `wrap` and whose `dir` is absent or `row`. It turns that wrap into the equal-column wall
   (`repeat(auto-fill, minmax(min(value, 100%), 1fr))`); the renderer emits the own token `wall`
   and the shared `grid` trait instead of `flex`/`wrap`. It is refused with `fields`, a non-`row`
   `dir`, or any overflow other than `wrap`.

3. **Header side is its own field.** `Header.side: start | end` (default `start`, absent stays off
   the wire) places the header at the start/end of the field axis. `wrap-reverse` no longer moves
   the header; in 2D grids `wrap` is not a geometry mode at all. The renderer emits the own token
   `head-end` when `side: end`; `component.css` moves the header and flips its header layers for
   `head-end` instead of `wrap-reverse`. Existing `dir: *-reverse` behaviour stays with `dir`.

4. **Capacity and advance keep their names.** `window: {size: N}` stays the capacity axis (all
   items when absent; N blocks by item key; `N = 1` is the one-block/carousel case, `N > 1` is a
   multi-block window). `step: {timer: ms} | {slot: name}` stays the advance axis, requiring a
   window; it still names what advances the window, not how large it is. No wire rename is spent
   on words that are already separate.

5. **Tail-follow becomes an explicit automatic policy.** `TilesAttr.follow: Option<bool>` (absent
   means `true`, stays off the wire) controls the automatic tail follow that previously ran
   whenever `window` was absent. `follow: false` disables it. It applies only when there is no
   window and the element is actually a scrolling viewport; it is not tied to overflow geometry.
   `step.timer` remains the automatic carousel advance (window + advance), and `rot` remains the
   presentation token for `window = 1` in a 1D list, not a separate overflow value.

   **Amendment (2027-01-01):** a freshly mounted follow viewport opens at the tail
   (`atTail = true`), so a page redraw that swaps the list (for example switching conversation in
   the chat sidebar) lands at the bottom instead of initializing from `scrollTop = 0` and treating
   the new list as "the reader left the tail". Updates within a mounted viewport (append, growth,
   single-row replacement) still preserve the reader's scroll position.

6. **State display stays outside the wire in this round.** `tiles` adds no scrollbar or
   indicator/arrow field: scrollbars belong to CSS and page/host UI, and no current tiles feature
   paints a pager indicator. Amended by ADR 0110: `tiles` owns its scroll viewport automatically
   on its flow axis, so no extra `.scrolly` / `.scrollx` class is needed; `overflow` still names
   only geometry.

   **Amended (2026-12-24, ADR 0100):** a windowed `tiles` now adds the optional `indicator:
   top|bottom|left|right` field and paints built-in pager dots; scroll viewports still use the
   native scrollbar, and outbound state publication remains outside the wire.

7. **Wire and migration.** `TilesAttr` gains `overflow`, `follow`, and `Header.side` (all optional;
   default absent); `wrap` is removed. `content::PROTOCOL_VERSION` goes 14 → 15. The DevTools
   decoder wasm, schema, SDKs and downstream schema copies rebuild in the same round. Examples
   move `22.directions.yaml`'s `wrap: nowrap` → `overflow: grow` and `wrap: wrap-reverse` →
   `overflow: wrap-reverse`; `32.tiles-wall.yaml` spells `overflow: wrap` beside `min_column`.
   `doc` and `llms` examples use the new names.

8. **Dispatch table; contradictions are refused at load.** The allowed combinations are explicit
   (the renderer still warns and falls back for frames that bypass stage):

   | field / condition | allowed | refused at load |
   | --- | --- | --- |
   | `fields` + data shape | 2D grid (`entry` rows, field tracks) | `fields: []` counts as absent |
   | `overflow` on d1 | `wrap`, `wrap-reverse`, `grow`, `stack` (absent = `grow`) | `stack` unless `dir` is `row` / `row-reverse` |
   | `overflow` on d2 | absent or `grow` | `wrap`, `wrap-reverse`, `stack` |
   | `min_column` | d1 + `overflow: wrap` + `dir` absent/`row` | `fields`, non-`row` `dir`, other/absent `overflow`, empty string |
   | `header` / `rules` | d2 with non-empty `fields` | d1 (no fields), header without fields, rules without fields |
   | `header.side` | `start` / `end` with a header | anything else (decode), side without header |
   | `window` | absent, or `{size: N}`, N ≥ 1 | `size: 0` at decode |
   | `step` | `{timer}` or `{slot}` with `window` | `step` without `window` |
   | `follow` | only without `window`; absent = `true` | explicit `follow` with `window` |
   | `overflow` + `window` | independent: geometry and capacity compose | — |
   | `indicator` | absent/bottom/top/left/right with `window` | any value without `window`, unknown word |
   | `rot` token | derived: `window: {size: 1}` on d1 | not a wire field |

### Rejected alternatives

- **Keep `wrap` and add `overflow` beside it.** Two ways to say the same geometry axis; the old
  key would keep carrying the 2D header-side meaning.
- **Use a separate `wall` overflow value.** The wall is the `wrap` cross-axis arrangement with an
  equal-column width parameter; `min_column` stays that parameter, not a fourth spill mode.
- **Make `step` move by a page/block instead of by one key.** That is a different advance unit;
  the current slot already names a first key and a timer moves one key per tick, so a separate
  step amount is not invented here.
- **Add `indicator` / `scrollbar` fields now.** There is no tiles renderer behaviour behind them;
  state display stays a CSS/host surface.
- **Keep tail-follow implicit.** It couples an automatic policy to the absence of `window` and
  cannot be turned off for a scrolling list.

## Consequences

- `attrs.wrap` no longer decodes; projects migrate `wrap: wrap` → `overflow: wrap` (or omit for 1D
  default), `wrap: nowrap` → `overflow: grow`, `wrap: wrap-reverse` → `overflow: wrap-reverse`
  (and in 2D use `header.side: end` when the header was moved).
- Protocol 15 changes the `TilesAttr` schema and accrete wire shape; built examples and downstream
  schema/SDK copies move with it.
- The stack CSS breakpoint is fixed at `24rem` in this round; a page can override the rule in its
  own stylesheet. The classification remains the reference if the threshold later becomes a
  parameter.
- Tail-follow can now be disabled on a `tiles` without a window by `follow: false`; existing
  frames keep following by default.
