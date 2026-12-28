# External integration

For anyone who serves this renderer to a browser: a Rust gateway, a Python host, an embedded
page. It states what you reuse, what you must supply, the wire, how a frame becomes a screen, and
two worked examples — the prism venue (Rust, serving the built artifact) and reflux (Python, pinned
loom).

The rule the whole document is about: **the renderer never adapts to a host.** A host adapts to
the renderer: it supplies a transport and a boot, and speaks the renderer's wire.

## 1. What you reuse, what you supply

Reuse — the core, no I/O, no browser assumptions:

| crate | holds |
|:--|:--|
| `accrete` (+ `accrete_macro`) | the node vocabulary and the nine actions |
| `content` (+ `codec`) | `Outflow` / the action structs; JSON + `acc` codecs |
| `ui-core` (today `ui_leptos` minus boot) | `Ctx` (layout/data/list/vals/drag signals), `render::dispatch`, components, widgets |
| — (repo `assets/modules/forcegraph`) | the 3-D graph Addon module (camera, layout, picking) — no framework, no DSL, no protocol |
| — (repo `assets/`) | the sheets and the modules: static sources, not a crate. `ui-assets` only ever wrapped them for `manganis`, and that registry lost its reader when the dioxus backend went |

Deliberately NOT in that list: the boot (`ui_leptos`) with its JS host library (`fluxen-host.js`). They
are crates and files like everything else, but they are OUR host — supporting code the reference build
ships, not a surface a consumer depends on. The wire transport crate `transport-ws` has been retired:
the boot carries no socket (ADR 0040 and ADR 0044, revised 2026-12-22); the browser-side transport is a
host-supplied hook, and `fluxen-host.js` is one implementation of it. The criterion is one line:
`crates/` holds what ships (core, tools, and our own host); `assets/` holds page assets and the sources
of the JS/wasm modules a page loads; `examples/` holds runnable demonstrations of the wire. Core depends
on neither the boot nor the transport.

Supply:

1. **A transport** — in Rust one impl of `transport::Transport`; in the browser the JS hook
   `{emit(bytes), subscribe(push)}` passed to `mount(element, { transport })` or installed as
   `window.fluxenTransport`. Bytes out, a stream of raw frames in. It encodes nothing and interprets
   nothing; the crate's own header says so. `fluxen-host.js`'s `mountFluxen` supplies a WebSocket
   session as one such transport.
2. **A boot** — where the page comes from, where the socket is, whether the page gets a JS uplink
   handle.
3. **Frames** — the application's view operations, and a layout document if the application has a
   static skeleton.

The seam is exactly one constructor: `Ctx::new(transport: Rc<dyn Transport>, codec: ActiveCodec)`.
Above it nothing knows where bytes come from; below it nothing knows Accrete.

## 2. The wire

Downstream, a frame **is** the action list — the nine actions (`create` / `set` / `append` /
`move` / `remove` / `patch` / `tmpl` / `stamp` / `empty`) as an ordered array; `set` carries the whole-slot
write in three payload shapes of its own (ADR 0067). There is no envelope on this
side (ADR 0021 decision 6). `content` keeps only the actions and `Outflow`, and a host keeps an
envelope only when it has more than one kind of frame to categorise — prism does (`connected`,
`init.error`, `echo.result`); `stage` and reflux have a single verb each, so neither has one.

A frame is therefore an array, always — one action is a one-element array — and it arrives as either
a JSON array or an `acc` binary frame. Anything else is refused where it enters, with a message that
names the reason: the old envelope shape (a JSON object or a CBOR map) decodes to `frame is an envelope (map),
not an action list`, so a host that still sends `Message` sees why instead of a blank page.

Host verbs (`connected`, `login.result`, `turn.delta`) ride the host's own envelope, on the host's
own leg. The renderer never sees them and offers no filter — ADR 0003's `ev` gate left with the
envelope.

Upstream (page → host): `content::Outflow { dest, id?, data }` — the *destination*: which handler on the
host this interaction calls. It is deliberately not `slot`; the two directions are asymmetric. `event`
never appears on this wire (ADR 0023).

Codec: `acc` (the schema-driven binary encoding, ADR 0080) by default; the reading side
auto-detects the format per frame from its first byte, and `?codec=` pins only what the client
SENDS. A host may mix them freely. The text form is JSON.

Discipline: the frame's shape is checked at the producer, not hoped for at the renderer. An action
whose fields are wrong is a decode failure with a log, never a partial draw. `reflux/wire.py` in the
reflux repo is a complete worked example of that gate — closure over the vocabulary plus domain
checks, run where the frame is built.

## 3. The render pipeline — bytes in, pixels out

A frame is not a patch to a DOM. It is a write to a signal, and the signal is what redraws. Both
directions pass through one seam: everything below is `ui-core` plus the transport you supply.

### 3.1 Downstream: host → page → screen

1. **Bytes.** A host-supplied transport delivers them — the boot wraps the JS hook (`options.transport`
   or `window.fluxenTransport`), or a host's own Rust boot feeds the same trait. A read loop pushes
   every incoming frame into an unbounded channel — a string as its UTF-8 bytes, binary as-is.
   `Transport::on()` exposes that channel as `Stream<Vec<u8>>`. Your transport's job ends here: it
   encodes nothing and interprets nothing.
2. **Bytes into a queue.** `Ctx::new` spawns a loop that pushes each frame's bytes onto
   `ctx.transport.frame` — a pending queue (`RwSignal<Vec<Vec<u8>>>`), not "the latest frame". The
   read loop can take several frames in one poll while the effect only runs at a microtask boundary,
   so a single-value signal would let a later frame overwrite an earlier one: the layout pushed on
   connect disappears and the page stays blank. Order is semantics here, so the queue holds it. The
   socket is therefore never on the render path — Leptos does the scheduling.
3. **Decode.** An `Effect` on that queue drains the batch and decodes each frame with
   `ActiveCodec::decode::<Vec<Content<Accrete>>>` with the connection's fixed codec (ADR 0084; no
   per-frame version byte or format sniffing). A frame that does not decode is logged and dropped;
   it is never half-applied.
4. **Apply.** The action list applies in order, and each action writes exactly one signal:

   | action | writes | detail |
   |:--|:--|:--|
   | `tmpl` | the template table | `{name, params, data}`: a body with `type` is a node tree (instantiated by a `stamp` node), one with `action` is an op template (instantiated by a `stamp` action); `"$name"` values are filled in whole (ADR 0037) |
   | `stamp` | — (expands in place) | `{name, data}`: one parameter map expands to one action, a list of maps to a batch spliced in wire order at this position — the action list simply grows (ADR 0037) |
   | `create` | `ctx.layout` | the root document; the page's reactive root re-renders |
   | `set` | data slot `slot` | one named node |
   | `append` | list slot `slot` | row id read from `data.id`; duplicate ids rejected; `position` counts from the tail (0 = end) |
   | `move` | list slot `slot` | the row `id` must already be in the list; `position` counts like `append`'s but on the list with the row lifted out; out of range rejected |
   | `remove` | list slot `slot` | by row id |
   | `patch` | layout root, one list row, or a data slot | JSON Pointer (RFC 6901) into the node's WIRE shape; `slot: ""` = root, `id` set = that row, else the named slot |

   These writes read untracked and then `set`: dispatch runs inside the effect that consumes the
   frame, so a tracked read would subscribe that effect to the slots it is about to write.

   **One word, one meaning.** An address inside the tree is a `slot` — `create` targets the root with
   `slot: ""`, everything else names a slot (or a row of one, via `id`). The uplink is **not** a slot
   (`Outflow.dest`, and the `dest` of a node's `kind: dest`) — the two directions are not symmetric,
   so they do not share a word: downlink writes into a place in the page, uplink calls a handler on the
   host, and the shapes differ too. `event` stays with the DOM and with the host's own events
   (ADR 0022 for the slot, ADR 0023 for the dest).
5. **Render.** The tree is data. `render::dispatch` maps a node to its component (`gen_dispatch!`
   generates the match from `accrete`'s enum), and each component puts its body inside a closure over
   the slots it reads — `text_` through `use_source_value`, `tiles` over its list slot. A `set` or
   `append` therefore re-renders the nodes bound to that slot and nothing else: no diff, no virtual
   DOM — the signal graph *is* the update scope. An empty data slot renders nothing and occupies no
   space (ADR 0012), which is why a streamed paragraph can appear before the rest of its box exists.

A hole, and what fills it. The layout declares a slot by name; the producer writes that name:

```yaml
# in the layout (create)
- type: text
  source: {slot: intro}
```
```yaml
# a later frame
action: set
slot: intro
data: { type: text, source: {default: "hello"} }
```
`set` writes the slot; every node reading `intro` re-renders. To continue the same paragraph, send
`patch` with `slot: intro` and a pointer at the slot node's field — `patch` is the streaming verb;
`set` is the whole-value one. For a list, the layout supplies the shell and the row template:

```yaml
- type: tiles
  source: {slot: chat}
  children:
  - type: frame
    attrs: { class: [as-stretch, box, is-border, round] }
```
and each `append { slot: chat, data: { id: m42, ... } }` adds one row, keyed by `data.id`, so
appending does not remount the rows above it.

### 3.2 Upstream: page → host

1. **A component emits.** The node's exit is its `sink`: `Sink { dest, scope, path }` (ADR 0031 §2).
   A node that has one gets a closure from `use_target`, and that closure calls
   `ctx.emit(&sink, id, payload)`; a node without a `sink` gets none, because it only reads. `id` is
   the emitting node's own id (`None` = none); `payload` is whatever that component produced — a form
   value, a   drag cargo, a page number. A sink with no `dest` has nowhere to go: `emit` returns false
   and sends nothing. An `input`'s change reaches the loom on its own clock (`emit`: a 250 ms
   debounce by default, `{throttle: ms}` or `{debounce: 0}` otherwise — ADR 0032 §8), so a
   `submit: [change]` frame count is a rate the producer chose, not a keystroke count.
2. **`Event` goes on the wire.** `ctx.send` → `Transport::emit(transport::Event)` → the host's transport
   `emit(bytes)`, which builds `content::Outflow { dest, id?, data }`, encodes it with the codec the
   page was built with (JSON → text frame, `acc` → binary frame) and sends. A host transport queues
   emits made before its socket opens and flushes them in order on open (`fluxen-host.js` keeps a
   256-frame backlog), so an emit fired before open is not lost.
3. **`scope: local` never leaves the page.** A local write with `merge: true` merges the payload
   object's members into the root of the value in that slot and leaves the siblings alone (ADR 0106);
   without `merge` the whole `Outflow` is stored in the slot named by `dest`. A local emit and an uplink frame therefore carry one shape
   (ADR 0010), which is how the whole chain can be exercised with no socket at all.
4. **The page's own handle.** `mount()` returns a handle with `send(name, data)` on it; it funnels into
   the same `Ctx::send`. A page script and a component share one uplink and one frame shape.
5. **What the host receives** is `Outflow` and nothing else: `id` is the emitter, `data` is
   free-form and belongs entirely to the component that produced it. The renderer adds no envelope
   and no metadata of its own.

### 3.3 What this pipeline promises, and what it assumes

- **Order.** Actions inside one frame apply in list order; frames apply in arrival order.
- **Failure is per action and loud.** A rejected action logs and the rest of the frame still applies;
  a frame that does not decode logs and applies nothing. Shape errors are the producer's to prevent
  (§2) — a decoded-but-wrong frame can only be skipped, never repaired.
- **Addresses must resolve.** `patch` into an empty slot, `remove` of an absent row, `append` with a
  duplicate id are all "skipped, with a warning". A producer may send `create` and `patch` back to
  back; it may not assume the renderer replays or rewrites anything.
- **Nothing is stateful in the transport.** Reconnect and re-send the layout; the page is a
  projection of the frames it has received since it mounted.

### The transport is the host's

The renderer has no socket of its own (ADR 0040, revised 2026-12-22). Every mount needs a transport hook:
`window.fluxenTransport = { emit(bytes), subscribe(push) }` installed before mount, or the same object as
`mount(element, { transport })`. The boot reads it once, moves only bytes (the codec stays in Rust and
still comes from `mount(el, {codec})` / `?codec=`), and both directions go through it. A missing hook, or
one without `emit`/`subscribe`, is a mount error — there is no built-in socket to fall back to. Retry,
backoff and resumption are the host's business (ADR 0040 §3); `fluxen-host.js`'s `mountFluxen` is the
ready-made JS session: it builds a `sessionTransport` WebSocket with a dead window the page declares
(silence that means the link is gone, closed by the page itself after 10 s) and reconnection from 500 ms
doubling to a 10 s cap with jitter (ADR 0044). Its policy travels in `mountFluxen`'s options — `policy:
{dead: 0}` keeps no window at all off, `{retry: false}` turns reconnection off, and both numbers plus the
schedule can be written out; an unknown key rejects the call rather than being a knob that does nothing.
`mountFluxen` also supplies `host` / `path` / `query` and the session hooks `handshake` / `ping` / `open` /
`close`; the renderer's own `mount` takes none of those.

### Uploads: `hooks.upload` and `fluxen-host.js`

`upload` fields never put bytes on the wire (ADR 0074). The page supplies `mount(el, { hooks: { upload:
(file, { id, signal, onProgress }) => Promise } })`; the callback owns the protocol, credentials and
endpoint (FormData POST to an app framework, raw PUT, a presigned S3 PUT, ...), reports bytes through
`onProgress`, honours `signal` (aborted on re-pick/remove/reset/unmount) and resolves the JSON value the
field stores. The release bundle ships `fluxen-host.js` — zero-dependency ESM beside the hashed glue and
wasm — exporting `mountFluxen` and the default adapters `upload.multipart`, `upload.raw`,
`upload.presigned` and `upload.route` (progress, abort and error text already handled). Consumers import
it and pass endpoint/signer configuration instead of re-writing the XHR layer; a custom
`hooks.upload` function is always accepted as the escape hatch. A missing hook renders the field
disabled and warns; a missing configuration is an error at the call site, never a default endpoint.

## 4. The boot, and why it becomes its own crate

`ui_leptos::mount(element, options)` is the renderer's boot: the page names the element and passes the
renderer's own facts as data — `codec`, `config`, `hooks` (`create` / `slots` / `dests` / `upload`), and the
`transport` hook (required; or `window.fluxenTransport` installed first) — mounts the reactive root, and
returns this instance's uplink handle (`{ send }`). It owns no socket, no transport facts and no session
hooks: `host` / `path` / `query` / `policy` and `open` / `close` / `handshake` / `ping` belong to the JS
session layer, shipped in the release as `fluxen-host.js` (`mountFluxen(target, options)` builds a
`sessionTransport` and passes it as `transport`). A page that wants the defaults and no script gets them by
having `<div id="fluxen">` — our id, not the host's `#main` (ADR 0045) — and installing a transport
(`window.fluxenTransport`) before the module loads. A page that calls `init` itself must pass the wasm's path
(`init('/vendor/fluxen/ui_leptos-<hash>_bg.wasm')`): the hashed name is only known to the page trunk generates,
and `init()` with no argument looks for `ui_leptos_bg.wasm`, which does not exist. That is a good boot for a
**pinned loom** and a
bad fit for a host that re-wraps the core in its own binary.

Decision (2026-10-29): split `ui_leptos` into

- **`ui-core`** — `ctx` / `render` / `components` / `widgets`. No mounting, no transport.
- **`boot`** — `mount(element, options)`, the `#fluxen` default target, the uplink handle it returns. It
  wires no socket: transport is the host's hook, and `fluxen-host.js`'s `sessionTransport` is the JS
  implementation of it.

`fluxen` then has something to be a facade about: it re-exports `ui-core` always, and `boot` behind
a feature. The three consumption styles get names instead of folklore:

| style | who | reuses | supplies |
|:--|:--|:--|:--|
| core + own boot | nobody today (the road is there for a host that wraps the core in-process) | `ui-core`, `accrete`, `content` | its own transport, its own page entry |
| boot + own frames | prism (Rust, serves the artifact), reflux (Python, pinned loom) | the renderer boot plus a host session (`mount(el, opts)` + a transport hook; `fluxen-host.js` supplies the WebSocket session) | the frames and the host's transport; prism also the static root and `/app.css` |
| boot + own transport | a host that needs its own transport (ADR 0040) | the renderer boot (`mount(el, opts)`, the uplink handle it returns) | only the transport hook: `{emit(bytes), subscribe(push)}` passed as `transport` or `window.fluxenTransport`, bytes in and out; the codec stays in Rust |

The test for the two rows is who builds the socket, not who writes Rust: what prism writes in Rust is
the **producer** (gateway, identity, turns). On the renderer's side it serves the artifact, exactly as
reflux does — `crates/prism`'s only fluxen dependency is `content` (the wire vocabulary), with no
`ui-core` and no boot of its own.

### The transport hook: the only way bytes move

A host that needs POST + SSE, one socket shared with the rest of its page, auth headers, or its own retry and
backoff does not have to write a Rust boot — and does not have to build a second `ui-core` wasm either (what that
costs is ADR 0040 §2: it does not move the boot out of Rust, it only adds an ABI, a second codec home and a second
artifact). Every host supplies one transport hook, as a mount option or a global installed before mount:

```
window.fluxenTransport = {
  emit(bytes)      { /* one uplink frame, already encoded */ },
  subscribe(push)  { /* take the sink; hand every downlink frame to push(bytes) */ },
}
```

`fluxen-host.js` with `mountFluxen` is one implementation: given `host` / `path` / `query` / `policy` it builds
`sessionTransport` and passes it as `transport`; a host with its own socket writes the same object.

Rules: **read once, before mount** (`Ctx::new` consumes the transport, so it cannot be swapped later);
**bytes only** — the codec stays in Rust and still comes from `mount(el, {codec})` / `?codec=`; **missing or
malformed is a mount error** — there is no built-in socket to fall back to; **retry belongs to the host
transport** (ADR 0040 §3) — the renderer never retries; and `mount()` returns the same uplink handle whoever
carries the bytes, so page code never learns which transport is running. Every frame crosses JS↔wasm once each
way — there is no other path.

### What a page script sees

One factory call, one object back. `mountFluxen(element, options)` (or the raw `mount`) resolves to this
instance's uplink handle:

```js
const ui = await mountFluxen(document.querySelector('#main'), {
  codec: 'json',
  path: '/ws',
  hooks: { open: (h) => h.send('hello', where()) },   // every socket open, reconnects included
});
ui.send('nav', where());                              // anywhere later, e.g. a popstate listener
```

Three rules follow from that, and together they are the whole page-side contract:

- **The handle belongs to the mount, never to the page.** `window.fluxen` does not exist. It did until v0.3.10, and because it was one page-wide slot, a page with two regions had the handle of whichever mount ran last — `hello` and `nav` then rode one arbitrary render channel. Now a page that mounts two regions holds two handles, each on its own socket.
- **`open` is a session hook and is handed that same object**, once per socket open including every reconnect: `open: (ui) => ui.send('hello', where())` — an object, not a bare function. The host session layer receives it from `mount()` and calls `open` as soon as the socket is open; it can never be `null` there.
- **The automatic entrance has no handle.** `<div id="fluxen">` still mounts with all defaults (and needs a transport installed), but it hands its handle to nobody — a page that wants to send must call `mount` itself. That entrance exists for a static demo and for a host whose own boot is the caller.

Stable across all of this: the renderer option object (`codec` / `config` / `templates` / `transport` / `hooks` = `upload` / `slots` / `dests` / `create`), the host.js options (`host` / `path` / `query` / `codec` / `config` / `policy` / `templates` / `upload` / `transport` / `hooks` including the session hooks `handshake`, `ping`, `open`, `close`), the transport hook's `{ emit(bytes), subscribe(push) }` shape and its read-once rule, and the frame vocabulary itself.

Template definitions can be preloaded from URL before the first frame (ADR 0102): `mountFluxen(el, {templates: "/templates.json", …})` or a list of URLs fetches JSON definitions (`{name, params?, data}`, an array, or `{templates: [...]}`) before creating the session; `host.js` passes the resolved definitions to the boot as `templates`, `Boot::resolve` validates node templates and rejects a bad definition at mount, and `Ctx` registers them before the frame consumer runs. CSS stays in the stylesheets; a raw wasm `mount` accepts the same preloaded definitions list and does no fetching itself.

One more thing a page script has to know, because it moved: page options arrive as `data-<member>` attributes on **the element that was mounted**, not on `<html>`, and the stylesheet reads `[data-*]`. A page that turns those attributes into CSS variables reads them from its own region:

```js
const root = document.getElementById('main');   // not document.documentElement
root.style.setProperty(`--${member}`, value);
```

### Two regions that do not know each other

The ordinary mixed deployment: a floating chat window in a corner wired to the conversation backend, a status strip in the nav bar wired to the monitoring one. The two regions share nothing — no state, no turn, no socket — and that is a mount option, not a gateway:

```js
mountFluxen(document.getElementById('chat'), { host: 'talk.example:443', path: '/ui', codec: 'acc' });
mountFluxen(document.getElementById('nav'),  { host: 'ops.example:443',  path: '/ui', codec: 'json' });
```

`host` / `path` / `codec` / `policy` are `mountFluxen` arguments and each call's `sessionTransport` opens its own socket, so this is two WebSockets straight to two producers; nothing in the middle has to split them. Measured: two calls against two WS backends, each region drawing what its own backend sent, about 0.4 s after load.

The other shape is one backend driving several regions — then it is ONE instance with several slot names, and the isolation is the address model (a region is a name, not a socket): one ordering, one page turn, and every region on that page belongs to the same producer's picture. Which shape you want is decided by one question: do these regions belong to the same producer or not.

The address is a page fact, and it has exactly one owner. One page has one URL, so routing cannot be per region: the `popstate` listener belongs to the page, and it has to decide which handle the navigation is said on — telling both hands a monitoring backend a page it neither serves nor can answer for. The downward leg has the same shape: the reflux runtime's `mirror()` finds the path marker by id (`document.getElementById('reflux:path')`), so two producers drawing that marker means two writers to one address bar and the second producer's turns vanish without a word. A region that is not the address authority renders no path marker at all.

None of these names are fluxen's. The renderer's contract stops at `Outflow.dest`, an opaque string it never interprets; `hello`, `nav` and `location` are host vocabulary, and the hosts do not even share a dialect — reflux registers `reflux:hello` / `reflux:nav` as its own builtin names (`reflux/reflux/dests.py` keeps "the framework's own names" apart from an app's), while prism speaks `location`, an event it gates by path (an anonymous device never puts one for an `auth` page on the plane) and answers with a not-found notice when no booth claims the path (prism ADR-0060). Nothing in the renderer knows any of them, which is also why two instances cannot be reconciled inside it: it hands out two handles, and which of them speaks for the address is the page's decision.

## 5. Worked example — prism, the venue

Prism is a WS connection plane (gateway, identity, turns). Its renderer leg is `/channel`, and that leg
speaks **this** wire — not prism's own `{ev, args}` verb frames (those stay on `/ws`, the programmatic
leg for the CLI and peers — the stage precedent: `/channel` for the page, `/cli` for peers):

- **Layout.** The moment the socket opens prism pushes, waiting for no uplink: the credential
  fact first, then the shell (`shell.yaml`'s `create`: navigation plus one empty region per
  island), then this viewer's data frame, and finally announces `ui:connect` on the plane —
  whichever booth declared it answers with ordinary frames. There is no "ask for the layout" verb
  and no layout envelope: the layout is the connection's answer.
- **Prism's own verbs** ride its **own** leg and its own shape (`{ev, args}` on `/ws`), not the
  renderer's: the render leg carries action lists only and decodes nothing else (decision 6). Prism's
  verbs therefore stay entirely on prism's side, and a client that cares (a login form) reads them
  there.
- **Streaming.** The producer decides the format. Gravity's turn call takes a `protocol` argument:
  default `data` (raw deltas, for non-UI consumers), `fluxen` (view frames — `append`/`set` against
  the slot the layout declares). Application knowledge stays in the booth; the renderer stays
  generic; nothing about a slot name is compiled into the loom.
- **Auth.** Device identity on connect, `login` as an ordinary uplink, no wall: authentication is a
  business decision per event, and a purely reading layout declares none.
- **What prism supplies:** the transport (its `/channel` leg), the frames (layout + the application's
  view events), and — only if it wants to — its own page. Nothing is asked for on the client side:
  the layout is pushed the moment the socket opens, so the example loom works against prism
  unchanged.
- **What prism must NOT do:** teach `ui-core` about `{ev,args}`, or ship a second renderer.

## 6. Worked example — reflux, the Python host

Reflux is the reference host for the pinned-loom style: a Python producer builds SDK nodes and the
nine actions (`reflux/wire.py`), a static shell (`www/`) loads the pinned renderer loom, and the
page uplinks through the handle `mount()` returns. Its wire is the action list
itself — a bare array, field for field this document's contract.

Under the split it consumes **`boot`** (its loom is a boot build) and never the core directly. If
it ever needs in-process rendering it moves to core + own boot — a road with no consumer today, and
prism is not on it.

Two adjustments it owes to the current standard:

- **Public URL.** A release loom declares its mount point at build time. Both hosts serve the
  loom at the page root (the bundle IS the origin: `/` answers its `index.html`, and the artifact's
  own `/ui_leptos-….js` and `/assets/trait.css` resolve as built), so one root-relative build serves
  both — a host never rewrites the artifact's links and never builds twice for the mount point.
- **The uplink handle belongs to `boot`.** `reflux.js` takes the handle `mount()` returns; if its
  contract changes, it changes in `boot`, and reflux follows the crate, not the other way round.

## 7. What this document is not

- Not a second protocol. The renderer's vocabulary IS the wire's vocabulary; a host that needs
  something else sends more Accrete, not a new frame type.
- Not a prescription for the producer's language. Python, Rust, or anything that can write JSON or
  `acc` (ADR 0080).
- Not permission to teach the core about your transport, your auth, or your database. Those arrive
  as frames, verbs, and documents.

See also: `docs/decisions/0021-external-integration.md` (the decision this document explains),
`docs/PLAN.md` (the `ui-core`/`boot` split as scheduled work).