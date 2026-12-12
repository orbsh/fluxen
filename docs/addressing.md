# Addressing: the plane, then the pointer

There are two ways to say "change this one value". One is a single address space: a JSON Pointer that
starts at the document and walks down. The other is two: name the surface first, then walk inside it.
[json-render](https://json-render.dev) takes the first; this renderer takes the second. The decision
that a patch exists at all is ADR 0005; this document is about the address shape, and where the two
shapes are not interchangeable.

## One address space — json-render

json-render's spec is one flat document:

    { root: "main", elements: { "main": {...}, "card-3": {...} } }

Everything a producer sends is an RFC 6902 patch line against that document, so every path starts at
the root and spells the way down:

    /root
    /elements/card-3/props/text
    /elements/list-1/children/0

This suits its producer. A model writing the spec sees the whole document, so the document is the
only coordinate system it has; a path is exactly as long as the nesting is deep, and the client's
job is to apply ops to a document it already holds. What the address names is **position**: an
element id inside a table, an array index inside `children`.

## Two levels — the plane, then the pointer

Here an address has an outer part and an inner part:

    the plane   the layout itself (`slot: ""`), a named data slot, or one row of a list (slot + id)
    the path    RFC 6901, relative to the node that plane resolves to

    ctx.root.patch("/children/0/children/1", node)            the layout root
    ctx.slot("chat").patch("/children/2", node)               inside a named slot
    ctx.slot("list").patch("/value", v)   with id="m-7": inside one row, by identity

The choice is not "relative instead of absolute" — `ctx.root` is the same one-level shape json-render
uses, and it is the escape hatch when a producer really does think in absolute paths. The choice is
that the outer part is **a name the page already owns**: `frame(source=ctx.slot("chat"))` draws that
slot, `ctx.slot("chat")` writes it. The name is written once at the call site, so a patch does not
have to re-walk the layout to find the subtree it means.

    json-render    /elements/card-3/props/text
    layout root    slot:""      + /children/2/children/1/source/default
    named slot     slot:"chat"  + /children/1/source/default
    one row        slot:"list"  + id:"m-7" + /value/default

## Where the shapes are not interchangeable

**Identity vs index.** A row is addressed by `id`, not by position. `wire.patch(slot, path)` with an
`id` finds the row wherever it is, so a move does not invalidate an address, and two producers
patching different rows never race on an index. json-render's arrays are indices: `children/0` means
"whatever is first now". Positions are fine for a document a single producer owns and a bad address
for a list several writers append to.

**A name, or a path that repeats the layout.** `slot:"chat"` is one token; its one-level equivalent
is `/children/1/children/0`, which has to be recomputed whenever the page's static layout changes. The
two-level form survives an edit above it.

**One document, or two tables.** json-render has one store, so a pointer can reach anything. Here the
data plane holds nodes and the value plane holds values (ADR 0005, ADR 0066), and a pointer stays
inside the plane it started in. That is a limit — see below — and it is also why a patch cannot
accidentally reinterpret a tree as a value.

## What a patch cannot reach

The value plane (`vals`) has no remote half: it is written by the page's own sink with a path
(`scope: local`), never by the producer. So "the server changes a value by path" is spelled as a node
patch — replace the node that holds the value, or the node that renders it — not as a write into
`vals` (ADR 0066 §6). A producer that wants to fill a static template says
`ctx.root.patch("/children/…/source/default", "华东")`; one that wants to fill a subtree draws it from
a slot and writes the slot.

## Why the second level is worth the extra word

- The producer and the page share a vocabulary: the slot name is the same string in the layout and in
  the handler. A path is a second, parallel description of the layout that drifts silently.
- Identity: rows move, ids do not.
- Bounds: a patch inside `chat` cannot address `sidebar`, even by a typo, because the plane name
  resolved first.
- Types: each plane says what its contents are, so a pointer's meaning is known before it is followed.

What the first shape has that this one does not: a model can emit paths without knowing any names,
because the document is the naming. That is a real advantage for a generative producer, and it is
available here too — `ctx.root` plus a full path — for producers that prefer to address absolutely.

## Streaming

json-render streams patch lines while the spec is still being written; the client applies each as it
arrives. A patch here is the same shape — one node (or one value) at one path — so a streaming
producer is expressible without changing the wire. Today the producer is a Python handler holding the
whole record; nothing in the address shape depends on that.