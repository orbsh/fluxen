# Frame: content, head/body, open state and place

`frame` is the only content/area node (ADR 0089). It absorbed `panel`: a field shell with a label on its border, a disclosure that shows one summary line when collapsed, a popup, a drawer and a modal are all the same node with different optional parts.

## The node

- **body** — `children` is the default body; `source` is a data tree slot that replaces the body when the slot holds a node (ADR 0067). The head is never replaced by `source`.
- **head** — optional, one always-visible node. A summary line, a trigger, or a field label. It stays visible when `open` hides the body.
- **open** — optional, explicit body visibility. It is never inferred from the body slot being empty. Three forms:
  - `open: true` / `open: false` — fixed visible / hidden, no toggle. Absent `open` means always shown (the plain frame).
  - `open: {toggle: false|true}` — a local switch with its initial state. Clicking head toggles it.
  - `open: {slot: "name", scope?, path?}` — a boolean read channel. `true` shows the body; `false`, absent or empty hides it. Opening is a producer write; closing clears the slot (Esc, click outside, dismiss, or head press where applicable).
- **place** — `attrs.place: inline | anchor | viewport`, default `inline`.
  - `inline`: body in flow below head; open hides/shows it. Disclosure when `open` is a toggle; conditional inline area when `open` is a slot. With a head, `attrs.head_pos: {h, v}` attaches the head to the body border at that spot (`{h: left, v: top}` = top-left corner) instead of keeping it in normal flow (ADR 0097).
  - `anchor`: head in flow, body floats beside it in the top layer. Requires a head and a stateful `open`. `attrs.direction` is the two-axis `Spot` placing the body relative to the head; default `{h: left, v: bottom}` (below, start-aligned).
  - `viewport`: body overlays the viewport. With `{toggle: …}` it is a drawer (head is the trigger, `direction` picks the edge); with `{slot: …}` it is a modal (head optional, inert when present, `dismiss` clears the slot, `pos`/`width` apply).
- Frame attrs also carry `direction`, `head_pos`, `dismiss`, `width` and the flattened `pos` (the old panel attrs). `direction` is a two-axis `Spot` (`h: left|center|right`, `v: top|center|bottom`) for the anchor body or the viewport drawer edge; there is no `U|D|L|R` spelling (ADR 0097).

There is no `panel` node and no `shown` channel. `source` (content) and `open` (state) are two named read channels on one frame; ADR 0065 allows one address per named channel (the same shape already exists on `input`/`upload`/`picker`/`addon`).

## Visibility is not content

An empty body slot is valid content (a list with no rows, an empty text). Hiding a region is a state, not an empty-body trick:

- a body whose `source` slot is empty still shows when `open: true` (or absent);
- a non-empty body hides when `open` is false.

## Examples

Field shell (label on the top border, always shown):

```yaml
type: frame
attrs:
  class: [field-float]
head:
  type: text
  attrs: {format: plain, class: [field-float-label]}
  source: {default: "邮箱"}
children:
  - type: input
    tag: email
    kind: text
  - type: text
    attrs: {format: plain, class: [field-hint, error]}
    source: {slot: error_email}
```

Disclosure (collapsed shows the head line; expanded shows head + all of the body):

```yaml
type: frame
head:
  type: text
  source: {default: "高级设置"}
open: {toggle: false}
children:
  - {...}
```

Popup bound to a boolean slot (autocomplete):

```yaml
type: frame
attrs: {place: anchor, direction: {h: left, v: bottom}, dismiss: true}
open: {slot: compose.menu, scope: remote}
head:
  type: input
  tag: q
  emit: {debounce: 250}
children:
  - type: frame
    attrs: {class: [pad-x-sm, pad-y-sm]}
    children: [...]
```

Modal:

```yaml
type: frame
id: login_layer
attrs: {place: viewport, dismiss: true}
open: {slot: login_modal, scope: local}
children:
  - type: loom
    sink: {dest: login}
    children: [...]
```

## Closed body lifecycle

The body stays mounted while closed; closing hides it (`display: none` / out of the top layer) and does not unmount it. Drafts, scroll positions, focus and local field state survive collapsing and reopening; slot writes keep updating a hidden body, so opening shows the latest value.

## What a plain frame pays

The usual frame — no `head`, no `open`, no `place` — takes the unchanged plain path in `frame.rs`: same DOM (`div.frame …`), same classes, same source/children rendering, same drag/sink handling. The new model adds only optional struct fields (`head`, `open`, and the panel attrs moved into `FrameAttr`); the renderer branches into `area.rs` only when `head` or `open` is present or `place != inline`. Declaration complexity for common frames is unchanged; runtime cost for them is one option check per node, and a disclosure/frame replaces two nodes (`panel` + inner `frame`) with one.

## Related

- [forms](forms.md) — field kinds and the field-shell composition
- [data areas](data-areas.md) — what draws in which container
- [loom](loom.md) — fields and the sending exit
- ADR 0089 — this model; ADR 0030 — the retired panel model
