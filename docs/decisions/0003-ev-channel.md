# 0003 — A downlink message carries an `ev` operation channel

Status: **Accepted** (2026-09-25).

> **Superseded in part** (2026-10-29, ADR 0021 decision 6): the envelope — and with it the `ev`
> field — belongs to the host. What the renderer receives is the action list; there is no
> message-level operation channel and no "skip what you do not recognise" gate. A host that has
> to sort its own frames sorts them in its own envelope. The rest of this document describes the
> shape as it stood between 2026-09-25 and 2026-10-29.

## Background

The `Message<Accrete>` downlink frame had only `sender` / `content`. The UI's `dispatch_msg`
ran render operations on every frame that arrived (create redraws the layout, set/join writes a
data slot), with no dimension for "is this message for the renderer or for another consumer".

Two constraints argued for a top-level operation channel field:

1. Example and broadcast messages need to belong to exactly one operation class. The stage
   mirror's `/send` and the templates in examples are, in substance, "sent to the renderer";
   once a gateway forwards other instructions into the same stream, the renderer cannot take
   everything it is handed.
2. The front-end extension points were not yet shaped (the way plugins, shortcuts and
   notifications get consumed was not thought through), but the filter could be put in place
   first: an unrecognised operation channel never renders, it only leaves a log.

The name chosen is `ev` (distinct from `Influx.event`: the latter is a data slot name, such as
`login`, `chat`, and is addressing inside a render operation; `ev` is a message-level operation
class, and the two are not on the same layer). The value for the render operation class is
`draw` — shorter than `render`/`view`, and in conflict with no existing word.

## The decision

`Message<T>` gains a required top-level field `ev: String`, a sibling of `sender`/`content`:

```rust
pub struct Message<T> {
    pub ev: String, // the operation channel: "draw" = render; any other value is ignored
    pub sender: Session,
    pub created: Option<Created>,
    pub content: Vec<Content<T>>,
}
```

- The UI's `dispatch_msg` checks `ev` first: anything other than `"draw"` is logged at debug
  and returns at once, touching no layout/data/list slot.
- stage's `parse_kdl_to_frame` and every tool that produces a message fills `ev: "draw"`
  unconditionally.
- `Influx.event` keeps its meaning (a data slot name).
- The CBOR/JSON codec has no special case — a serde struct change IS a wire change, `ev` is
  required, and an old frame (no ev) fails to decode outright; the error reaches the UI's
  decode failed log.

## Consequences

- Breaking change to the wire contract: every `Message` construction site (stage/proto.rs,
  content/tests, a future gateway) has to add `ev`. No external producer depends on the old
  shape today, so it is affordable.
- Nothing inside a render operation (create/set/join addressing and merge semantics) moves.
- An extension channel goes from "change the `Message` struct" to "add an `ev` value + a new
  consumer"; the struct is frozen.
