# 0097 — Relative placement is a two-axis spot

Status: **Proposed** (2026-12-24). Not implemented yet.

## Context

`frame` has an optional `head` and a body (`children`/`source`), but their relative position is
almost fixed: an inline frame's head is always the first child in normal flow, and `place: anchor`
places the body beside the head using `attrs.direction: U|D|L|R` (default `D`, CSS `data-dir`).
`viewport` drawers use the same `direction` as an edge. There is no way to put an inline head on a
border corner (the composer's LLM status badge needed an app CSS class to sit on the input border).

The folded `picker` does not use a frame: `picker.rs` builds its own top-layer `picker-pop` popover
with a hardcoded `position-area: bottom span-right; margin: 4px 0 0 0`. `PickerAttr.dir` is the
option flow (`row`/`col`), not the open direction, so a standalone picker menu can only open down.
A menu is common enough that needing a `frame(place: anchor)` wrapper for every menu would be
cumbersome, so picker keeps its own menu behaviour; the *placement* vocabulary should still be one.

A one-dimensional `U|D|L|R` cannot express corners, and menus want both axes anyway: open above
and align left, or open below and align right. A status badge wants one of the four border corners.
The relative placement is intrinsically two-dimensional, not a four-valued direction.

## Decision

1. **Replace `Direction` with a two-axis `Spot`.** A spot is one choice on each axis:
   - `h`: `left | center | right`
   - `v`: `top | center | bottom`

   The wire shape is an object, e.g. `direction: {h: left, v: top}`; both axes are named. The nine
   combinations include the four corners, four edge-centres and the centre. There is no `U|D|L|R`
   spelling and no compatibility alias (a one-value direction cannot express a corner).

2. **Frame uses the same spot for both head placement and body placement.**
   - `FrameAttr.direction: Option<Spot>` places the body relative to the head for `place: anchor`,
     and picks the edge for a `place: viewport` drawer. Defaults: anchor `{h: left, v: bottom}`
     (below, start-aligned), drawer `{h: left, v: center}`. For a drawer only one axis may be
     off-centre; a corner is refused/warned.
   - `FrameAttr.head_pos: Option<Spot>` places an `inline` frame's `head` relative to its body.
     Absent keeps today's normal-flow head-before-body layout (no change to existing frames); when
     present, the head is attached to the body border at that spot (`{h: left, v: top}` = top-left
     corner, `{h: center, v: top}` = top-centre label, etc.). `head_pos` applies only to inline
     frames without `open`; anchor/disclosure/open frames keep their head interaction semantics.
   - A one-dimensional consumer reads only the axis it has; the other axis is ignored.

3. **Folded picker reads the same spot.** `PickerAttr.direction: Option<Spot>` controls its menu
   popover; default `{h: left, v: bottom}` (today's below, start-aligned menu). Upward menus are
   `{h: left, v: top}`; all nine positions use the same CSS anchor-positioning mapping as frame
   anchor popups (and the trigger arrow flips when the vertical axis is `top`). Picker stays a
   picker: `dir` keeps its option-flow meaning, and no new node/wrapper is introduced. A standalone
   `expand: true` picker is the common menu; `frame(place: anchor)` + `picker` remains the
   custom-content popup composition.

4. **CSS mapping.** The renderer emits `data-dir`/`data-pos` tokens from the spot (not inline
   geometry) and `component.css` maps the nine positions to CSS `position-area` values for
   `.popup` and `.picker-pop`; `head_pos` maps to a head position relative to the frame border.
   The default no-attribute path keeps its current DOM and geometry.

5. **Wire/schema.** Both new/changed fields are optional; protocol version goes 13 → 14 because the
   frame and picker schema changes (ADR 0084). The DevTools decoder wasm, schema, SDKs and the
   upstream examples migrate in the same round. Existing `direction: U|D|L|R` examples move to the
   two-axis spelling without aliases.

6. **Documentation case study.** `docs/loom.md` gains a *Case study: popup menu with frame +
   picker* before the existing composite-input case study (§11, `24.compose.yaml`), with a runnable
   `examples/yaml/33.popup-menu.yaml` showing frame anchor + picker and an upward menu. `frame.md`,
   `forms.md`, `llms.txt` / `llms.zh-CN.md` and the `HeadPos`/`Spot` vocabulary are updated.

### Rejected alternatives

- **Keep `U|D|L|R` and add corner aliases.** A second vocabulary for the same placement splits
  readers; the two-axis spot already covers the four one-dimensional values.
- **Put every picker menu inside a frame.** It is correct semantically but makes the most common
  menu a multi-node composition; picker keeps the convenience and shares the placement type.
- **A nine-value flat enum only.** The two axes are the thing both components need; spelling them
  separately makes a one-dimensional consumer read one axis and keeps validation (drawer corners)
  local.

## Consequences

- `FrameAttr.direction` changes type; `FrameAttr.head_pos` and `PickerAttr.direction` are appended.
  The decoder/schema/SDKs bump with protocol 14; downstream hosts that build `Direction` values must
  migrate.
- Existing `place: anchor` examples with `direction: D/U` and `12.placeholder.yaml`/`24.compose.yaml`
  move to `{h: left, v: bottom}` / `{h: left, v: top}`.
- `reSKILL`'s composer status marker becomes a frame `head_pos: {h: left, v: top}` instead of
  app-level `rx-corner-*` classes; the composer head/children structure stays as it is.
