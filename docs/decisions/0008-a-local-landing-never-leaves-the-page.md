# 0008 — A local landing never leaves the page

Status: **Accepted** (2026-10-01).

## Context

The requirement: clicking the channel list switches channel, clicking the menu switches page — every linkage between components happens inside the browser and should not make a transport round trip (uplink → server → back down; one click touring the world).

What stood on 2026-10-01: all three emit paths hardcoded the uplink — `use_target` (hooks.rs, the button/picker event closure → `ctx.send`), the input's Enter sending directly, and a form packing its fields and submitting under an event name — with no dimension on the landing at all; while the receive side already existed and was component-agnostic — `source` reads a named slot, text renders it, canvas reads it as its payload, `tiles` subscribes to it as a list slot. All that was missing was to move "an event's landing" from the server to a local signal.

A dead variant, `Target { target }`, had no consumer in the repo (the ui never read it, stage/examples never produced it). User ruling (2026-10-01): do not revive it — `Target` is too vague; delete it and use a local landing instead.

## The decision

### 1. The landing is a `scope`, not a new type

`Scope` is a closed enum (ADR 0031 §1): `remote` (the default, never written on the wire), `local`, `both`. A local landing is a `sink` carrying `scope: local`:

```yaml
sink: { dest: chan,  scope: local }   # write this page's value slot, no uplink
sink: { dest: gate.form }             # default remote: call a handler on the host
sink: { dest: chan,  scope: both }    # write the page first, then uplink — one exit, two destinations
```

`dest` is the name of that value slot. `dest` rather than `path`: a slot is the thing that holds a value, nobody walks along it; not `id` either — a node already has an id. One `sink`, one landing; when both are wanted, you do not add a second exit, you write `scope: both`.

**Two slot tables.** The tables on `Ctx` are **named after what they hold**: the `data` table (`slot_for_data`, Accrete display nodes), the `list` table (`slot_for_list`, rows), the `vals` table (`slot_for_value`, bare `Value`s); under the same rule `layout` has one root and is not a table. A local landing and an event subscription go through the `vals` table — event data is not a display shape, and wrapping it into a `text` node to push it into the `data` table is using a slot as a garbage chute. `scope: local` says the **direction** of this channel (no uplink), not the name of another table.

`Source` carries an optional `path: Option<String>` (a JSON Pointer, extracted inside the slot's node by its WIRE SHAPE, reusing ADR 0005's path lexical form, the read-only `get_at`). A subscription to a bare `Value` takes a path too; the shape belongs to the producer and has nothing to do with wire shape.

Emit semantics: a local write is always a **whole value** — a write is whole, extraction is the reader's business. The one exception is a sink that carries its own `path`, which merge-writes the named member (ADR 0031 §2), so a control changes only the member it owns and need not know the rest of the value.

### 2. The emitting side converges on one choke point

The three emit paths share `Ctx::emit(&Sink, id, payload)` (ctx.rs):

```
dest absent              -> false, nowhere to go, nothing is sent
scope has local, path    -> write_local_at(dest, path, payload)   // merge-write that one member
scope has local, no path -> the whole Outflow into the value slot named dest  // a local whole value
scope has remote         -> ctx.send(dest, id, payload)            // uplink (ADR 0023)
```

`use_target` (hooks.rs, button/picker and the like), the input's Enter and `loom`'s submit packing are only entrances to this helper. The local branch writes the same `content::Outflow { dest, id?, data }` — so one local emit and one uplink frame have one shape (ADR 0010), and the whole chain can be rehearsed without a socket.

The receive side reads in one place, `use_source_value`: `source.path` goes through WIRE SHAPE extraction. Every component that takes its value through it (`text`, `picker`'s value, `tiles`' list, canvas/chart/diagram's payload) is subscribable by nature, with no per-component rework.

Canvas's `host.send` likewise reaches only `ctx.send` — when Canvas later wants event binding (ADR 0007's follow-up), the landing mechanism has no special case for it. This ADR does not do Canvas event fields.

### 3. The wire surface keeps pace (the standing checklist when a channel changes)

- `stage schema` follows serde; the export side needs no hand edit (since ADR 0037 every arm carries its own `$ref`).
- The downstream client regenerates from a snapshot (reflux's `tools/sync_schema.py --write` → `gen_sdk.py`).
- Example: `examples/yaml/14.local_routing.yaml` (the menu picker emits into the `chan` value slot, the header subscribes to the same slot).
- The fluxora archive is untouched.

### 4. Edge and level (a convention, not a mechanism)

A value slot is level-triggered: write the same value twice and a subscriber sees no change. For a momentary event (an autoplay tick, "reset") to arrive reliably, the convention is that the payload carries its own distinguishing field (`seq` or a timestamp) — a whole-value write always produces a new value, so a comparison on the receive side decides "it really happened once". No event channel: a channel is a second addressing scheme, against the operation-layer unity of ADR 0005.

### 5. Explicitly not done

- Two-way sync (address bar / form write-back): it needs an origin marker or a same-value short circuit to keep reads and writes from forming a loop, and "the ambient origin" (popstate) is one entrance more than a component interaction — a unit of its own.
- Local derived expressions (badge counts, cascading options): a mini-language growing inside the wire violates the closed-vocabulary philosophy (the same criterion that cut the template's `{% %}`). Derivation belongs to the server: under a full WS the subscriber uplinks a query and the server pushes `set`/`patch` — that is the right answer.
- Transient interaction inside a component (hover/focus/drag): no cross-component consumer, so it enters no slot; it belongs to a signal inside the component and the wire does not know it.
- A server-side linkage table or routing DSL: a wire is declared by the producer of the layout frame (naming a slot in `source`/`sink` is the wire), and the UI core presupposes no business linkage.
- Fan-out/fan-in syntax between an event name and local slots: one exit, one landing; for more landings, put one more node in the layout.
- Local writes to a list slot (`append`/`remove` semantics): this ADR writes only whole-value replacement in the `vals` table. Streaming list linkage (appending rows to `tiles`) waits for a real need; semantically it is the same family as localising the landing of `Content::Append`.

## Consequences

- The exit's type is `Sink { dest, scope, path }`, the entrance's type is `Source { slot, scope, path, default }` (ADR 0039: a read and a write are not one type). The `target` kind is gone, so an old frame carrying it fails to decode — the repo's examples confirm no producer, and external producers (fluxora-era templates) get no compatibility anyway (the ADR 0005 precedent).
- The `emit` helper makes "uplink vs local" an explicit declaration in the layout frame for the first time; event semantics no longer imply "a server must exist".
- A pure-front-end linkage has zero RTT; the transport carries only the interactions that really need the server.

## Amendment 2026-12-28 (ADR 0106)

`Source.path` is now a data path expression (`$.a.b`, optionally a JSON literal template), not a JSON Pointer, and a local sink's member merge is `Sink.merge: true` — there is no `Sink.path`. The reasoning stands: a write is whole and extraction is the reader's business; the syntax and the flag are in ADR 0106.
