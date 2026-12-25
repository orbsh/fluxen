# Bento Grid and card composition

A Bento Grid is a **partition** layout: independent cards placed on one shared CSS grid, with the grid's column, row, gap and outer spacing fixed first and each card claiming a span. Card size carries priority — usually one 2×2 hero card and a ring of 1×1 cards — and the cards are siblings in one plane, not nested layers. It is orthogonal to [layered containment](https://github.com/orbsh/wiki/blob/main/layered-card-design-language.md): a page can put a Bento grid inside a content layer, but the page skeleton itself is either a partition or a containment layout.

## Traits

- Grid container: a `frame` with `attrs.grid` (`grid-template-columns`, `grid-auto-rows`, `gap`, `grid-auto-flow: "dense"`). `attrs.grid` puts the element on the grid layout path and writes the CSS grid properties; pair it with `box` for inner padding and `gap` or `gap-*` for the gutter.
- Spans: `.span-col-2|3|4` and `.span-row-2|3|4` claim tracks on one axis; combine them on one card for a cell such as 2×2. `.span-all` claims every column.
- Card surface and motion: `.is-card` supplies the surface, corner radius and soft shadow; `.is-hover-lift` adds the small hover travel; `.is-squircle` opts into `corner-shape: squircle` where the engine supports it and falls back to the ordinary rounded corner where it does not.
- Typical Bento parameters are 4 desktop columns, 16–24px gaps, 180–250px row tracks, 24–32px card radii and 24–32px inner padding. Keep these in the host's tokens rather than repeating per page; the shared traits read `--round` and `--pad`.

## Example

`examples/yaml/35.bento.yaml` is a working 4-column grid with 180px rows, a 2×2 hero, a 2×1 wide card, a 1×2 tall card and 1×1 cards. It uses a `frame` with `attrs.grid`; each card composes `.box`, `.is-card`, `.is-hover-lift`, `.is-squircle` and its span traits.

## Responsive reset

The span traits carry no breakpoint: they are ordinary grid-item declarations and remain when the host changes the track list. At the host's breakpoint, reset both axes together:

```css
@media (max-width: 768px) {
  .bento { grid-template-columns: 1fr; }
  .bento > * { grid-column: auto; grid-row: auto; }
}
```

Without the reset, a `span-col-2` card forces an implicit second column on a one-column grid. Visual order may differ from DOM order from dense packing; keep the DOM order as the reading and focus order.

## Why not a component

Fluxen needs no `bento` node: the grid is `frame` + `attrs.grid`, and spans, surface, motion and corner shape are composable traits. The content rules of Bento (one hero, two or three size steps, one short message per card) are editorial decisions, not renderer behaviour; they stay in the host's design guidance.
