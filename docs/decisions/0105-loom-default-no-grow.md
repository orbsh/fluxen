# 0105 — A loom defaults to content size; grow is opt-in

Status: **Accepted** (2026-12-25, implemented). No wire or schema change (protocol 18).

## Context

A loom draws a `div` with `display: flex` so its fields and buttons lay out in one row, but a loom is
an interaction scope, not a layout container. Because it borrows `.flex`'s `flex: 1 0 auto`, it also
grows whenever it is a flex item of a parent row — this is what made two small action looms inside
a horizontal row absorb the row's free width and push their sibling text around. The alternative of removing the
wrapper (or merging it into a child) was considered and rejected: the wrapper is the CSS marker
(`--loom-- case`), the DOM grouping and the debug handle; behavior already lives in `Ctx.loom` and
button/input listeners, so removing it saves one element and no reactive work — no meaningful
performance gain. Merging into a child is not general (zero/many children, component-marker class
rules, id conflicts, layout semantics).

## Decision

1. **A loom is `flex: 0 0 auto` by default.** `component.css` gives `:where(.case)` `flex: 0 0 auto`;
   it is later than trait.css and has zero specificity, so it overrides `.flex`'s shorthand for the
   loom root only. Other `.flex` containers (frames, tiles) keep `1 0 auto`.
2. **`grow` is the explicit opt-in.** `trait.css` gains `&.grow, & > ._grow { flex-grow: 1; }` after
   `nogrow`, so a loom whose parent row must give it the remaining width declares it in
   `attrs.class: [grow]`. `nogrow` remains for layout boxes that want the old non-growing behavior.
3. **Inner growth does not propagate.** Flex growth is local to a formatting context: a child with
   `flex-grow` only distributes free space inside its parent loom after that loom has a width. A loom
   with `flex-grow: 0` gets no parent free space, so a growing child cannot make the loom grow; the
   opt-in must be on the loom itself.
4. **No DOM elimination or attribute merge.** The wrapper remains: it holds the class marker, id,
   rough border layer and children mounting point; `Ctx.loom` is still the sole interaction route.
5. **Inner controls shrink correctly.** `:where(.case)` also gets `min-width: 0`, a direct field
   child (`:where(.case) > .input > input/textarea`) gets `flex: 1 1 0; width: 0; min-width: 0`,
   and a direct `.button` gets `flex: 0 0 auto`. Without these a `loom` in a narrow grid/flex cell
   overflows its cell with the field's intrinsic width and squeezes its button to zero.

## Consequences

- Existing layouts that relied on a loom absorbing free space must add `grow` explicitly (for
  example a single input loom in a horizontal frame).
- An action loom that needs content width needs no `nogrow` class; a layout frame wrapping it keeps `nogrow`.
- CSS-only change: no `Accrete`, schema, SDK, protocol version or decoder change. Add a CSS unit test
  and browser check for default no-grow/opt-in grow; audit downstream looms when updating.
