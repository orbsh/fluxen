# 0065 — Read channels are named, and a node has one address per name

Status: **Accepted** (2026-12-12).

## Context

A panel needed to say *whether it exists*, from a slot. The first spelling put that address in the
node's `source` field — the same word `frame`, `tiles`, `tree` and `text` use for "the value this
node draws". So one word meant two things: for a frame the slot holds a subtree; for a panel it held
a presence (any non-empty value) and the body came from `children`. The panel's own docs had already
noticed the strain (`PanelState::Bound` was named `bound`, not `source`, precisely because the
channel says where a *value* comes from).

Three shapes were on the table:

- a map of channels per node — `source: {default: …, shown: …}` — with `default` naming the ordinary one;
- attribute-level sources — any option's value may be `{slot: …}` (`attrs.width: {slot: w}`);
- a second *named* channel, declared by the node, in the same slot namespace.

## The decision

1. **A channel is a name with one meaning.** The wire vocabulary is `source` (the value this node
   draws — a subtree for containers, a scalar for leaves), `shown` (whether this area exists), `data`
   (the node in the data plane), `sink` (where this node writes). A node offers the subset that its
   shape has; it never re-uses one name for two meanings.

2. **A node has one address per channel, and no map.** The overwhelmingly common shape is one
   channel, often none. A map would make every node's wire rent a `{default: …}` wrapper for a
   possibility most nodes never use, and would push the same wrapper through the schema, the
   generators and every example. Adding a channel name is one word in the vocabulary
   (`tools/vocabulary.py: CHANNELS`) and one field on one node.

3. **A second address is composition or a path, not a second channel on the same node.** A page that
   wants a panel to exist while a slot is non-empty *and* to draw that slot's tree inside writes
   `panel(shown: s) > frame(source: s)` — two nodes, one address each. A page that wants two reads of
   the same slot writes two addresses into one slot with `path` (`{slot: detail, path: "/data"}`).
   Both already exist; neither needs a new mechanism.

4. **Attributes stay literal.** Attribute-level sources would (a) give every attribute two defaults —
   its own and `Source.default` — and with them a precedence question with no good answer; (b) turn
   every attribute reader into a reactive one; (c) double the generated schema, which is the one
   artifact a page author reads to know what exists. `shown` is not an appearance attribute: it says
   the area exists, which is the node's own value, not a property of its drawing.

5. **Unbound costs nothing.** An absent channel is `None`: no effect is created and no signal is
   subscribed. A page that never writes `shown` renders exactly as it did before the channel existed.

6. **The generator already had the shape.** `sink` is the one write; every other channel is a read,
   and the builder emits `as_source(<name>)` for it. The only thing missing was that the read branch
   was hard-coded to `source`/`data` — a bug that a third channel exposed at once (`panel()` emitted
   an `as_sink` line with no parameter). The branch now keys on `sink`, which is what the rule says.

## Consequences

- `panel` reads `shown`; `PanelPlace` + the channel's presence give the four cells (ADR 0030), so
  the `PanelState` enum is gone — two of its four combinations could not work and needed warnings.
- The schema and profile gain a channel *name*, not a shape: `"channels": {"shown": true}`, and the
  builder takes `shown=Source(slot=…)`. A future channel costs one word plus one field.
- Reading the same slot twice is now two nodes with two words, which is the honest spelling of "this
  area exists because of that data, and draws it".
- A page that wants an attribute from a slot has no spelling, by design. If that need becomes real,
  the cheapest answer is another named read channel on the node that owns the attribute — not a map,
  and not a union on every attribute type.

## Alternatives, explicitly not done

- **`Map<str, Source>` with `default`** — the wrapper lands on 100% of nodes to serve a case that
  composition and `path` already cover.
- **Attribute values as sources** — see §4; the double default is the defect, and the discoverability
  argument runs the other way: a named channel is in the schema, an attribute that may secretly hold
  a Source is not.
- **Keeping `state` beside `shown`** — two fields, one derivable from the other, and the illegal
  combinations exist only to be warned about. The enum's only job was to let a page say "follow the
  slot" while saying nothing about which slot; `shown` says both at once.
- **A generic `bindings` bag on every node** — the same as the map, with a vaguer name.