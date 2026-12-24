# 0098 — Overflow is a set of orthogonal axes, not one mode

Status: **Accepted** (2026-12-24). Classification recorded; the `tiles` refactor is implemented by ADR 0099.

## Context

Overflow has been discussed as one bucket ("wrap", "window", "rotate", "carousel"), which mixes
different questions: how a layout grows, how a viewport exposes a larger layout, how many items are
on stage, who advances them, what happens automatically, and what state is shown. The `tiles` model
carries some of these under `dir` / `wrap` / `window` / `step` / `min_column`, but their meanings
change with the data shape and the remaining concerns have no home. The classification below is
about concepts first; whether an implementation uses CSS, container queries or JS is a separate
question.

`frame` remains the simple general layout container: `flex` / `grid` traits, plus simple scroll
traits such as `.scrolly`. It does not normally carry large data, and overflow is not its regular
concern. `tiles` is the default for large data and complex layouts, including two-dimensional
layouts; overflow handling is one of its core scenarios. Rotate is allowed to be a `frame` trait in
principle, but the layering cost matters (see decision 2).

## Decision

### 1. Overflow classification

Classify independently along these axes; do not collapse them into one enum or one component mode.

1. **Geometry overflow** — what the layout does when content does not fit.
   - **Cross-axis expansion (wrap):** keep the main axis and add lines on the cross axis.
     `wrap-reverse` is the mirror of those lines.
   - **Main-axis expansion (grow):** keep one line and let the area grow along the main axis.
     It may be clipped or exposed through a scroll viewport.
   - **Axis-switch expansion (rotate):** when the available horizontal room is insufficient, switch
     the main and cross roles (row becomes column, or the reverse).
   - Other escapes exist in general UI (shrink/scale, collapse into an overflow menu), but they are
     not part of fluxen's current model.

2. **Viewport / sliding** — the layout extent stays, and a viewport with an offset exposes it
   (for example `scrollx` / `scrolly`). Sliding is not a growth axis; it pairs with main-axis
   expansion. A scrollbar is state display, not the sliding behaviour itself.

3. **Item capacity (window)** — how many items are on stage at once: all items, or a window of
   `N` blocks. The unit is the item/block key, not a physical CSS row; in a two-dimensional `tiles`
   one entry with nested entries may draw several rows but remains one key. `N = 1` is one block
   (the carousel case); `N > 1` is one window holding multiple blocks. Window is capacity, not
   advance.

4. **Advance** — who moves the window: none, a timer, or an external slot. It is independent of
   capacity. State the advance unit explicitly; the current timer moves one item key per tick, while
   a slot names the first key directly. A window's size is the number of blocks on stage, not the
   number of steps.

5. **Automatic overflow handling** — reactions to growth or overflow: following the tail when a
   scrollable region grows, or automatic carousel advance. These are automatic policies, not layout
   modes; a carousel is the combination of a one-block window, advance, and presentation.

6. **State display** — scrollbar, page/carousel indicator, arrows. These display state and do not
   decide layout, capacity or advance.

A correct classification is orthogonal and complete enough that each concern has one place. It
should be easy to read and to generate from: one concept per axis, no hidden coupling, and no
naming by implementation technique.

### 2. Boundary between `frame` and `tiles`

`frame` keeps the plain inline layout as a single flex/grid box (`div.frame` with direct children);
it is the general simple container and does not acquire large-data or overflow machinery. Its
existing `open` / anchor / viewport paths already add wrappers for visibility and top-layer
behaviour; those wrappers are not a layout-query layer.

A true container-query rotate cannot style the container itself: it needs a measured container
ancestor and a layout element underneath. A plain single-layer frame has nowhere to put both
without adding a wrapper to every frame. Therefore:

- do not add a universal wrapper to plain frames just to make rotate a generic trait;
- rotate may be used where an existing outer layout box can be the container (for example an input
  field's box around its template), or where a frame is deliberately composed inside another
  container;
- without such a wrapper, a single-layer frame can offer wrap/basis or grid auto-fit behaviour, but
  that is cross-axis expansion, not true axis-switch rotation;
- promoting plain frames to a two-layer layout model is a separate structural decision, not a
  hidden side effect of a trait.

### 3. `tiles` model: current state and refactor direction

Current model, for reference:

- Data shape: `fields` absent is `d1` (arbitrary item nodes); `fields` present is `d2` (entries,
  field tracks, header, rules).
- `dir`: item main axis and order (`row` / `row-reverse` / `col` / `col-reverse`, default `col`);
  it also fixes which axis the field tracks read.
- `wrap`: `wrap` / `wrap-reverse` / `nowrap`. In `d1` it is line wrapping (cross-axis expansion);
  in `d2` entries are full grid rows/columns, so `wrap-reverse` mostly moves the header side and
  `nowrap` has little geometric effect.
- `min_column`: a `d1`-only card wall (`grid` auto-fill equal columns); constrained to row-major
  wall with `wrap`, refused with `fields`, non-`row` `dir`, non-`wrap` `wrap`. It is a special
  cross-axis arrangement, not a general overflow mode.
- `window`: all items when absent, or `{size: N}` consecutive items by key; all items stay mounted
  and off-stage items get `.off`. `window` of 1 in `d1` emits the `rot` presentation token (stacked
  slides); in `d2` window 1 still uses the grid and only hides off entries.
- `step`: only with `window`; `{timer: ms}` or `{slot: name}`. The timer advances one key at a time
  and ends with nobody on stage; without `step`, a window follows the tail. With no `window`, all
  items are on stage.
- Tail following is implicit when `window` is absent; the current implementation is a vertical
  scroll follow. Scroll containers come from CSS traits; `tiles` has no scroll or indicator field.
- `rot` is a presentation token for `window = 1` in `d1`, not an overflow mode by itself.

Refactor direction (concrete wire fields and their names are deliberately left to a follow-up ADR):

- Keep **data shape** (`d1` / `d2`) and **main axis + order** (`dir`) as they are.
- Make **capacity** explicit: all items versus a window of `N` blocks (the unit is the item/block
  key; `N = 1` carousel block, `N > 1` multiple blocks).
- Keep **advance** separate from capacity and state its unit and movement; do not encode page size
  as advance.
- Give **geometry overflow** its own axis, separate from `dir` and from `wrap`. It must at least
  name cross-axis wrap, main-axis grow, and axis-switch rotate, with clipping/scroll viewport as a
  paired policy rather than a growth direction. `wrap` should stop doubling as a `d2` header-side
  switch; that side mirror belongs with presentation/placement or another explicit field.
- Fold `min_column` into the cross-axis arrangement vocabulary (or another named overflow option)
  instead of leaving it as an ad-hoc `d1` special case.
- Treat **automatic handling** (tail follow, autoplay) as explicit policies rather than side effects
  of `window` being absent or a timer existing; tail follow applies only when a viewport actually
  scrolls or overflows.
- Treat **state display** (scrollbar, page/carousel indicator, arrows) as its own surface, owned by
  the layout/host UI rather than the overflow geometry.
- `rot` remains the presentation of a one-block window, not a separate overflow enum value.

### Rejected alternatives

- **Add a `rotate` value to the current `wrap` or `TilesAttr` immediately.** It mixes geometry with
  header placement and advance, and forces a wire decision before the axes are separated.
- **Make `rot` the overflow mode for single-item carousel.** `rot` is presentation of `window = 1`;
  capacity and advance are the actual model facts.
- **Put generic frame rotation into `tiles`.** The input template is a layout tree, not a keyed
  list; tiles is for large-data/complex layouts, not every responsive row.
- **Add a wrapper to every plain frame to enable container-query rotate.** Frame stays a simple
  single-layer container; a wrapper is only justified when an existing outer layout box is already
  present.
- **Classify by implementation technique.** CSS flex-wrap, container queries and JS are ways to
  realise an axis, not axes themselves.

## Consequences

- The classification and the frame/tiles boundary become the reference vocabulary for future
  overflow and layout work; docs and PLAN point here.
- No wire, schema, protocol or renderer behaviour changes in this ADR. The current `tiles` fields
  remain as they are until a follow-up ADR names the concrete fields, migration and protocol bump.
- The next `tiles` implementation must be able to place each concern on exactly one axis and test
  them independently; `rot`, `wrap`, `min_column`, `window`, `step`, tail-follow and indicators
  should no longer read as one flat list of modes.
