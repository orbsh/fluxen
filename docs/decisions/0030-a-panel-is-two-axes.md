# 0030 — A panel is one container with two axes; a mount point is a name

Superseded by ADR 0089 (2026-12-23): `panel` is retired; its axes live on `frame` as `head`/`open`/`place`.

Status: Accepted (2026-11-16)

`fold`, `popup` and `layer` (ADR-0022, 0026, 0014) were three components for one idea: a content
area that appears and disappears. They were filed by what they looked like, not by what decided
them, and that filing left a hole: a wide sidebar that slides in from the right edge of the
viewport — a drawer — was neither. `popup` is anchored to its trigger and `layer` has no trigger
at all (it mirrors a slot), so a drawer had to be either a popup bent out of shape or a layer that
cannot hear the button that should open it.

## The two axes

- **Place** — `inline` (opening it pushes the page down), `anchor` (over the trigger, the page
  does not move), `viewport` (over everything, at a named edge, with a mask).
- **Who decides** — a local switch (the trigger opens it, a click outside / Esc closes it), or the
  panel follows a slot: non-empty means on screen (ADR-0012's "empty is absent") and dismissing
  clears that slot. On the wire this axis is the presence of the `shown` channel, not a second
  enum: an enum can spell a combination that cannot work (a panel that follows a slot *and* pushes
  the page down), and the only cure is a warning every author must be told about; a channel that is
  absent cannot be misused.

Those are five cells. Three existed; the fourth — `viewport` with a local switch — is the drawer,
and it is now spelled; the fifth — `anchor` with `shown` — landed on 2026-12-12, when a composed
autocomplete needed a float whose existence the producer decides. A frame says `panel` and `place`,
plus `shown` when something else decides; which cell it gets is a consequence, not a vocabulary
choice. `inline` is in the flow, so it has no state to follow and reads only `shown.default` (its
initial open state). The two floats both read the channel when it is declared: `anchor` keeps the
trigger in place and lets the slot decide whether the body is there, `viewport` covers the page.

## The read channel is called `shown`

The slot-driven cells read one address: while the slot holds anything the panel exists, and
closing (`dismiss` for the modal, Esc / a click outside / a press on the trigger for the float)
clears it. That address is not the body — the body is `children`, a bound `frame` of its own when
the content is data — so it is not named `source`. `source` means "the value this node draws"; here
the value is the panel's own existence, and a page that wants both binds the same slot twice with
two words: `panel(shown: s) > frame(source: s)`. One address per node, and composition for the
second. A local switch ignores the channel; both slot-driven cells clear it to close, and neither
invents a second masked state.

## The three names are gone from the vocabulary

`fold`, `popup` and `layer` are no longer node types: a frame cannot write them, and the tests that
did now say `panel`. Nothing in this repo used them by the time this landed, so removing them broke
no frame.

Their IMPLEMENTATIONS are still in `components/` and `panel` converts itself into their shapes
before handing over. That is deliberate: those three have been exercised in production shapes, and
rewriting working code in the same change that renames it makes any regression impossible to
attribute. Moving them into `panel.rs` is a separate, mechanical change with no vocabulary in it.

> **Landed** (2026-11-19). The three files are gone and the three implementations live in
> `components/panel.rs` as private functions beside `drawer_`, named for the axis they fill
> (`inline_`, `anchor_`, `overlay_`) rather than for the retired nodes. Nothing outside that file
> calls them, and the `Fold` / `Popup` / `Layer` shells are out of the model as well.

## There is no portal, and no mount points

`portal` (ADR 0014) moved a subtree into another DOM element found by selector, and this decision
had started giving those targets names. It is gone instead, because the problem it solved does not
exist here: in Vue a component's state is trapped inside the component, so rendering it elsewhere
needs DOM surgery; here a slot is global. The server writes a slot, whatever binds that slot draws
it — anywhere in the frame. A notice from an island appears in the frame's drawer because the drawer
binds the notice slot, not because anything travelled. The only thing portal still did — the same
subtree drawn twice — is two components binding the same path.

That leaves ONE binding mechanism to keep honest: a path with an owner (see the follow-up on
unifying the old `source`/`local` kinds into one addressed slot, ADR 0031). Content does not move; it
is read from where it already lives.
