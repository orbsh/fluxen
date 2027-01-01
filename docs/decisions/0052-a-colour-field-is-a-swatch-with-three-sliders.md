# 0052 — A colour field is a swatch with a three-slider floating panel

Status: **Accepted** (2026-11-26, implemented). Measured in a real browser: `oklch(0.62 0.18 250)`
and a swatch inline, hover brings up the panel (3 sliders / 3 number boxes), dragging L to 0.90
changes the literal, the swatch and the number box together, typing H=33 and the slider follows,
stage receives `accent: 0.90 0.18 33` (the triple loom packs). Three close and endpoint paths
measured the same day: Esc closes with no focus, a click outside closes, a click inside the panel
does not (it does not bubble to the swatch's switch); `H` dragged to `max` is still `360` with the
literal `oklch(0.70 0.00 360)`; the three bars' `--bar` are a black-to-white gradient,
`oklch(0.70 0.00 360)`→`oklch(0.70 0.40 360)`, and a colour wheel of 13 stops; `gate_settings`
13/13, `cargo test --workspace` green.

## The problem

ADR 0048's `disc` was a disc on the `oklch` plane, 128×128. Two conclusions from using it:

- **It takes too much room.** Ten colour tokens stacked in one column on the settings page, and
  the disc alone pushed half the screen out of the way; and the shape colour takes most often on
  this page is "see what it is now, change it occasionally", not an operation surface laid out to
  be clicked.
- **The third axis was pinned.** The disc face has two degrees of freedom only, so lightness could
  only be fixed by the page with `attrs.light` (ADR 0048 recorded that as a price itself). So
  "make this token a little brighter" was not an operation but a page edit.

## The decision

1. **Rename `disc` → `color`.** The name says the gesture (the convention of this repo since ADR
   0049: controls differ only in gesture), and the gesture is no longer a disc. **The value does
   not change** — still the `"<L> <C> <H>"` triple; member validation, the host's `oklch()`
   composition and persistence are all untouched (ADR 0048's criterion still holds: swap the
   control, keep the value).
2. **The inline form**: a 16px rounded swatch (filled with `oklch(L C H)`), with the
   `oklch(L C H)` literal to its right — monospace, selectable, copyable. Its height is one line
   of text.
3. **Hover / focus brings up the whole panel, header included**: the header is that same swatch
   and literal (not "the header stays put and a menu grows below it"), with three rows `L` / `C` /
   `H` underneath, each row = a slider + a number input. Move the slider and the input follows;
   type in the input and the slider follows; the header's swatch and literal follow live. This is
   "the whole block floats up", not a menu.

   A slider is a bar, and **the bar draws the thing it changes**: `L` is a black-to-white
   gradient; `C` runs from "the grey at the current lightness and hue (C=0)" to the limit `0.4`;
   `H` is the full colour wheel, a stop every 30° — with only two hues written at the ends,
   interpolation goes through oklab and runs straight from red to red, skipping the circle in
   between. The handle is a dot inside the bar, not a vertical bar: the bar's colour is itself
   information, and a vertical bar would cover the very position it indicates.

   **These three gradients are written once, in the stylesheet** (`.color-row[data-term="L"|"C"|"H"]`),
   and the row carries three numbers only, `--l` / `--c` / `--h`. The reason is that two hands
   paint this panel: here it is the renderer's `color` field (Rust writing attributes), there it is
   the chart module's series menu (plain JS, the same stylesheet on the same page, ADR 0051 §3).
   Gradients assembled in code each time leave the other side a grey line when one side changes —
   a second implementation does not follow along by itself.
4. **`attrs.light` is deleted.** Lightness is the third axis and the panel has room for three, so
   it is no longer a page constant. `attrs` keeps `class` / `selector` only. On an empty value the
   panel starts at `0.7 / 0 / 0` (grey) and writes a value only on the first change.
5. **A drag is a continuous value, on the field's own clock**: `emit` — the same word and the same
   windows as `input` (ADR 0032 §8), absent `{debounce: 250}`. One drag is a string of values, one
   at the exit per window, not one per `mouseup`.
6. **Hover holds only for a pointer**, so a click and a focus open the panel as well (ADR 0026's
   lesson: state must not live in `:hover` alone); `Escape` and a click outside close. Both
   closing legs hang on window (the same approach as `panel`, `components/panel.rs`): an outside
   click can land anywhere, and `Escape` is delivered only to the focused element — a panel opened
   by hover focuses nothing, so a listener on the panel itself would never receive it. A click
   inside the panel does not bubble to the swatch's switch; otherwise one slider drag unpins the
   panel and it closes as soon as the pointer leaves.
7. The write-back precision stays with today's `triple()`: `L` and `C` to two decimals, `H`
   rounded. The input boxes show the same precision but allow more digits mid-typing (see the last
   price below). **Both ends of `H` exist**: `360` stays `360` and does not wrap to `0` — wrapping
   would make the slider jump back to its start the moment it reaches the end, and a value coming
   back through the loom would be wrapped again by `terms_of`, which is two jumps; only values
   outside the circle (`400`, `-40`) wrap.

## Default reference and three display states (2027-01-01)

`slot.placeholder` is a read-only default/preview channel for the colour kind. With it, the field derives three display states from two inputs — the explicit value and the default reference — without the producer passing state flags. Empty value is `is-unset`: the face draws the default as a ghost (muted literal, translucent dashed swatch). A non-empty value that equals the placeholder after the picker's display rounding is `is-default` (solid value + muted dot); any other explicit value is `is-custom` (solid value + primary dot). The root carries `data-state` (`unset` / `default` / `custom`). Without a placeholder the empty face keeps the old `—`. The default is never written into `slot.value`: empty vs non-empty remains the set bit.

## What it costs

- **One rename plus one generation of gestures**: reflux's builder signature `h.disc(light=…)` has
  to change (`light` is gone, the initial value goes through `source.default`), and
  `examples/{zh,en}/demo_settings.py` and `tools/gate_settings.py` (which clicks the disc by angle
  and radius) are rewritten with it; `DESIGN.md`, `HANDOFF.md` and reflux ADR 0001 §9 each mention
  the disc and all have to change.
- **The panel is bigger than the disc** — but only while hovered or open; collapsed it is one line.
- **Three sliders each with an input box**, synchronised both ways plus the mid-typing state
  (`"0."` is not a number); this layer of state is more than the disc's, and it is where this
  version's real complexity lives.
- **The literal has to be selectable**, so the panel's pointer events can hang only on the header
  and the sliders/inputs, not on the whole panel — hanging them there swallows selection, and
  "copy a literal you can paste into CSS" is one of the reasons this swatch exists.