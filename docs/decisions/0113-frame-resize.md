# 0113 — Frame edge resize (local) and the rank notch metrics

- Status: accepted
- Date: 2026-12-29

## Context

A frame has no way to let a person change its own size. Product code that wants a resizable panel has
to add a wrapper component, duplicate frame chrome and invent pointer handling outside the renderer.
The first consumer is reSKILL's task-detail chat box: it starts at `aspect-ratio: 2 / 1` (height half
its width) and wants its top edge dragged to change the height share.

Separately, the discrete picker interval (`kind: number` with an inline-SVG `unit`) used
`1.7em` notches and a `0.55em` value in `var(--surface)`, while skiff's rank fuse (the reference the
product copied) is a 13px mark with an 8px bold value in `var(--bg)` with a tint halo. Products were
overriding `.rx-task-rank .notch` locally instead of relying on the component's contract.

## Decision

1. **Put resizing on `frame` as an optional attribute.** `FrameAttr.resize` is
   `{edge?: "top" | "bottom" | "left" | "right", min?: number, max?: number}`; absent = fixed size.
   The edge picks the axis: top/bottom change height, left/right change width. Default edge is `top`,
   default minimum is 24px, maximum is unbounded. No new node kind and no wrapper component: resizing
   is frame behavior, and a composite would duplicate frame chrome and split the box owner from its
   behavior.
2. **Resize state is browser-local.** When `attrs.resize` is present, `frame` draws an invisible
   absolute hit zone on that edge (`8px`, `ns-resize`/`ew-resize`, `touch-action: none`). On
   `pointerdown` it captures the pointer and records the starting rect; on `pointermove` it computes
   the next width/height from the pointer delta, clamps to `[min, max]`, and writes the root frame's
   inline `width`/`height` directly. No frame is emitted and the server is not notified during the
   drag. `pointerup`/`pointercancel` releases capture. A page reload returns to the declared CSS size.
   The pointerdown stops propagation so a draggable frame does not start a cargo drag from the handle.
3. **No persistence in this unit.** If a product needs the size remembered or shared, it can report it
   through a future sink/attr; the default stays ephemeral local UI state, the same pattern as tree
   expansion.
4. **Standardize the interval notch metrics.** `:where(.interval)` declares `--notch-size: 13px` and
   `--notch-value: 8px`; `.notch` uses the size for its box and font, and `b` is 8px bold in
   `var(--bg)` with `text-shadow: 0 0 1px var(--tint), 0 0 2px var(--tint)`. Products no longer need
   local `.notch` overrides.

## Consequences

- `accrete::FrameAttr` gains the optional `resize` field and new `FrameResize`/`ResizeEdge` wire types;
  `ui_core::components::frame` owns the hit zone and pointer handling. The wire stays backward
  compatible (absent field means no change); no new Accrete variant and no protocol bump.
- Tests: `crates/accrete/tests/resize.rs` pins decode/encode/default/absent; `crates/ui_core/tests/frame_resize.rs`
  pins the handle CSS and notch metric tokens. Browser verification is recorded in `docs/PLAN.md`.
- reSKILL can drop its `.rx-task-rank .notch` override once its vendored fluxen follows this ADR, and
  can add `resize: {edge: top, min: 120}` to its task-detail chat frame once the bundle is updated.
