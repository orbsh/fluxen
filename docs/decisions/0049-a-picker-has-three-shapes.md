# 0049 — A picker has three shapes

Status: **Accepted**, implemented.

## Problem

`picker` began with one shape only: every option row laid out on the page, the selected row flattened (no longer clickable), the rest clickable. That is right when there are few options and the page has room — it puts "what the choices are" right in front of you. But two situations it does not carry:

- with many options (five or more) the open stack stretches the layout, while nine times out of ten the user only cares about "what it is now";
- sometimes the options want a row of buttons (a horizontal switch group) rather than a column;
- sometimes one question allows several ticks (tags, a multi-value filter).

All three are parameters of one thing, not new semantics: still "pick from a set", still handing the result to the exit of the `loom` it sits in.

## The decision

Three attributes on `picker` (all in `attrs`, all optional, absent = today's behaviour):

| attribute | default | meaning |
|---|---|---|
| `expand` | `false` | `true`: the options fold away, only the current choice stands on the page, a click opens a floating layer to pick in; after picking (single) it folds by itself |
| `dir` | `col` | the options' heading: `row` is a row of buttons, `col` a column (the floating layer lays out by it too) |
| `multiple` | `false` | `true`: several may be picked at once; the field then packs **a list of keys**, single still packs one key |

Three consequences:

- **The open state never goes on the wire.** It is a gesture, not a value: `open` is the renderer's own `RwSignal`, of the same nature as `input`'s draft value. The protocol has no such thing as "the menu is open", and the server should not know either.
- **Multiple changes only the value's shape.** Single packs one key (a string), multiple packs a list of keys; reading back accepts both (`keys_of`). So one `tag` is "one value" in either shape and the exit needs no special case.
- **The floating layer is a local layer**: a transparent layer filling the viewport takes the click outside (closing it), `Escape` closes it too (`keydown` on the container). No focus trap and no focus grabbing — this version does clicks only, arrow keys are left for later.
- **The floating layer is one box under both skins**: in normal mode a surface + 1px border + a soft shadow (`is-border` / `is-shadow`); in sketch mode the pen draws the border and the pen adds a "shadow", with the straight edge removed by the stylesheet (the `[data-rough="ready"]` rule). Positioning hangs on a wrapper outside — the skin adds `position: relative` to `.is-border`, and the absolutely positioned menu must not be pulled back into the document flow by it.

## What it costs

- The floating layer uses absolute positioning + `z-index: 30` only, with no measurement to flip it above when it passes the viewport edge. Enough, not a complete positioner.
- A multiple value is a list; if the host-side member takes only a scalar, do not turn `multiple` on — that is the host's trade-off, the renderer does not care.
- An expanded row carries one extra `display: contents` wrapper (to hang the reactive row on); it is transparent to layout, and whoever writes CSS never sees it.
- The keyboard is `Escape` only. Arrow keys, Home/End and type-to-filter are not done.

## In passing

`picker`'s option rows come from the `source` slot, not from `options` (`use_source_list` takes the value channel). That is existing behaviour, already recorded in ADR 0048; this round did not change it, only carried it over into ADR 0049's usage notes.