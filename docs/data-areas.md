# Data areas: what a container draws, and from where

A node can be given content two ways: `children`, written where the node is written, and a `source`, an address whose value arrives from outside. Five containers do different things with those two, and the differences are not arbitrary — each one answers "what happens before any data arrives" differently. This document is the map; the authorities are the doc comments in `crates/ui_core/src/components/`.

## The two inputs

    children          nodes written at the call site
    source            {slot: "a.b"} — an address; the world writes the value
    source.default    a literal, for nodes whose source is data rather than a tree

`source.default` matters for `addon`, `loom`'s fields, and value-bearing nodes (`text`, `image`). It is *not* the same as children: a default is a value of the node's own kind, children are a subtree.

## frame — children are the default content

`frame` is the reference. Its header states the rule:

    bind.value.slot   slot has a value → draw the tree in the slot (with one fade in and out),
                      slot empty → draw children (the default content)
    no source         draw children

And it states why there is only one such component:

    Splitting them into two components amounts to asking the author to predict, while writing
    the layout, whether this block will later be filled with data — and static today, dynamic
    tomorrow, the type would have to change with it. A binding can be added later; a type cannot.

A local value that is not a tree logs a warning and falls through to the far side (`both`) or to the children.

## tiles — children are the items, or their templates

`tiles` is a list container: `fields` projects each item into cells, `header` names the columns, `window`/`step` decide how many items are on stage and what advances them.

Two sources of items, one list:

    source present    the slot owns the items; `children` are item templates (`Layout`), indexed
                      by `selector`, with one default template for items that match none
    no source         the children ARE the items — one child, one item

Until 2026-12-12 the second row did not exist: a `tiles` without an address drew nothing ("a list channel without an address has no items, not one"). That made a static table impossible without a slot, which is the same prediction the `frame` comment rejects. Now a table written once has rows:

```python
h.tiles(
    h.entry(h.text("华东", selector="地区"), h.text("120", selector="销量")),
    h.entry(h.text("华南", selector="地区"), h.text("95", selector="销量")),
    fields=[{"key": "地区", "title": "地区", "width": "6rem"},
            {"key": "销量", "title": "销量", "width": "4rem"}],
    header={"selector": "hd"},
)
```

Details that hold in both modes:

- Every item has a key: the item's own `id`, or a position-born `#n` that sticks to the item's identity (`tile_keys`). Selection, removal and stepping address keys, never positions.
- `fields[].key` matches a cell by its `selector`; a cell whose children are all `entry` nodes becomes nested rows (`entry_rows`, one level deeper per nesting).
- `window`/`step` are built on keys, so they work on static items too: a fixed list can be paged or rotated.
- `--tile-fields` carries the track list (`fields[].width`, `align` positions the cell inside it), so the header and the body cannot drift apart.

Adding a source later turns the same node into a live list; the children become templates at that point, which is why a static table writes plain cells and a live one writes selector-marked cells.

## tree — the same shape, still slot-only

`tree` also returns an empty div without a source (`use_source_id` → `None` → empty), and its children are row templates. It is the same "no address, no items" choice `tiles` just lost, for the same reason it was wrong there: a static tree is a legitimate page. The change is not made yet; this paragraph is the record that it is a choice, not a law.

## addon — another interface, not another data area

An `addon` mounts an external ES module in place. The source is the module's payload, pushed as CBOR:

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

Children are not drawn — the module owns its own render loop and input events. The host provides the container, payload change notification and size. A chart, a 3D scene, an editor: anything with its own loop belongs here, and nothing about it competes with `frame`/`tiles`/`tree`.

## loom — a field aggregator, not a content container

`loom` has no `source`. Its children are written statically and walked once at mount (`collect`).

- Fields are named by their own `tag`; a field is an `input` or a `picker` with a `tag`. The loom's own `tag` names *this loom* inside its parent, which is what makes nesting a single key instead of a flattened object (`outer > inner(tag: mention) > input(tag: q)` packs `mention`, not `q`).
- Initial values belong to the field nodes: `source.default`, packed into the shape the field's own `kind` names — a number field packs a number or `null` (unset, not zero), a switch packs `false`, anything else packs `""`. The loom does not override them; it collects them.
- `refresh` publishes the packed object at mount, so an outer loom can pack an inner one before anything is typed in it.
- It cannot dispatch a slot's tree into its children. Content is not data-driven here: a loom is where a group of fields is packed and sent (`sink`, `attrs.submit`), not an area that displays one.

## Choosing

    structural layout, maybe later a bound subtree    frame
    a list of items, static or from a slot            tiles
    a tree of items, from a slot                      tree (no static mode yet)
    its own render loop (chart, 3D, editor)           addon
    fields to pack and send                           loom