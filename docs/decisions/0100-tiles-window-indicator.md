# 0100 — A built-in window indicator on `tiles`

Status: **Accepted** (2026-12-24). Amends ADR 0099 §6 (state display) with a concrete, bounded
surface.

## Context

A windowed `tiles` (`window: {size: N}`, `step: timer|slot`, `rot` for one item at a time) is not a
scroll-snap strip: it keeps every item mounted and moves `active`/`off` through the window. There
is no scrollable track, so a native scrollbar cannot be its indicator without turning the carousel
into a different state model. Driving an external picker would need a floating transparent layer
over the content, plus pointer/position sync; a `frame` can draw such an overlay (`style`/`place`),
but the hit-testing and round-trip complexity are not worth the narrow use case.

## Decision

1. **One optional field: `TilesAttr.indicator: top | bottom | left | right`.** Absent stays off
   the wire and means `bottom` whenever `window` is present. A windowed `tiles` always shows the
   indicator; a non-windowed `tiles` has none, and writing `indicator` without `window` is refused
   at load (the renderer warns and draws none for a frame that bypasses stage).

2. **It is a built-in state display, not a control.** The renderer draws one thin bar per
   item/position in the list and highlights the window's first item (`start`); a `window: {size: N}`
   window highlights its start item and keeps the same bars, so `window: {size: 1}` is the usual
   carousel pager. The active bar follows timer ticks, `step: {slot}` writes and item-list changes
   through the existing reactive `start`/`keys` signals — no new clock, no JS state channel, no
   click handler. It takes no pointer input (`pointer-events: none`), writes no slot, and is
   `aria-hidden="true"` (a decoration; the window's items remain the content). There is one active
   cue only: the active bar is full opacity, the others are the same colour at
   `--tiles-indicator-dim` (0.5); there is no `expand`/shape-changing style. Bars are a flex line
   (`flex: 1 1 0`, capped at `--tiles-indicator-length`), so a short list sits centred at the
   maximum length and a long list shrinks proportionally — the same geometry rule as skiff's
   strip.

3. **Placement and geometry live in `component.css` as flex + custom properties, not new wire
   fields.** The root `.tiles` gains `position: relative` and the defaults; the indicator is a
   `.tiles-indicator` child with `data-side="top|bottom|left|right"` and `.tiles-bar` children
   (`.active` on the lit one). `top`/`bottom` are a horizontal flex line centred with
   `padding-inline`; `left`/`right` are a vertical flex line centred with `padding-block`; an
   empty indicator hides itself. Every style requirement is a CSS variable, with relative `em`
   defaults and proportional flex distribution: `--tiles-indicator-inset` (end padding along the
   strip axis, 0.5em), `--tiles-indicator-gap` (0.25em), `--tiles-indicator-length` (maximum
   bar length, 2em), `--tiles-indicator-width` (thickness, 0.1875em), `--tiles-indicator-color`
   (`var(--primary)`), `--tiles-indicator-dim` (inactive opacity, 0.5), and
   `--tiles-indicator-offset` (distance from the tile edge, 0.5em). These are appearance traits,
   not protocol axes: a page/class overrides them in CSS (a frame's `attrs.class` is on the
   `.tiles` root), while the wire carries only the semantic side. There is no wire opt-out in
   this round.

4. **External control stays the existing inbound slot; outbound state is not added.** `step:
   {slot}` continues to read `scope: both` (local assignment wins) and accept a key string or the
   `{dest, id, data: "key"}` envelope, so an external picker/button can drive the window when a
   page really wants that. `tiles` gains no state-output field (`key`/`index`/`total`): there is no
   consumer for it yet, and deciding the payload, the write timing and the loop guard against the
   same `step` slot belongs with a real use case. External publishing remains possible later as
   an optional local/remote write from a scroll/window listener, without changing this indicator.

5. **Protocol and downstream.** `TilesAttr` gains optional `indicator`; `content::PROTOCOL_VERSION`
   goes 15 → 16, then 16 → 17 for the `rotate` → `stack` rename (ADR 0099); DevTools decoder wasm, schema and SDK copies rebuild in the same round. The published release carries protocol 17. The
   existing `15.tabs.yaml` windowed pager now shows the bottom bars by default (comment updated).

### Rejected alternatives

- **Make the carousel a scroll-snap viewport and use the native scrollbar as pointer + indicator.**
  It changes `window` from "which items are on stage" to a scroll offset and needs all items in a
  track; current `window` hides `active`/`off` items and is not a scroll container.
- **External picker + floating transparent overlay `frame`.** A `frame` can carry `style` and
  `place` for an overlay, but it would have to own transparent hit-testing and sync with the
  window's state, and clicks would compete with the items underneath; not worth it for the rare
  external-control case.
- **Publish `key`/`index`/`total` from `tiles` now.** No built-in consumer and no requested
  external display; adding the field earlier would freeze payload and write-timing choices.
- **Make the bars clickable.** A click would have to write the `step` slot (or an internal local
  override) and guard against the slot effect overwriting it; this is input, not the state
  display ADR 0098 describes, and is left for a later decision.
- **Show an indicator on a non-windowed list.** There is no window position to display; scrolling
  viewports already get the native scrollbar.

## Consequences

- Every `window` tiles gets bottom-centred bars by default; `indicator: left` etc. moves them; the CSS variables tune inset/gap/length/width/colour proportionally.
- `indicator` without `window` is a load error; old frames without the field are unchanged on the
  wire and still draw the default bars when windowed.
- The indicator updates without rebuilding items and without a local/remote slot; external control
  remains one-way through `step: {slot}`; outbound state publication is still not implemented.
