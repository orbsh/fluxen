# 0053 — Bars of several series are one layer: grouping and stacking belong to the chart, the corner belongs to the series

Status: **Accepted** (2026-11-26, implemented; measured in a clean room).

## The problem

Two things were found the same day, with one root:

1. **When two series are both drawn as `interval`, the chart shows "one bar".** The flattening
   layer splits each series into a child (ADR 0051 §4), each child draws its own bars, and at the
   same `x` they land straight on top of each other. G2's grouping (`dodgeX`) and stacking
   (`stackY`) are both a **layer's** `transform`, separating side by side or one above the other
   through a grouping channel inside the layer; a child carries one series, so that channel does
   not exist, and neither side-by-side nor stacked is possible.
2. **A polyline has straight segments only.** G2 ships `style.shape` (`smooth` / `vh` / `hv` /
   `hvh`) and the module wrote it nowhere, so the panel had no place to say "is this line round".

## The decision

1. **When every visible series is `interval` and there are at least two, fold back into one
   layer.** That layer is one `interval` child: the data is the series' rows concatenated (each row
   carrying its series' name, `encode.color` pointing at that field), and `transform` has one
   entry — grouping uses `dodgeX`, stacking uses `stackY`. Colour goes through that layer's
   `scale.color` (`domain` = the visible series' names, `range` = the colour chosen in each panel);
   hiding is still "take those rows out", the same road as filtering `data` in layer mode
   (ADR 0051 §6).
2. **A mixed chart does not fold.** The criterion is "all of them are `interval`", and one line or
   one area is enough to veto it: shape is written per series on each child's `type`, and folding
   into one layer leaves a single `type`. When it cannot fold it goes back to the old overlapping
   children — not perfect, but the only shape that keeps both shapes at once.
3. **Grouping / stacking is chart-level**, on the same level as the coordinate: a second 20px
   button at the top right, its icon the current state (two side by side / one in two segments), a
   click switches, grouping by default. It appears only when folding is possible — one bar has no
   grouping to speak of, and a bar-plus-line chart has no stacking answer. Shape, colour and corner
   stay series-level, the entry point stays in that series' swatch (the division in ADR 0051 §3 and
   §8 is unchanged).
4. **The corner is series-level.** A `line` / `area` panel gains one row, "corner / smooth"; smooth
   writes `style.shape = "smooth"`, corner writes nothing (straight segments are G2's default). So
   two lines can be one round and one not. `vh` / `hv` / `hvh` do not enter the panel: those are
   step semantics, a different question from "is it round".
5. **The coordinate is written out every time, `cartesian` included.** `options()` patches the old
   tree with the new spec, and deleting the `coordinate` node says nothing at all, leaving the old
   coordinate in place — so "switch back to flat Cartesian" once failed for a whole round. Now
   `root.coordinate = { type: … }` is written unconditionally.

## Consequences

- In a bar chart "one child per series" does not hold: the shape is one per whole layer, so a
  chart cannot be half bars and half something else (exactly point 2). The legend still has one
  item per series, and colours are still remembered one by one.
- Folding happens over the **visible** series only: after hiding one, the rest are still all
  `interval` and it still folds; hiding down to one falls back to a single layer with a single
  series, `transform` is no longer written and the button disappears.
- The stack / group choice is not reset by a frame, the same boundary as coordinate, hiding and
  colour: the reader's gestures, no uplink (ADR 0032 §2, ADR 0051 §7).
- Side by side, the two bars of one year take half the width each, and the gap is computed by G2's
  band scale; bars too thin is G2's business, the module does not add a minimum width.
- Smoothing changes the line's shape only, not the data points: `smooth` is G2's curve
  interpolation, and the reader sees the same year at the same income, only the stretch in between
  goes along a curve.
- After folding back into one layer, `scale.color`'s `domain` is the visible series' names —
  hiding a series makes G2 re-assign the default colours, unless that series has a chosen colour
  (chosen ones live in `item.color` and follow the series). This is the cost of "colour belongs to
  the series", accepted.

## Against the earlier proposal

ADR 0051's model is "one child per series", so shape and colour each belong to their own and can be
changed row by row. That model is right for lines and points, and it missed one thing for bars:
side-by-side and stacked bars are a relation **between** series, and "each series' own child" holds
no relation between series. The fix is not to overturn the model but to give it one special case:
**when all of them are bars, they were one layer to begin with — fold back.** The criterion and the
cost are written above; the other shapes still go by 0051.
