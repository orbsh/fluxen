# 0048 — The `oklch` disc is a field, not a fourth kind of control

Status: **Accepted** (implemented); the gesture and the name were superseded by ADR 0052 — the disc
became a swatch plus a three-slider floating panel, and the node name went `disc` → `color`.

## Problem

"Picking a colour" in a form fits neither `input` nor `picker`: `input` is keyboard in, string out,
and making someone type an `oklch` triple by hand is both easy to get wrong and nothing like
picking a colour; `picker` is a column of choices, and a colour is a **two-dimensional continuous
surface**.

This first came up on reflux's settings page (the core's style tokens have to be tunable), but the
problem is not that one page: every host has to let a user pick a colour. If the renderer can only
"type" and "list", every host builds its own (a canvas stuffed into the page, its own coordinate
maths, its own way of pushing the result back into some slot), and all of that is identical from
host to host.

## Decision

`accrete` gains a node `disc`, on the same level as `input` and `picker`: **a field**, one value,
one timing. Its **gesture** is a disc on the `oklch` plane — the face has exactly two degrees of
freedom:

- **Angle = hue** (0 straight up, clockwise, `0..360`; the same as `conic-gradient`'s sweep
  direction);
- **Radius = chroma** (0 at the centre, 0.4 at the rim, which is the ceiling the colour member's
  validation enforces);
- **Lightness** does not fit on the face (it is the third axis); `attrs.light` pins it and the disc
  is drawn at that lightness — so it is one slice of the space, not the whole space.

```json
{"type": "disc", "tag": "accent", "attrs": {"light": 0.7}, "slot": {"value": {"default": "0.7 0.12 200"}}}
```

- **Its value is `"<light> <chroma> <hue>"`**: the written `L C H` triple, the same spelling the
  colour member has always had. So the member value, the validator and the host's `oklch()`
  composition need not know a disc took part; swap the disc out and the value is unchanged.
- **It is a field, not a new kind of thing**: `tag` makes it a member of its `loom` (ADR 0032), the
  exit and the timing still belong to the loom; it sends no uplink of its own. A click is a
  discrete action, so it gives `Emit::IMMEDIATE` and does not wait for the neighbours' `change`
  window.
- **The colours are not computed in the renderer**: the face is `oklch()` stops laid down by
  `conic-gradient` with a grey-to-transparent `radial-gradient` on top, and the browser does the
  mixing — the same reason `picker` renders its options as nodes rather than computing a menu. The
  renderer does two things only: turn the click into (hue, chroma), and join the three into a
  triple.
- **Neutral colours are on the same disc**: the centre is chroma 0. So "grey" is not a case needing
  another control but a point on the disc — a host need not switch controls for its neutral tokens.

## Cost

- **Lightness cannot be changed**: the disc gives two items and the third is a constant the page
  pins. Changing it is the page's opinion (give this token another `light`, or add another axis);
  the renderer presumes nothing. This is a trade-off: another axis on the face needs another
  gesture (dragging, a double ring), and a field has one value.
- **Click only, no drag**: one click is a discrete value, a drag is a series and needs "when to
  send" answered first. `picker` is click-only too.
- The face is an **approximation**: `conic-gradient` stops every 30°, mixed linearly by the browser.
  Good enough to pick a colour with, not an exact cross-section in colorimetric terms.

## One renderer fact noted in passing

`picker`'s option rows come from the slot its `source` names, not from `options`: `picker.rs` calls
`use_source_list(&ctx, &accrete)`, and `get_source` answers on the value channel. A list put into
`options` is ignored and the control draws empty. reflux's fixture has been written this way all
along (the `picker` comment in `tests/types_fixture.py`); changing `picker.rs` to read `options` is
another matter, and the two comments come down the day that changes.