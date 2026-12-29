# Fluxen

[中文版](README.zh-CN.md)

AI-native UI rendering library: Accrete DSL + Leptos rendering + operation protocol (create/set/append/move/remove/drop/patch/tmpl/empty) + `acc` binary codec (ADR 0080). Carved out of Fluxora (the event-bus/Gateway half became [Prism](../prism/); Fluxora itself is migrating to Leptos and keeps its name).

Design: [Fluxora 架构](https://github.com/orbsh/wiki/blob/main/projects/fluxora-architecture.md) (wiki — Accrete DSL, operation protocol, codec decisions all documented there).

Component guide for AI frame authors: [llms.txt](llms.txt).

## What moved in

- **Accrete DSL** (`accrete` / `accrete_macro`): closed typed enum, `#[serde(tag = "type")]`, Bind system, JsonSchema validation for AI generation
- **Operation protocol** (ADR 0005, replaced the original streaming merge): create/set/append/move/remove/patch/tmpl/empty actions; `set` writes a slot whole — one node, a list's rows, or nothing (the name ends, ADR 0067); `move` reorders a row already in a list, without rebuilding it; `patch` addresses any node by JSON Pointer into its wire shape; `tmpl` registers a stamp definition — a node tree whose `"$name"` values are filled in whole (ADR 0037)
- **Codec** (`codec`): `ActiveCodec` enum dispatch (Json/Acc), URL-param handshake pinning, `encode_ws()` helper

## Position

Rendering layer only — no event bus, no gateway, no transport. Upstream (Prism / Aura realm / any producer) sends Accrete operations; Fluxen renders and applies them. The thick-shell principle stays: AI generates schema-validated structured JSON (content + structure), the framework owns styling and rendering determinism.

Integrating it into a host (a gateway that re-wraps the core, or a server that serves a pinned
loom) is a documented contract, not folklore: [docs/external-integration.md](docs/external-integration.md)
(English) · [中文](docs/external-integration.zh-CN.md). The rule it states: the renderer never adapts
to a host — the host supplies a transport and a boot and speaks the renderer's wire.

Styling is the renderer's own, and it is deliberately not Tailwind:
[docs/why-not-tailwind.md](docs/why-not-tailwind.md) (English) · [中文](docs/why-not-tailwind.zh-CN.md).

json-render solves an adjacent problem and is deliberately not the render layer — a frame is not a
document, in its coordinates, its operations, its writes, and its address shape:
[docs/why-not-json-render.md](docs/why-not-json-render.md) (English) · [中文](docs/why-not-json-render.zh-CN.md).

Forms are a `loom` around tagged fields — one field several controls, a value that can arrive by tag while the form is on screen, and one exit per submission: [docs/forms.md](docs/forms.md) (English) · [中文](docs/forms.zh-CN.md). The loom mechanism itself — the field walk, nearest-loom triggers, packing/nesting/flatten, reset/sends/busy, and how buttons and input templates stay on the enclosing loom — has its own reference: [docs/loom.md](docs/loom.md) (English) · [中文](docs/loom.zh-CN.md). The box that carries content, a head, an explicit open state and placement (frame absorbing panel, disclosures, popups, modals and field shells) is documented at [docs/frame.md](docs/frame.md) (English) · [中文](docs/frame.zh-CN.md). Bento-grid card composition, grid-span traits, the opt-in squircle corner and the responsive span reset: [docs/bento-grid.md](docs/bento-grid.md) (English) · [中文](docs/bento-grid.zh-CN.md).

## Architecture at a glance

Fluxen is the render layer of a three-layer stack: a reSKILL application runs on Reflux, Reflux produces frames, and Fluxen draws them. The renderer knows nothing about either layer above it; it owns the vocabulary, the drawing, and the determinism, not the event bus, the gateway, or the transport.

The engine is four pieces:

- `accrete` / `accrete_macro`: the closed typed node vocabulary (`#[serde(tag = "type")]`) with schema validation for generated UI. A node is data; the renderer is the only thing that knows how to draw it.
- The Leptos renderer: Rust compiled to WebAssembly, fine-grained reactivity with no virtual DOM; the release wasm is about 3 MB.
- `codec`: `acc` (the schema-driven binary encoding, ADR 0080) and JSON codecs selected per frame from the first byte of each incoming frame, so a gateway may mix encodings; `codec` also carries the page's own send format.
- `chart`: native FoF chart (ADR 0112). Its payload comes from `data` slots (`{spec, data?, state?, style?}`), `updates` list rows apply FoF deltas, and interactions emit to `sink`. No FoF Addon or g2chart module remains.
- `assets/modules/*`: the Addon renderers (editor, diagram, 3dbrowser, splatviewer, forcegraph). They are loaded on demand and only when their payload is non-empty; they are not compiled into the core bundle.

A frame **is** the action list — a JSON array or an `acc` binary frame, with no envelope around it. There are eight actions:

- `create`: replace the one layout root (`slot: ""`) — the whole page, rebuilt.
- `set`: write a slot. The payload's shape says which table and which meaning (ADR 0067):

      data: {type: …}      one node → the data table; a node bound to that slot draws it
      data: [{type: …}]    the rows of a list slot, written whole; `[]` takes the area empty
      data: null / absent  the name leaves every table, so a container's `children` draw again

  A list slot holds one node per row. `tiles` and `tree` cast their `children` into it at the first draw, so an `append` extends the drawing's rows instead of replacing them, and from then on there is one table and one key space — `remove`, `move` and an id-carrying `patch` address the cast rows like any other. A duplicate row id inside `data`, or a row whose subtree closes a slot cycle, refuses the frame with a warning.
- `append`: add one row, or a batch of them (`data: {…}` / `data: [{…}, …]` — the verb says *add*, the shape says *how many*). `position` picks the landing spot for the whole batch: `0` (the default, and left off the wire) is the end, `+n` counts in from the tail, `-n` from the head; out of range is refused, never clamped. A duplicate `id` — against the list or inside the batch — refuses the action whole. A batch is one write: one list copy, one diff, so a server may batch for throughput without changing the wire.
- `remove`: drop one row, by its `data.id`; a row that is not there is refused with a warning.
- `move`: put an existing row at another position, without rebuilding it — its focus, animation and scroll position survive. `position` is `append`'s vocabulary, counted with the row lifted out.
- `patch`: change one value by JSON Pointer (RFC 6901) into a node's wire shape, with `op: "replace"` or `op: "append"` (string concatenation or array growth, for token streams). Three planes: `slot: ""` is the layout root, `id` set is that list row, anything else is the named data slot.
- `tmpl`: register a stamp definition — a node tree whose `$name` holes are filled in whole (ADR 0037).
- `empty`: a no-op.

`Source` and `Sink` are the two directions of binding: `Source { slot?, scope?, path?, default? }` reads a value (with `remote` / `local` / `both` scope; `path` is a data path expression, ADR 0106), `Sink { dest?, scope?, merge? }` names where an interaction goes. A `loom` groups tagged fields into one object and owns the submit timing (`enter` / `button` / `change`), send count, reset behavior, and its instance `id`; fields themselves do not carry a network exit. `merge: true` on a local sink merges the payload's object members into the slot root; without it the local write stores the `Outflow` wrapper.

A container's default is not a merge policy (ADR 0067); the verb carries the relation. A `frame` binds a data slot and reads its default while the slot is empty — a value has no increments, so overriding it is the only relation. `tiles` and `tree` bind list slots and cast their `children` as rows at the first draw: `append` adds after them, a whole-table `set` replaces them, and a container that must hold only the world's rows is written once with `set`. A list's default belongs to the drawing that cast it — a second container binding a cast name draws the slot and warns — so a shared or dynamic list declares no `children`: they are rows that exist, not an empty state, and two views of one list differ in `items`. `source.default` belongs to value-bearing nodes; on `frame`, `tiles` and `tree` in a layout it is refused.

Components space with padding (`pad-*` / `gap-*`), never margin; the sketch border follows the same rule and is drawn on the padding box. A page mounts the renderer with `mount(el, options)` and may supply a `transport`, `query`, and the four hook seams (`open` / `close`, `create`, `slots`, `dests`). `stage` is the development gateway: WebSocket mirror, console REPL that prints both directions as YAML, static/proxy server, protocol validation, and a proxy to `trunk serve` for a hot rebuild.

## Layout: padding, not margin

A Fluxen component spaces itself with padding, not margin. The layout vocabulary has `pad-*` and `gap-*` but no `m-*`: a node's inner space is its padding (`.box`), and the distance between siblings belongs to their parent's padding or `gap`, never to a child's margin. This is what lets boxes nest freely: a child cannot drag an outside gap into a parent that did not ask for one, and the child keeps its own whitespace when it is moved. The sketch border follows the same rule — it is drawn on the padding box, so a stroke cannot fall into a margin where an ancestor's clipping would cut it. The browser's default margins on prose elements (`p`, `nav`, headings) are reset-level typography, not component spacing.

## Mounting it in a page

The renderer is a library, not an application: a page names an element and passes its settings as data (ADR 0045). It ships no socket of its own (ADR 0040): the host supplies the transport. The release's `fluxen-host.js` wraps that for the common case — `mountFluxen(target, options)` loads the wasm, owns the WebSocket session (reconnect, dead window, optional `handshake`/`ping`/`open`/`close` session hooks) and supplies the upload adapters. A host with its own transport calls the raw `mount(element, options)` from the glue with a `transport` object (or installs `window.fluxenTransport` before mounting). There are no transport attributes — the only one is `data-codec` on `#fluxen`, which the page's own snippet writes — so the question "which of my two configurations wins" does not exist. The address is not an input at all (ADR 0046): the snippet reads `?codec=` and hands it in, and a token is just another entry in `query`.

```html
<div id="app"></div>
<script type="module">
  import { mountFluxen } from '/vendor/fluxen/fluxen-host.js';
  await mountFluxen(document.querySelector('#app'), { codec: 'json', path: '/ws' });
</script>
```

`mountFluxen(target, options)` (fluxen-host.js) fields, all optional:

- `host` — where the socket goes; absent means the document's own host.
- `path` — the socket's path (default `/channel`), which must start with `/`.
- `codec` — what this page *sends*: `acc` (default) or `json`. What arrives is detected per frame, so a gateway may mix encodings freely.
- `query` — extra parameters for the socket's address (`Record<string, string>`), order kept, each escaped; what the keys mean is the host's business. A **token** rides here: one more query parameter, not a special setting.
- `config` — the slot this page's options live in (`__CONFIG__` by default); an empty string says this page has no option slot at all (ADR 0038).
- `policy` — the socket's own numbers: `{dead, retry: {base, max, jitter}}` (ADR 0044 §2). `dead` is the inbound silence that means the link is gone (absent or `0`: no window); `retry: false` means one connection, then a terminal `closed`. The session layer never asks "are you there": that would be an event in the producer's vocabulary.
- `hooks` — the session hooks `open(handle)` / `close()` / `handshake({fluxenVersion})` / `ping({fluxenVersion})` (called by the JS session layer on every socket open, reconnects included), passed through with the renderer's own hooks (`create`, `slots`, `dests`, `upload`, ADR 0047/0074).
- `upload` — an upload adapter (`multipart`/`raw`/`presigned`/`route`, ADR 0074); `hooks.upload` is the same thing as a function (mutually exclusive).
- `templates` — one URL or a list of URLs of JSON template definitions (ADR 0102), fetched before the mount exists and registered into `Ctx` before the first frame; a response is one `{name, params?, data}`, an array, or `{templates: [...]}`; later definitions override earlier names; a failed fetch/parse rejects the mount.
- `transport` — bring your own transport `{emit(bytes), subscribe(push)}` instead of the built-in session (ADR 0040).

The raw wasm `mount(element, options)` (glue) takes only the renderer's own facts: `codec`, `config`, `templates` (already-loaded definitions, not URLs), `hooks` (`upload`, `slots`, `dests`, `create`), and `transport` — which is **required** (or `window.fluxenTransport` installed first). Transport facts (`host`/`path`/`query`/`policy`) and session hooks (`open`/`close`/`handshake`/`ping`) are refused there: they belong to the JS session layer.

`<div id="fluxen">` means "mount me with the defaults": loading the module runs that path, which now also needs a transport installed (`window.fluxenTransport`) since the renderer has no socket of its own. It is our id, not a page landmark: a host's `#main` mounts nothing, so "this page has a renderer" and "this page configures a renderer" never overlap and no opt-out flag exists to arbitrate them.

A value that is present and unusable is a refusal, not a fallback: an unknown key, a malformed or missing transport, a codec that is neither `json` nor `acc` (checked by `mountFluxen`, refused by `mount` too), a `path` without a leading `/`, a policy whose values make no sense. `mount` throws with the reason, and on the `#fluxen` path the same text also lands in the element — a blank page plus one devtools line is how a configuration mistake gets read as a renderer bug.

Uplinks go through the handle `mount()` returns — `handle.send(event, data)` — or through the host's own runtime: reflux drives the renderer from its client runtime and never touches that handle.

## Data binding

Two types, one per direction: a read is a `Source` — `{slot?, scope?, path?, default?}` — and a write is a
`Sink` — `{dest?, scope?, merge?}` (ADR 0031 split the channels, ADR 0039 the type). Both name one value and one
scope; what differs is what each direction has to say about it.

```yaml
type: text
source: {slot: "notice", path: "$.title", default: "untitled"}
```

- `slot` — the name a value lives under. Absent = no slot: `default` alone is a constant.
- `dest` — where a value goes. It is the same word the outflow carries (`{dest, id?, data}`, ADR 0023), so a
  sink and a frame say the same thing about one address.
- `scope` — who is authoritative: `remote` (default; written by ops, replayed), `local` (this page only, dies
  with the tree), `both` (local now, mirrored up).
- `path` — read side only (ADR 0106): a data path expression (`$.a.b`, `.'quoted key'`, a numeric segment is an
  array index) or a JSON literal template (`{a: "$.b"}`) evaluated with `$` bound to the value the slot
  carries, so the shape belongs to the producer and the node adapts it. `$.a.b` replaces the old JSON Pointer
  `/a/b`; `$name` variables and `$$` escapes follow stamp's whole-value vocabulary; a template adapts a
  structure read (e.g. `{a: "$.b", b: "$.a"}`). `patch` paths keep JSON Pointer `/a/b`.
- `merge` — write side only, local half only: `merge: true` merges the payload object's members into the root
  of the `vals[dest]` value (siblings kept; a `null` member removes that key), instead of storing the
  `Outflow {dest, id?, data}` event wrapper. A remote-only sink refuses `merge`.
- `default` — read side only: what to show when there is no value. A write has no use for it, and a sink does
  not accept it.

`source` and `sink` are two channels, not one type called twice. Which nodes may hold one is the design —
`text` and `tiles` read; **a field does not write**: an `input` keeps `source` + `kind` (what kind of field:
`number`, `bool`, `text`, `password` — element type and parse in one place) and a `select` keeps `source` +
`options`, and both are named by `tag`. What
sends is the enclosing **loom**: it packs its tagged fields into one object and owns the exit, the timing
(`submit: [enter, button, change]`), the budget (`sends`), the aftermath (`reset`), and the `id` the outflow
carries (ADR 0032). That `id` is the request identity — a server that published the form matches the answer by
it — while `tag` is what the far side reads inside `data`:

```yaml
type: loom
id: "login-42"                       # the request: what comes back is matched by this
sink: {dest: "session"}              # where the packed object goes
attrs: {submit: [enter, button]}     # when it goes
children:
- {type: input, tag: user, kind: text}
- {type: input, tag: pass, kind: password}
```

A loom may sit inside another loom: the inner one packs on its own trigger (say `change`, for a completion
box), the outer one packs everything when its own trigger fires — one field, several ways to send it
(docs/interaction-patterns.md §4).

## Dev workflow (`stage`)

`stage` is the dev gateway: a WS mirror + console REPL + UI server, so the
whole loop runs from one command — no upstream producer needed. The mirror
never inspects payloads; it routes raw frames between peers. The runnable
examples under `examples/yaml/` (including the FoF charts) are loaded by
`stage serve` in order for each UI connection, so `stage` is also the example
host for FoF.

Endpoints once running (default port 3002):

- `GET /channel` — UI renderer connects here (the host session's socket path, e.g. `fluxen-host.js`'s `sessionTransport`); frames go out as `acc` Binary by default, `?codec=json` pins text (the renderer decodes with the connection's fixed codec)
- `GET /cli` — programmatic peers (the console, curl-ws, your own tools); JSON text by default, `?codec=acc` pins binary; an unknown codec is 400
- `POST /send` — body is YAML (or JSON — YAML is a superset); parsed into a
  frame and broadcast to all peers. The action head is honored:
  create/set/append/move/remove/drop/patch/tmpl/empty files are all first-class
- everything else — the UI itself: reverse-proxyed to `trunk serve` when its
  port (default 8281) is up at startup, otherwise served statically from the
  trunk dist dir (default `crates/ui_leptos/dist`). Probe is TCP-only and
  sticky — restart `stage serve` after starting trunk.

Start and open <http://localhost:3002/>:

```
cargo run -p stage -- serve            # mirror + UI + console, one process
cargo run -p stage -- serve examples/yaml/00.main.yaml examples/yaml/34.fof.yaml examples/yaml/37.fof.table.yaml  # preload test files in order for each UI connection
cargo run -p stage -- serve --trunk 8281 --dist crates/ui_leptos/dist   # override
```

The UI's WS host defaults to the page origin, so no `?token`-style config is
needed. The connection fixes its codec (`?codec=acc|json`); frames carry no version byte and
are not sniffed per frame. The UI encodes and decodes with that codec (ADR 0084). Default is `acc`.

To decode captured WebSocket frames, load the Chrome DevTools extension in
`extensions/devtools/` (see its README.md): it wraps `window.WebSocket` in the
inspected page and decodes binary frames with fluxen's own Rust codec compiled to
wasm — no second JS implementation of the format.

The console REPL streams every frame back as YAML — a bare `<-` line, then the
indented body — for both JSON and `acc` uplinks, including events the UI emits:
both sender and event monitor. Commands: `/send <file.yaml>`,
`/raw <json>` (send a bare `Message<Accrete>`), `/quit`.

Push any frame batch from a YAML file — the file is one Content item or an
array of them; the action head is preserved (create/set/append/move/remove/drop/patch/
tmpl/empty; see docs/decisions/0005-operation-layer-value-patch.md). The KDL
carrier was retired 2026-10-02 (maintained as YAML/JSON only):

```
curl -X POST --data-binary @examples/yaml/00.main.yaml http://localhost:3002/send
```

`x.nu` (repo root) wraps the carrier for nushell (`send <file> [-p <patch>]`
by extension, plus the border-flashing / message-concat / message-replace demo
loops), and `examples/push_demo.py` streams Set/Append/Patch frames over a raw
`/cli` WebSocket:

```
nu -c 'use x.nu *; send 02.concat.yaml'
python3 examples/push_demo.py
```

A frame is the action list itself — a JSON array or an `acc` frame, nothing wrapped around it
(ADR 0021 decision 6). An envelope-shaped object is refused by name, not ignored.

To stream updates against a running layout, use `/raw` in the console,
e.g. a chat token append onto row `m1` (JSON Pointer into the row's wire shape):

```
/raw [{"action":"patch","slot":"chat","id":"m1","path":"/bind/value/default","op":"append","value":"hello "}]
```

Rows streamed into a rack should carry `id` — row identity (patch addressing
and DOM keyed diff) are both keyed on it (see docs/PLAN.md conventions).

Bind routing (ADR 0008): `kind: event` uplinks the action protocol;
`kind: local { slot }` keeps the payload in-browser in the `vals` table
(`ctx.vals`), and any reading widget subscribes the same slot (optionally
extracting by `path` — `kind: source` gained the same `path` for wire-shape
pointers). `examples/yaml/14.local_routing.yaml` demonstrates the menu→header
channel pattern with zero transport round trip.

For hot rebuilds during UI development, start `trunk serve` (port 8281)
*before* `stage serve` — the gateway will proxy to it instead of reading dist
from disk. `trunk` is an optional dev tool, not a runtime dependency.

Offline helper (no server needed):

```
cargo run -p stage -- tojson examples/yaml/00.main.yaml   # YAML -> wire JSON (validate)
cargo run -p stage -- schema                                # Accrete wire-shape JSON Schema
```

Streaming semantics, key behavior, and codec details: see the wiki doc linked
above plus ADRs in `docs/decisions/`.


## Releasing the renderer

The renderer ships as release assets, so a host needs neither this repo nor `trunk`:

```
python3 scripts/ui_dist.py            # build, then assemble into dist-release/
python3 scripts/ui_dist.py --no-build # assemble an existing crates/ui_leptos/dist
```

A `v*` tag runs the same script in CI (`.github/workflows/ui-release.yml`) and publishes:

- `manifest.json` — `entry.js` / `entry.wasm`, `page` (the entry document), plus sha256 and size for
  every file
- the seven files it names (`ui_leptos-<hash>.js`, `…_bg.wasm`, `assets/trait.css`,
  `assets/component.css`, `assets/overlay.css`, `index.html`, `fluxen-host.js`)
- `SHA256SUMS`, and `fluxen-ui-<tag>.tar.gz` (the same seven plus the manifest)

Fetch by tag — e.g. `https://github.com/orbsh/fluxen/releases/download/v0.3.3/manifest.json` — copy
the seven files into your static root and `/` is the entry document: it mounts fluxen into
`<div id="fluxen">` on its defaults (`codec: acc`). Since fluxen v0.7.13 the renderer ships no socket, so
the entry document installs a minimal WebSocket transport on `window.fluxenTransport` itself before the
module loads (reconnect included); a host that configures its own mount replaces the page with
`mountFluxen(el, {codec, path})` from `fluxen-host.js` or its own `transport` + `mount`.

`index.html` is a DEFAULT, not the way in. The boot belongs to the host (ADR 0045): a host that
configures its own mount replaces that file with its own page — reflux's is `#main` plus a
`mount(el, {codec, path})` call through its own runtime. Two facts matter if you keep the shipped one: its references are
**absolute** (`/ui_leptos-…`), so it is right where the bundle IS the origin (prism, reflux) and
wrong under a path prefix; and its `<title>` is fluxen's. And whatever the page, the **hashed** wasm
path goes to `init({ module_or_path })` — the glue's default `ui_leptos_bg.wasm` does not exist under
trunk's hashed names (PLAN §24).

Not included: `assets/3dbrowser`, `assets/splatviewer`, `assets/monaco`, `assets/mermaid.min.js`,
`assets/editor` and `assets/mermaid.min.js`. Those are module media, fetched only when a frame names them and assembled per
deployment (see the Dockerfile).

### Taking over the host's seams

```js
await mountFluxen(document.querySelector('#app'), {
  codec: 'json',
  path: '/ws',
  query: { token },                       // a session is a query parameter, not a special option (ADR 0046)
  hooks: {
    // Session hooks (host.js session layer): every socket open, reconnects included.
    // The argument is the instance's uplink handle — the host's first word.
    open: (ui) => ui.send('identify', { token }),
    close: () => {},
    // Renderer hooks (wasm mount): create fires when the root was replaced; slots report slot values; dests rewrites uplinks.
    create: (root) => {},
    slots: { 'ui:token': (token) => localStorage.setItem('token', token) },
    dests: { '*': (dest, data) => ({ ...data, trace: myTrace() }) },
  },
});
```

`handshake({fluxenVersion})` and `ping({fluxenVersion})` are the other two session hooks; the renderer's own hooks are `create`, `slots`, `dests` and `upload`. All semantics are in [ADR 0044](docs/decisions/0044-a-socket-that-says-it-is-alive.md), [ADR 0047](docs/decisions/0047-one-table-four-seams.md) and [ADR 0074](docs/decisions/0074-an-upload-field-and-its-host-hook.md).