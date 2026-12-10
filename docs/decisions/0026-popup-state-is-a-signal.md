# 0026 — A popup's state is a signal, not `:hover`

Status: **Accepted** (2026-11-18).

## Background

`popup`'s visibility has always been CSS:

```css
.popup > .body { display: none; }
.popup:hover > .body { display: flex; }
```

`:hover` is a state only a pointer device has. A touchscreen has none, so on a touchscreen
`popup` cannot be opened at all — and "tap and it pops up" is exactly the interaction a
touchscreen needs most. The same CSS also hides the state in the style layer: when the frame is
rebuilt, or a node is moved away and put back, `show` has nowhere to be expressed and nowhere to
be read.

## The decision

1. Visibility is driven by the local signal `show`: `trigger` (`sub[0]`) toggles on click, `Esc`
   and a click outside close, and the `.open` class is the only switch.
2. The three containers divide the work by "does this layer take layout" and "who decides it
   appears":

   | container | takes layout | who decides it appears |
   |---|---|---|
   | `fold` | yes (inline expansion, pushes) | its own signal |
   | `popup` | no (overlaid beside the trigger) | its own signal |
   | `layer` | no (full-screen mask) | whether the bound slot is non-empty |

   So `popup` does not merge into `fold` (it would crowd out the content below), and does not
   merge into `layer` (that is modal, not a float beside a trigger). All three should be driven by
   signals — none of them by a CSS state.
3. Fewer than two `sub` draws nothing at all: a missing child node is a frame error, not "half a
   popup can be rendered".

## Consequences

- Usable on touch (a click, not a hover).
- The state is in a signal: one can hang "load when it opens" and "clear when it closes" on it
  without reading computed style.
- The closing leg hangs on `window` (the overlay's click can land anywhere), and the handle is
  destroyed with the component scope.

## Open

- The positioning direction is still decided by the host container (`position:relative` +
  `top:100%`). A trigger's float needing to sit right or above needs the direction expressed in
  `attrs` — today `DirectionAttr` is flex-direction, not float position, and adding a field is
  another decision.