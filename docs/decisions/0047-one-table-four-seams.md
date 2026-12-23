# 0047 — One table of hooks, four seams

Status: **Accepted** (implemented; the unit tests are still owed). Revised 2026-12-22: `open` / `close` are
the host session layer's hooks (`fluxen-host.js` `sessionTransport`), not the renderer's; the renderer's
mount hooks are `create` / `slots` / `dests` (plus `upload`, ADR 0074).

## Problem

Besides "settings arrive as data" (ADR 0045), a host needs four things from the renderer: to know
when the connection opens and closes, to know when the whole page is repaved, to observe one slot's
value, and to rewrite the uplink payload. All four live in the same lifecycle, and scattering them
across four mount parameters would leave "what happens between this page and the renderer" with
nowhere to be read in one place; and the uplink rewrite has to go through the same entry as the
downlink observation, or the host has to remember two sets of addresses.

## Decision

```js
await mountFluxen(el, {
  codec, path, query,
  hooks: {
    open:   (send) => send("identify", { token }),        // session hook: every socket open (reconnects included)
    close:  () => {},                                      // session hook: socket closed
    create: (root) => {},                                  // renderer hook: the root was replaced: a full repave
    slots:  { "ui:token": (value) => {}, "*": (value) => {} },   // renderer hook
    dests:  { "*": (dest, data) => data },                 // renderer hook
  },
});
```

Since 2026-12-22 `open` / `close` are called by the host session layer (`fluxen-host.js`'s
`sessionTransport`), which owns the socket; the renderer's `mount` takes `create`, `slots`, `dests` (and
`upload`, ADR 0074). The two tables are one object on a page with `mountFluxen`, so the seams read as one
table from the host's side.

### The criterion: by action, not by "is there a slot field"

`create` carries `slot: ""` — that is the **root**, not an absence. Using "is there a slot" as the
criterion would make the root slot a grey zone and would also miss a future `set` aimed at the
root. So: `create` gets one seam, and the other actions enter the `slots` table by **the slot they
write** (`remove` included, with an empty value).

### Implementation shape (settled while writing the code, not the first sketch)

- **No JS functions inside `Ctx`**. `Ctx` is captured by view closures, so it must be
  `Send + Sync`, and `js_sys::Function` is neither; `SendWrapper` gives `Send` only, and into an `Arc` it
  still fails. The answer is not a channel — wasm is single-threaded, so calling a function is just
  executing it on the JS side — but: **the functions live in a `thread_local!` table and `Ctx`
  holds only an id**. The adapter closure captures a `u32`, `Send + Sync` by construction.
- **`open`'s argument is the page's uplink handle** (`mount()`'s return value; it is filled in as
  soon as `Ctx` is built, so it is always there by the time the socket opens). `open(send)`'s
  `send` is that, with no second source.
- **`slots` merges on a map, not a queue**: `set` only overwrites `pending[name]`, and `drain`
  runs once at the end of each batch in the Effect that consumes frames. That needs no scheduler
  (`spawn_local` is unavailable in this crate: it compiles for the server too) and keeps a host
  callback out of the write that triggered it.
- **`create` is reported where the layout is replaced** (renderer); `open` / `close` by the host session's
  `sessionTransport` (`fluxen-host.js`): `open` after the outbox flush (so the host's first sentence is this
  connection's first frame), `close` after unsent frames are dropped.

### Five semantics

1. **`open` runs on every connection** (the first and every reconnect). Frames the transport
   `emit`s before open are queued and flushed in order at open (`fluxen-host.js`'s `sessionTransport`,
   backlog up to 256 frames), so the first sentence said in `open` is not lost and sits ahead of every
   queued uplink.
2. **At `close`, unsent frames are dropped and logged**, never carried to the next session — a
   "clicked a button" action from the previous session resent into the new one is a duplicate
   submission nobody claims.
3. **`create` fires on every root replacement**, including the repave after a reconnect; it
   produces no synthetic "all slots went empty" notice. Repaving the page is not "these slots were
   written empty", and above all must not make the host wipe what it has stored itself.
4. **`slots` notifies after the value lands**, runs in a microtask, merges same-named slots within
   one microtask (the latest value only), and catches and logs each callback's exception separately
   (one subscriber's error must not become a blank page). Subscriptions are established once at
   mount (there is no late-subscribe API), and slots are empty at mount while frames arrive after
   it — drain has delivered every `set`; "replay the current value" is needed only if late
   subscription exists one day, and today there is no such path.
5. **`dests` runs synchronously before encoding**, named matchers ahead of `*` (within a group, in
   registration order); each rewriter returns one of `Keep` / `Replace(data)` / `Drop`. **A throw is
   a `Drop`**: the frame is discarded and logged — a throwing rewriter may be exactly the redaction
   or the authorisation one, so the unrewritten original payload is not a safe fallback (never send
   half a product). All it blocks is this frame; it is not on the rendering path.

## Why Not (a token stamped on every uplink)

A credential is a **connection-level** fact, not a message-level one. On a persistent connection,
sending it once is enough; there is exactly one occasion to say it again — a new socket (a
reconnect), and that is `open`. Stamping per message would put the same bytes on every frame and
would also make readers think this is a stateless request.

## Cost

- The renderer gains an API surface (four callbacks + call timing + exception isolation +
  unsubscribing). These semantics drift apart if they are not fixed, which is why they are in the
  five rules above rather than in a comment.
- The host must decide for itself "where my session lives" (storage, the address, or issued by the
  server). This is exactly ADR-0046 continued: the renderer provides the seams, the host provides
  the opinion.