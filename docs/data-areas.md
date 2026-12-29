# Data areas: what a container draws, and from where

A node can hold content in four places: `children` (the drawing's own content — the container's default), `items` (row templates), a `source` (an address whose value arrives from outside), and `source.default` (a literal for value-bearing nodes). The containers differ in which of those they take and in how a `source` takes the area over. This document is the map; the authorities are the doc comments in `crates/ui_core/src/components/`, ADR 0020, ADR 0067 and ADR 0090.

## The four inputs

    children          nodes written at the call site: the default content, or the default items
    items             row templates (`RowLayout`): a template per `selector`, one default (ADR 0020, ADR 0090)
    source            {slot: "a.b"} — an address; the world writes the value
    source.default    a literal, for nodes whose source is data rather than a tree

`items` exists on the row-drawing containers `tiles`, `tree` and `picker` (picker uses it for menu rows, not for its folded face or pill segments). `source.default` matters for `addon`, `loom`'s fields, and value-bearing nodes (`text`, `image`); it is a value of the node's own kind, not a subtree — and on a container **in a layout** it is refused, because a container's default is its `children`.

`children` is not only a container's area. **Label-bearing controls** (`upload`, `button`, `link`) also carry `children`, but there it is the label drawn inside the control's own element; `source` / `placeholder` stays the string fallback (ADR 0077). `input` carries `children` as its **internal layout template**, not the value — a nested `{type: input}` node is the hole where the real editable control goes (a position token, not a second field; its optional `attrs.class` lands on the control root); no hole keeps children before the editable element; `source` / `tag` stay the value channel and children take no part in packing or reset (ADR 0082). None of these are content containers: they own no area, cast no list and take no `items`. The term "container" stays with the content-area nodes (`frame`, `tiles`, `tree`); it is not renamed to "layout container" because `frame` is the data area, `tiles`/`tree` are list views and `frame` is the data area and also carries optional head/open/place (ADR 0089). `children` means "this node's content": an area default on a container, the label on a label-bearing control, the internal layout template of a field.

## One owner (ADR 0067)

The three content containers no longer carry a merge policy: `attrs.mode` is gone, and the relation between a drawing's default and the world's rows is carried by the verb, not by a field. A default's semantics follow the slot's kind (ADR 0067):

    data slot (frame)     the slot has a node → draw it; the slot has none → read source.default
                          the default is read while rendering and never written into the slot — a
                          value has no increments, so overriding it is the only relation (ADR 0020 §9)
    list slot (tiles,     at the container's first draw, children are cast into the slot as rows; from
    tree)                 then on the slot is the list — append adds after them, set replaces them

Two shapes of use fall out of that, and they are the same shape after the first draw: **static** (children, no source, nothing pushed) and **dynamic** (an empty container, every row arriving as an action). The mixed shape — a default with rows appended after it — works because the default was cast once and became ordinary rows, addressable by `remove`, `move` and an id-carrying `patch` like any other. A container that must end up with only the world's rows is written whole with `set`, which casts without the drawing's rows: there is nothing to copy by hand.

A list slot carries one bit: cast or not. `None` = uncast, so the drawing's `children` speak at the next draw; `Some(rows)` = cast, rows possibly empty. `set []` writes it empty — the area is the world's and draws nothing; the empty form of `set` (no `data`) drops the entry, so the area is uncast again and the next draw casts.

`children` belong to one drawing: a container that draws a shared or dynamic list declares none — two views of one list differ in `items`, not in starting rows — and a second container on a cast name draws the slot and warns (recorded where "who wrote this name" already is — `reflux dests`, `/status`). And they are rows that exist, not an empty state: a cast slot with zero rows draws nothing, so "no rows yet" is its own node, never a member of the list.

A drawn row keeps its node (ADR 0068). Its identity is the key the list gave it — its `id`, or a key minted once when it arrived (a tree row is keyed by its path) — so a `patch` redraws that one row and leaves the focus, the scroll and the rest of the rows where they were, and an `append` builds one node instead of all of them.

## Writing a slot

`set` is the whole-slot write, and the payload's shape says what it means (ADR 0067):

    data: {type: …}      one node → the data table
    data: [{type: …}]    the rows of a list slot, written whole; `[]` writes it empty and takes
                         the area (the cast default does not return)
    data: null / absent  the name leaves every table, so the default draws again

Row-level writing is the actions' own business:

    append    one row or a batch (`data: {…}` / `data: [{…}]`); `position` is one landing spot for the batch, and the rows keep their wire order from it
    remove    one row, by its id
    move      one row, by its id, to another position — the node is not rebuilt
    patch     one value inside a row (or any node), by JSON Pointer; `id` anchors the row

Details that hold for all of them:

- Every row is an Accrete node; a row's identity is its own `id` (`""` = a positional row). `set` refuses a frame whose data carries a duplicate id, `append` refuses an id already in the list — the rows cast from the drawing included, since after the first draw they are the list's own — and `remove`/`move` refuse an id that is not there: the error stops at the boundary instead of reaching the keyed diff.
- `position` counts from an anchor end: `0` = the end (an append), a positive number counts in from the tail, a negative one from the head; out of range is refused, never clamped (ADR 0005).
- A list slot that is cast and empty draws nothing: the default items do not come back, because they were cast as rows and a whole-table `set` replaced them. Only the empty form of `set` (no `data`) returns the area to the drawing, which casts again at its next draw.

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
    items             the row templates: one per `selector`, indexed; one default for rows
                      that match none
    source            a list slot; the drawing casts its default items into it at the first draw,
                      and from then on the slot is the list

With no source the default items are the list — a table written once has rows. With a source, those same rows are cast into the slot at the first draw, so an `append` that arrives after (or even before) that draw extends the table instead of replacing it:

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
- `window`/`step` are built on keys, so they work on the default items too: a fixed list can be paged or stackd.
- `--tile-fields` carries the track list (`fields[].width`), so the header and the body cannot drift apart. `fields[].align` / `valign` place a cell's content inside its track (the cell box always fills the track); `attrs.rules` draws any subset of `outer-horizontal` / `outer-vertical` / `inner-horizontal` / `inner-vertical` (ADR 0094) — entry-axis rules on row boxes, field-axis rules centred in the track gap, absent = no lines.
- `attrs.overflow` (ADR 0099) is the geometry-overflow axis: `grow` (absent default; no wrap, the area grows along the main axis), `wrap` / `wrap-reverse` (cross-axis lines, mirrored), `stack` (1D `dir: row*` only: below the `24rem` CSS breakpoint the direct items take one line each). A 2D grid accepts only absent/`grow`; `wrap`/`wrap-reverse`/`stack` are refused at load. ADR 0110: `tiles` is its own scroll viewport on its flow axis (`overflow-y: auto` for col/wall, `overflow-x: auto` for row), so a bounded list scrolls without `.scrolly`.
- `attrs.min_column` (ADR 0096, revised by ADR 0099) is a CSS length parameter of `overflow: wrap` for a one-dimensional card wall (`d1`): equal columns that fill the row (`repeat(auto-fill, minmax(min(<value>, 100%), 1fr))`), with empty cells left at the end of a partial last row. It is valid only with `overflow: wrap` and `dir` absent/`row`; `fields`, a non-`row` `dir`, another/absent overflow refuse it at load. Flex `d1` without `min_column` stays the mode for content-sized cards and per-line distribution.
- `header.side: start | end` (ADR 0099; 2D only) places the header on the start/end side of the field axis; `wrap-reverse` no longer moves the header. `header` and `rules` both require non-empty `fields` (refused at load otherwise).
- `attrs.view` (ADR 0108) is the generic row query: `{slot?, scope?, path?, default?}` is read through the ordinary `Source` rules with a local default scope, carrying a FoF-compatible view value `{sort: [{field, order?}], filter?, page?, page_size?}` (`page_size: 0` = all rows, out-of-range page clamps to the last page). Filter runs first, then stable multi-key sort, then page; the answer is a projection over the list, so filtered-out rows stay in the slot and keep their keys. `field` names a `fields[].key` in 2D mode, a child (or nested descendant) selector in 1D, or a leading-`$` data-path expression over the row wire value; missing/null sort as null and missing fails positive predicate comparisons. The predicate vocabulary is FoF's closed set: `compare` (`eq`/`ne`/`lt`/`le`/`gt`/`ge`), `and`/`or`/`not`, `is_null`/`not_null`, `in`, anchored wildcard `like` (with optional `ignore_case`) and inclusive numeric `between`. A page projection applies before the layout `window`; static `default` with no `slot` is a literal view, and a slot-bound view is reactive (controls are ordinary fields/looms writing that slot). In 2D mode, leaf header cells are sortable when `view` is present: a click cycles `asc → desc → off` on that field and writes the same view state (via `ctx.merge_local` into the view slot, or a local override for a literal view); the cell carries `data-sortable`, `data-key`, `aria-sort` and `sort-asc`/`sort-desc` classes with a CSS arrow.
- `attrs.indicator: top | bottom | left | right` (ADR 0100; absent = `bottom`) is the built-in pager-bar state display on a windowed list: one thin bar per item/position, the window's first item highlighted (active full opacity, others half; flex shares the length; `--tiles-indicator-inset/gap/length/width/color/dim/offset` style it); it does not take input or write a slot. It is refused without `window`. `step: {slot}` stays the inbound control; no outbound `key`/`index`/`total` state field exists yet.
- A template is a node tree with an optional hole (ADR 0090): a nested `{type: tiles}` is the hole where the row goes; its `attrs.class` lands on the row root. Without a hole the template's own children render first and the row is appended after them (the implicit trailing hole — an empty wrapper frame behaves exactly as under ADR 0020's shell rule). More than one hole or a leaf template root warns and draws the row untemplated; a template that carries its own children keeps them.

Adding a source later does not reshape the node: the templates stay in `items`, and the default items are cast at the first draw after the binding — from then on `append` extends the list and a whole-table `set` replaces it. A table that must hold only the world's rows is written once with `set`, or declared without `children`, which casts nothing. A row that needs a selector-marked cell is a live row; a static table can write plain cells.

## tree — the same shape

`tree` takes the same three inputs: `children` are the default roots (a row's `id` is its path, `a/b`, so nesting is the prefix), `items` are the row templates (hole `{type: tree}`, same rules as `tiles`), and `source` is the list slot the rows come from — `children` are cast into it at the first draw, and the world's rows follow. Every structural gesture leaves as one uplink on `sink` (`{op: "move" | "delete" | "check", ...}`).

## addon — another interface, not another data area

An `addon` mounts an external ES module in place. The source is the module's payload, pushed as an `acc` generic value-layer payload (ADR 0080):

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

Children are not drawn — the module owns its own render loop and input events. The host provides the container, payload change notification and size. A chart, a 3D scene, an editor: anything with its own loop belongs here, and nothing about it competes with `frame`/`tiles`/`tree`.

## loom — a field aggregator, not a content container

`loom` has no `items`. Its children are written statically and walked once at mount (`collect`); a `source` fills the values of those fields but never their structure (ADR 0064).

- Fields are named by their own `tag`; a field is an `input`, a `picker` or an `upload` with a `tag` (an upload's value is a file record, its bytes hosted by `hooks.upload` — ADR 0074). The loom's own `tag` names *this loom* inside its parent, which is what makes nesting a single key instead of a flattened object (`outer > inner(tag: mention) > input(tag: q)` packs `mention`, not `q`). `attrs.flatten: true` pulls a direct child loom's keys into the parent's own scope instead — one level, a shared key space with collisions refused at load (ADR 0072).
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
