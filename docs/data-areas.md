# Data areas: what a container draws, and from where

A node can hold content in four places: `children` (the drawing's own content — the container's default), `items` (row templates), a `source` (an address whose value arrives from outside), and `source.default` (a literal for value-bearing nodes). The containers differ in which of those they take and in how a `source` takes the area over. This document is the map; the authorities are the doc comments in `crates/ui_core/src/components/`, ADR 0020 and ADR 0067.

## The four inputs

    children          nodes written at the call site: the default content, or the default items
    items             row templates (`Layout`): a shell per `selector`, one default (ADR 0020)
    source            {slot: "a.b"} — an address; the world writes the value
    source.default    a literal, for nodes whose source is data rather than a tree

`items` exists only on `tiles` and `tree` — the two containers that draw a list of rows. `source.default` matters for `addon`, `loom`'s fields, and value-bearing nodes (`text`, `image`); it is a value of the node's own kind, not a subtree — and on a container **in a layout** it is refused, because a container's default is its `children`.

## One owner (ADR 0067)

The three content containers take one rule:

    the slot has a value → draw it — the world owns the area
    the slot has none    → draw children — the drawing's default

There is no `attrs.mode` and no merge policy. A container is used **statically** (children, no source, nothing pushed) or **dynamically** (an empty container and every row arriving as an action). Mixing the two is expressible, and it is a trade: two write paths in the producer (insert into the layout, push into the slot) and two reads, because an analysis of the whole dataset merges both sources. That is worth paying when the data is mostly static and only occasionally updated. The renderer still keeps one owner per area, so the world's first write takes the area and a later update is the whole list — the chat shape is the payload's, not the merge's: history in one `append` batch (or one `set`), each new message appended after it.

The default is read while rendering and never written into the slot: the slot is the data plane, and a renderer that preloaded its own rows could not tell them from the world's on the next write or a replay (ADR 0020 §9). There is also only one kind of empty — an empty slot and a slot nobody wrote are the same state, because the default fills both.

## Writing a slot

`set` is the whole-slot write, and the payload's shape says what it means (ADR 0067):

    data: {type: …}      one node → the data table
    data: [{type: …}]    the rows of a list slot, written whole; `[]` is the clear
    data: null / absent  the name leaves every table, so the default draws again

Row-level writing is the actions' own business:

    append    one row or a batch (`data: {…}` / `data: [{…}]`); `position` is one landing spot for the batch, and the rows keep their wire order from it
    remove    one row, by its id
    move      one row, by its id, to another position — the node is not rebuilt
    patch     one value inside a row (or any node), by JSON Pointer; `id` anchors the row

Details that hold for all of them:

- Every row is an Accrete node; a row's identity is its own `id` (`""` = a positional row). `set` refuses a frame whose data carries a duplicate id, `append` refuses an id already in the list, `remove`/`move` refuse an id that is not there — the error stops at the boundary instead of reaching the keyed diff.
- `position` counts from an anchor end: `0` = the end (an append), a positive number counts in from the tail, a negative one from the head; out of range is refused, never clamped (ADR 0005).
- An empty list draws the default items again: that is what "the world has no data here" means. A container meant to hold only the world's rows is written empty in the layout, not emptied later.

## frame — children are the default content

`frame` is the reference. Its header states the rule:

    bind.value.slot   slot has a value → draw the tree in the slot (with one fade in and out),
                      slot has none → draw children (the default content)
    no source         draw children

And it states why there is only one such component:

    Splitting them into two components amounts to asking the author to predict, while writing
    the layout, whether this block will later be filled with data — and static today, dynamic
    tomorrow, the type would have to change with it. A binding can be added later; a type cannot.

A local value that is not a tree logs a warning and falls through to the far side (`both`) or to the children.

## tiles — children are the default items, items are the templates

`tiles` is a list container: `fields` projects each item into cells, `header` names the columns, `window`/`step` decide how many items are on stage and what advances them.

One list, three inputs:

    children          the default items — one child, one item
    items             the row templates: a shell per `selector`, indexed; one default for rows
                      that match none
    source            a list slot; once the world writes it, its rows are the list

With no source — and until the world's first write — the default items are the list, so a table written once has rows:

```python
h.tiles(
    h.entry(h.text("华东", selector="地区"), h.text("120", selector="销量")),
    h.entry(h.text("华南", selector="地区"), h.text("95", selector="销量")),
    fields=[{"key": "地区", "title": "地区", "width": "6rem"},
            {"key": "销量", "title": "销量", "width": "4rem"}],
    header={"selector": "hd"},
)
```

Details that hold in every combination:

- Every item has a key: the item's own `id`, or a position-born `#n` that sticks to the item's identity (`tile_keys`). Selection, removal and stepping address keys, never positions.
- `fields[].key` matches a cell by its `selector`; a cell whose children are all `entry` nodes becomes nested rows (`entry_rows`, one level deeper per nesting).
- `window`/`step` are built on keys, so they work on the default items too: a fixed list can be paged or rotated.
- `--tile-fields` carries the track list (`fields[].width`, `align` positions the cell inside it), so the header and the body cannot drift apart.
- A template is a container: its `children` is replaced whole by the row. A leaf type as a template renders an empty shell with no warning (ADR 0020 §7).

Adding a source later does not reshape the node: the templates stay in `items`, and the default items stay as the fallback. A dynamic table is the other shape — no `children`, and `rows`/`append` fill it from the first frame on. A row that needs a selector-marked cell is a live row; a static table can write plain cells.

## tree — the same shape

`tree` takes the same three inputs: `children` are the default roots (a row's `id` is its path, `a/b`, so nesting is the prefix), `items` are the row templates, and `source` is the list slot the rows come from once it is written. Every structural gesture leaves as one uplink on `sink` (`{op: "move" | "delete" | "check", ...}`).

## addon — another interface, not another data area

An `addon` mounts an external ES module in place. The source is the module's payload, pushed as CBOR:

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

Children are not drawn — the module owns its own render loop and input events. The host provides the container, payload change notification and size. A chart, a 3D scene, an editor: anything with its own loop belongs here, and nothing about it competes with `frame`/`tiles`/`tree`.

## loom — a field aggregator, not a content container

`loom` has no `items`. Its children are written statically and walked once at mount (`collect`); a `source` fills the values of those fields but never their structure (ADR 0064).

- Fields are named by their own `tag`; a field is an `input` or a `picker` with a `tag`. The loom's own `tag` names *this loom* inside its parent, which is what makes nesting a single key instead of a flattened object (`outer > inner(tag: mention) > input(tag: q)` packs `mention`, not `q`).
- Initial values belong to the field nodes: `source.default`, packed into the shape the field's own `kind` names — a number field packs a number or `null` (unset, not zero), a switch packs `false`, anything else packs `""`. The loom does not override them; it collects them.
- `loom.source` is an **object slot**, distributed by `tag` at every level: a field takes `object[field.tag]`, a nested loom takes `object[loom.tag]` and distributes that sub-object the same way. A slot value wins over `source.default`, so the same field carries a prefill (the slot, written before the form is used) and a live value (the slot, written while it is on screen). With no source declared, no effect is created and nothing is subscribed.
- `refresh` publishes the packed object at mount, so an outer loom can pack an inner one before anything is typed in it — and again after each distribution.
- It cannot dispatch a slot's tree into its children. Structure is not data-driven here: a frame replaces content, a loom fills values. The uplink is `sink` + `attrs.submit`; the source is a downlink only.

The field side — what a field can be, where its value comes from, and what leaves: `docs/forms.md`.

## Choosing

    structural layout, maybe later a bound subtree    frame
    a list of items, static, templated or from a slot tiles
    a tree of rows, static or from a slot             tree
    its own render loop (chart, 3D, editor)           addon
    fields to pack and send                           loom
