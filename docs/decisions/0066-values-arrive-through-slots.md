# 0066 — Values arrive through slots; a container does not fill its children's defaults

Status: **Accepted** (2026-12-12).

## Context

With `loom.source` in place (ADR 0064), the next proposal was to generalise it: let a loom — or
any container — update the *defaults and options of the components inside it*, so one record fills a
whole form or a whole static page. The questions that come with it:

- does the container **mutate the literals** (`source.default`, `options`), or is the object **merged
  at read time** (an ambient value in scope for the subtree)?
- if that works, does `panel` still need `shown`? Does `addon` still need `data`?
- and is the upstream already able to do this anyway, by addressing a path?

## The decision

1. **Literals stay literals, and the tree stays static.** A node's `source.default`, `options` and
   `placeholder` are what the page wrote; nothing at render time rewrites them. Both alternatives
   fail on their own terms: mutating a literal turns every node into state (nodes are shared
   `Arc<Accrete>`, so the same subtree drawn twice would carry two values), and a read-time scope
   makes a node's meaning depend on where it hangs, gives every literal inside the scope a
   subscription even when the scope is empty, and turns "where does this text get its value" into
   "some ancestor, maybe".

2. **Values arrive through the addresses that already exist**, and there are exactly three:

       the value plane   `vals` — page-local, written by a sink with a path (`scope: local`); this
                         is what `loom.source` and the bound panel read
       a node in a slot  `set` / `append` on a data slot; a `frame` bound to it draws it
       any path          `patch` (ADR 0005, RFC 6901) — the layout root (`slot: ""`), a list row by
                         id, or a data slot; upstream changes one value inside a node it already drew

   The third row is the json-render-style mechanism: a static subtree drawn by the page can be filled
   field by field without rebuilding it and without the renderer knowing what a "record" is. That is
   the spelling for "one object fills a template", and it costs no new concept.

3. **`loom` packs and sends; it does not distribute into other components.** `loom.source` fills the
   loom's *own* fields — the form's data, which is the loom's job (ADR 0064) — and stops at its own
   boundary. Inside that boundary it does change what the form shows: a field is one signal per
   `tag`, and the `input`/`picker` that named the tag renders from it, so a distributed value lands in
   front of the user exactly like typing would. What it does not touch is anything it did not collect:
   no field's `source` slot, no `source.default`, no `picker.options`, no sibling `text`, no
   `panel.shown`, and no nested loom that declared a `source` of its own. A loom that wrote there too
   would be an ambient scope with extra steps, and the object it carries would have to reach nodes
   that never asked for it.

4. **`shown` stays a channel.** The read half could be folded into a scope, but the write half cannot:
   dismissing a modal has to clear something. "The slot is empty, so the panel is absent" is one
   state; a value in an ambient object would have to be written back as `false`, which is a write
   channel plus a second state. `shown` is cheaper and has one meaning (ADR 0065).

5. **`data` stays on the node plane.** It carries a *node* — with identity, sharing and
   patch-by-pointer — which is how rows are keyed and how `addon` gets its payload. Values in `vals`
   are JSON without identity; moving `data` there would collapse two tables into one and lose the
   row.

6. **Page-local means page-local.** The value plane is written by the page's own sinks; upstream
   writes nodes. So a form prefill driven by a server is spelled as a node write (the server builds
   the subtree, or the static subtree takes a `patch`), not as a value write. `loom.source` reads the
   value plane and says so: `scope` on that channel has no remote half.

## Consequences

- "Fill a form from a record" has one spelling (the record goes into the value plane by an in-page
  sink, or into a node by the producer), and "fill a static template" has one (`patch` by path).
  Neither needs a new mechanism, and neither makes the tree mutable.
- No component carries a per-node subscription for a scope that may be empty; the cost of a static
  page stays zero.
- The honest limit: a server cannot write `vals`. That is ADR 0031's "local is a direction", not an
  oversight — and a page that needs server-driven values binds them where nodes live.
- `loom`'s doc and ADR 0064 name the plane explicitly, so a `source` on a loom is not mistaken for a
  node address.

## Alternatives, explicitly not done

- **Mutable defaults** — the tree becomes state, and shared subtrees disagree with themselves.
- **A value scope on containers** (`values: {slot: obj}` read by every literal underneath) — a new
  ambient mechanism, a subscription per reader, and a node whose meaning depends on its position.
- **`loom` as a general distributor** — a packer writing into components that never declared a
  channel is the scope again, with a name that hides it.
- **Moving `data` into `vals`** — loses row identity and sharing, and with them `append`/`move`/`patch
  by id.
- **Letting a panel's presence be a scope value** — it trades one read channel for a read plus a
  write, and for a second way to spell "absent".