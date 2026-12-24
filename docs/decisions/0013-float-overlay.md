# 0013 — Float's `overlay` option: background blur, non-interactive

Status: **Superseded by ADR 0014** (2026-10-10, the user said "withdraw"). Modal semantics belong
to layer + portal: a scrim should not escape from a message row's subtree by `fixed` (an ancestor
with transform/filter/contain traps it), and "the button is in some message, the scrim belongs to
the application shell" is an essential mismatch. Both `overlay`/`dismiss` fields of `PositionAttr`
are withdrawn from the wire; the original acceptance record is kept below.
Original status: Accepted (implemented after the user's confirmation, 2026-10-10)
Date: 2026-10-10
Repo: fluxen

## Background

Float is a pure positioning container: `PositionAttr` supplies left/right/top/bottom offsets, and
`.float` in CSS has nothing but `position: absolute`; Popup handles hover expansion, and the two
together make a floating card (the cart float in examples/yaml/00.chat.yaml is built that way).

What was missing is the **modal form**: a float like a login box has to "block the page behind it
and blur it", and placing it with PositionAttr cannot do that — the background is neither covered
nor its interaction blocked. User, 2026-10-10: "add an option to a floating layer, background
blurred and non-interactive, for a login modal".

## Decision

**Float gains an `overlay` option: fill the viewport, blur the background, make the page behind
non-interactive; a `dismiss` option lets a click on the blurred area close it.**

1. **Wire shape**: `PositionAttr` gains two ordinary (non-flatten) optional fields, `overlay: bool`
   and `dismiss: bool`; on the wire they read `attrs: {overlay: true, dismiss: true}`. PositionAttr
   is referenced by Float only (accrete/src/lib.rs is its single use site), so the blast radius is
   this one component; the new fields do not join the PosH/PosV pair of flatten enums, introduce no
   envelope ambiguity, and when omitted the old behaviour is unchanged word for word.
2. **The overlay form**: in overlay mode `float.rs` adds an `overlay` class, and the geometry
   (`position: fixed; inset: 0; z-index: 100` plus flex centring) is **inline** on the host div; CSS
   only owns the `::before` blur and tint and putting the content above the blurred layer. The
   geometry has to be inline because of a measured layer-order defect: the custom layer actually
   sorted first — `@import url("custom.css") layer(custom)` on line 1 of trait.css mentions `custom`
   before `@layer theme, base, layout, element, custom, style;` on line 3, and layer order is
   decided by first appearance, so a `position` written in the custom layer lost to element's
   `.float{position:absolute}` (the same defect is the root cause of the old trap "`.hide` cannot
   beat `.f`"; PLAN §19 records it, fixed on 2026-10-10 by the user's instruction — the layer-order
   declaration moved ahead of the import and `custom` went home between element and style). Inline
   has no such problem and is the same treatment as ADR 0012's inline display, so it stays. The h/v
   offsets mean nothing in overlay mode and are ignored along with it.
3. **"Non-interactive" comes from filling the viewport**: a click on the blurred area is a click on
   the float itself (the blank fill), so the event does not reach the page behind it; the modal
   content stays interactive as usual. No pointer-events trick is needed, and no inert on the page
   behind either.
4. **dismiss is this page's transient state, and does not go on the wire**: a click on the float
   itself (`e.target === el`, i.e. the blurred area rather than the modal content) hides it locally
   (inline `display: none`). This is the same kind as Popup's hover expansion — by standing
   discipline a component's internal transient state never goes on the wire (Pitfalls); an
   application that really wants the node gone still sends an ordinary `remove` frame.
5. **Stacking**: the overlay's z-index sits above the application's panels, with the exact value in
   a comment on that custom.css rule so a sidebar / tooltip and the like cannot cover it (the number
   is based on the levels of the existing panels).

## Consequences

- A new `examples/yaml/NN.login.yaml` serves as the regression sample: an overlay float + a login
  form, `dismiss: true`.
- The schema follows automatically (PositionAttr already derives JsonSchema), so `stage schema`
  needs no hand edit.
- Backward compatible: an old frame without the new fields decodes to a Float that behaves as it
  does today. Both shapes (with / without the new fields) must pass a real codec round-trip test —
  that is the standing gate after adding a field to Binding/Attr.