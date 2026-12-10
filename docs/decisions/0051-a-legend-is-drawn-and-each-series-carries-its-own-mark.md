# 0051 — A legend is drawn, and each series carries its own mark and colour

Status: **Accepted** (2026-11-26, implemented). Measured on a real browser: a single mark with a
`color` encoding expands into one child per series (three departments, one each, the swatches taking
the scale's rgb(23,131,255)/rgb(240,136,77)/rgb(0,201,201)), clicking a legend item's name hides
that series, clicking a swatch opens the panel, choosing `line` in the panel moves the highlight and
the menu stays open, changing the hue turns the swatch into `oklch(0.62 0.21 40)`, the coordinate
button cycles cartesian→theta→polar→cartesian with the canvas size stable; the four radar (layers)
charts still mount and draw (painted 10585/11366/11682), and hiding one takes 11682→11420. The
examples `08.g2chart.series.yaml` and `00.radar.yaml` pass two rounds.

## The problem

The chart's payload (`canvas` pointing at `/assets/g2chart/index.js`, ADR 0025) is a GoG spec. Two
things are being added that are already in the grammar but had no entry point on the page:

- different series in one chart can use different marks — Zhang San a line, Li Si a bar, on the
  same axis — this is everyday use of GoG's layered marks, not a special case;
- every item on the legend is the most natural thing for a reader to click.

Three things were measured on the pinned `@antv/g2` 5.4.8 (headless chromium loading the repo's
`g2.min.js`):

- **The legend is not DOM.** The container holds one `<canvas>` and the document has zero legend
  elements; the legend is nodes on the scene graph, with readable and stable class names:
  `g.legend-category` > `g.legend-items-group` > `g.items-item.g2-legend-item` >
  `g.legend-category-item-marker-group` (bbox 8×8). The scene graph's class names give a position,
  but there is no element there to hang a button on.
- **Clicking text to hide a series is built in.** Click the Apple cell: coloured pixels on the
  canvas go 92063 → 82784, and `legend:filter {channel:'color', values:['Mango','Orange']}` is
  emitted.
- **One `view` can carry several marks and share one scale.** Two children (interval + line) with
  data an order of magnitude apart (0–180 and 8–16) keep the same y domain `[0,180]` and draw fine
  at 600×400. So "bars and lines on one axis" is pure data, needing no new mechanism.

That is why the gear sketched earlier for the top-right corner is dropped: it had one axis (the
whole chart's mark), while the mark is a property of **each series**; the coordinate switch it
could also offer (bars ↔ pie) is another axis of the whole chart, and cramming the two into one
menu reads as one layer. The gear is cancelled.

## The decision

1. **The legend is drawn as HTML**, G2's built-in legend is off: `legend: false` is written on the
   spec of **every** render, and a `legend` option in the frame is ignored. The criterion is not
   "it can be drawn": a legend on the canvas takes no button and cannot be outlined under a skin,
   and this legend IS the control surface; with two legends present a reader will click the one
   that does not click.
2. **A legend item = a swatch + a name.** Clicking the name = that series shows / hides on the
   chart; clicking the swatch (hover opens it too, on a pointer device) = that series' options
   panel.
3. **Two things in the options panel**: shape (`interval` / `line` / `area` / `point`, GoG's mark
   words, not category names like "bar chart / line chart") and colour (`L` / `C` / `H`, three
   sliders each with a number input, the same design as the renderer's `color` field, ADR 0052),
   plus one **corner** row (`line` / `area` only: corner / smooth, writing `style.shape`,
   ADR 0053 §4).

   "The same design" is literal, not "drawn to look alike": the three colour bars (`L`
   black-to-white, `C` from the current lightness and hue toward the limit, `H` the whole wheel)
   are one rule in the stylesheet, hung on `.color-row[data-term]`, reading `--l` / `--c` / `--h`
   off the row (ADR 0052 §3). A module drawing its own row gives it the same class, the same
   attributes and the same three numbers, so the two panels do not depend on a person keeping them
   in sync — they read the same rule. Before this the module had drawn a grey line copied from an
   older version of the renderer, and on the day the colour bars landed it would not have grown
   them by itself.
4. **Series come from the spec.** At mount the module flattens the payload one level: a single mark
   carrying a `color` encoding is expanded by that encoding's values into
   `{type:'view', children:[…]}`, one child per series (its own slice of the data, its own constant
   colour); a payload that is already `children` is used as-is. The legend items are those
   children, one item each.
5. **A series' shape is that child's `type`**, and its colour is that child's `style.fill` /
   `style.stroke` constant. The one exception is when every series is a bar: then the whole layer
   has one `type` and the shape cannot be changed row by row (ADR 0053). Measured:
   `style:{fill:'#e11d48'}` draws 225,30,72 and `style:{stroke:'#2563eb'}` draws 37,99,235, in the
   same coordinate system, in the same render.
6. **Hiding = taking that child out of `children` and redrawing**, not G2's filter interaction.
   When the bars fold back into one layer it becomes taking those rows out of the data (also
   "taking out", only the unit goes from a child to a row, ADR 0053 §1). Both roads hide, but since
   each series is already its own child, "taking out" is the only fact, and a filter would build a
   second state of "which ones were filtered" on top of it.
7. **No uplink.** Shape, colour and visibility are the reader's gestures, not data — the same
   boundary as a field (ADR 0032 §2). The server does not know which line the user turned into
   bars.
8. **The coordinate is one axis of the whole chart, and it has its own switch.** A 20px button at
   the top right of the chart, **the button's face is the icon of the current coordinate** — not a
   gear, no menu, one click moves to the next. The list comes **only from** `options.coordinate`;
   there is no default trio: if the frame does not declare it, there is only the coordinate the
   spec itself wrote, and no button is drawn. The reason is that a bar chart in pie coordinates
   (`theta`) is a pile of sectors, and a time series in `polar` is a spray of radial lines — a
   picture that "reads as broken" should not be delivered by a default; if it is wanted, the frame
   supplies it. The coordinate written in the frame's spec is the starting point and goes first if
   it is not in the list; with a one-item list no button is drawn. The division between the two
   operations is fixed: **the coordinate is chart-level** (that one switch in the corner), **shape
   and colour are series-level** (each legend item's own panel), and they do not share an entry
   point.

## What it costs

- **Laying out the legend is ours**: wrapping, spacing, alignment with the plot area, re-layout
  after a resize. G2's own (whose layout its flex engine computed) is not coming back.
- **The flattening layer rewrote the spec's shape**: what a producer writes as "one mark" is N
  children at runtime. A side effect is that colour no longer goes through the `color` scale but is
  a constant per child — the legend's palette is remembered by the module itself.
- **The colour panel has two implementations**: the `color` field in wasm and the JS in the module.
  That is the price of the module boundary (ADR 0025), not an oversight; nothing reminds you at
  compile time when the two have to change together.
- **Turning the built-in legend off removes `legend:filter` / `legend:reset`** with it. From now
  on, only the module knows "who was hidden", and it does not expose that yet.
- **The icons have no agreed glyph.** `cartesian` / `theta` / `polar` are abstract notions, and the
  three small SVGs were designed, not looked up; when a reader cannot tell them apart, only
  `title` / `aria-label` can add the word, so the button must carry hover text and cannot be a
  glyph alone.
- **Switching the coordinate re-lays out the whole chart**: scales, plot area and every mark's
  mapping change together, it is not a hot update (the same fact as `options` being static at
  mount time, ADR 0017 §3).
- **The flattening recognises only two shapes, and the criterion is "is this layer one series"**: a
  colour channel **across several values** inside one child = a layer (a radar's `area` fill + a
  `line` stroke, the same people); each child carrying **one** value = a series. In layer mode the
  legend lists series only and allows hiding only (hiding filters the view's `data`), offering no
  shape or colour — replacing one layer's mark would take the composition apart. The other shapes
  (facet, other compositions, several layers with no colour channel) still go by "two children are
  two series"; a producer should not assume any level of nesting is understood.
- A legend is drawn even with one series: it is the only control surface, and without it there is
  nowhere to change the shape.

## Against the earlier proposal

An earlier version was recorded — "a small gear in the top-right + whole-chart mark/coordinate
switching" — and never implemented. The gear is cancelled: a whole-chart mark axis has no place it
belongs — the mark is a per-series property and belongs to the legend. The coordinate axis stays, in
a different shape: not a gear menu but a switch that **shows the current value and cycles on
click**, still in the top-right corner.
