# 0007 — `Canvas` mounts an external render module in place

Status: **Superseded by ADR 0059** (2026-09-30). `Canvas` is renamed `Addon`; the placeholder DOM
is named by `tag`, `attrs` is a dynamic dictionary, and data uses the `payload` envelope.

## Background

The fluxen core does not allow integrated fixed rendering logic (user ruling 2026-09-30).
Capabilities like a 3D model browser — with a GL context, an event loop and dynamically fetched
assets of their own — cannot be squeezed into a closed DSL vocabulary, nor can the eval-injection
pattern be copied (a defect in chart.rs's current implementation; fixing that belongs to Chart's
own renderer evolution — to a GoG spec plus a different render implementation — and is unrelated
to this component; the two are not mixed).

three-d / Bevy / three.js / deck.gl were compared (see the wiki
`3d-rendering-library-selection.md`): three-d adds +341KB raw / +94KB gz to the main bundle, and a
"model browser" is in substance a small standalone application that the main bundle should not be
feeding. The conclusion is download on demand.

Division of labour between the components (the user's framing, 2026-09-30): **Chart is the
data-visualisation component**, its invariant being "data + definition → picture" — the payload
format will change (ApexCharts spec now, a grammar-of-graphics spec later), the render
implementation will change (eval injection → something else), the component's semantics do not,
and Canvas does not replace it. **Canvas is a container of freedom**, for capabilities whose
content the core does not understand (a 3D browser, a small interactive app); the semantics of the
custom data region are handed over to the module entirely.

Two verified facts about the mechanism decide the shape:

1. **cdylibs for wasm32-unknown-unknown cannot link to each other** — each module has its own
   linear memory and allocator, so across modules only data can cross, never a pointer.
2. **The unit of dynamic download is an ES module**, not bare wasm: a wasm-bindgen artifact = glue
   `.js` (an ES module) + `.wasm` bytecode, `import(url)` loads the former and the latter is
   fetched from inside it. A pure JS module (three.js) goes through the same `import(url)`. The
   interface is therefore the same for JS and wasm, and the component's name carries no "wasm" —
   it is called `Canvas` (basis: a canvas element + an external module + size in attrs).

## The decision

### 1. One new Accrete variant

```rust
Canvas {
    id: Option<String>,
    url: String,                          // an ES module address on a CDN
    attrs: Option<ClassAttr>,             // size/style go through the existing attrs
    source: Option<Source>,               // the payload slot (Chart's existing convention)
    sink: Option<Sink>,                   // where the module's uplink lands (this ADR leaves the road only, no semantics)
}
```

wire tag `canvas`. No `Custom { capability }` abstraction is introduced (rejected by the user:
paying up front for an imagined plugin market; data visualisation still goes through chart-family
components, unrelated to this).

**The data region gains no new addressing mechanism**: a module's payload = the content of that
`source` slot (the `default` at create + later `set`/`patch`). Feeding data as a stream goes
entirely through ADR 0005's existing protocol:

```
set/patch { "event": "model-data", "path": "/assets/apple",
            "op": "append", "value": "https://cdn/…/apple.glb" }
```

Named slot → JSON Pointer into the Value in the slot — routing, atomic rollback and
miss-warn-drop all reused; Canvas adds no concept at all to the operation layer. The module
interprets the semantics of `data` in the browser (`assets: {apple, banana}` is 3dbrowser's own
convention; the core does not understand it and does not validate it).

### 2. The module contract (the one place host and module meet)

The ES module the URL points at must export four functions:

```js
mount(el: HTMLElement, data: Uint8Array, host, options) → ctx
   // el is the component's own canvas container; data is the CBOR in the `source` slot;
   // host = { send(event, bytes) } — the module's uplink goes through the existing action frame protocol (this round leaves the channel only);
   // options = a JS object of module-private configuration (ADR 0017: Canvas.options, the dynamic bag, `{}` by default)
update(ctx, data: Uint8Array)   // the slot's content changed → the host re-serialises and pushes it
resize(ctx, w, h)               // size belongs to the host: driven by ResizeObserver
unmount(ctx)                    // must be called when the leptos view is destroyed; the module releases its GL/loop
```

- **Data crosses the boundary, objects do not**: the payload is CBOR (the same codec as the frame
  path), the module decodes it with its own serde/JS, and no cross-module type exists → the
  two-memory hard constraint is satisfied by construction.
- **Several instances share the loaded module**: the browser's module table caches `import()` by
  URL; that comes free, with no registry. A url change = a remount (no hot swapping).
- **Load failure / missing export**: console.warn + an empty container — in line with the ev
  channel's fail-loud convention: no guessing, no degrading.

### 3. The security boundary

- A dynamically imported module cannot reach the render surface before the host hands it the
  canvas/GL handle (on the wasm side especially: capabilities arrive through the host's import
  mediation). A JS module's permissions are already what they are — Canvas introduces no new
  class of attack surface, and it is not responsible for fixing Chart's eval injection (that is
  Chart's renderer evolution's subject).
- Deployment rule: the module is same-origin with the UI (stage's own static server), and the URL
  carries a version; a cross-origin CDN needs `script-src` in the CSP allowlist, with optional SRI
  integrity checking (the url field can be extended to carry integrity). Supply-chain risk is
  controlled by pinning versions and mirroring in-house, not by inventing a mechanism at the
  component layer.

### 4. What this ADR deliberately does not do

- **Event binding**: the `host.send` channel is laid, and the `sink` field is left too, but Canvas
  writes into neither yet — what events a 3D scene will raise (pick/hover/drop) is not thought
  through; the door is opened, no semantics set. Connecting it later = reusing the existing `Sink`
  mechanism, one small ADR.
- **Schema export**: `data` is the module's own; `stage schema` exports no payload schema for
  Canvas (the capability schema summary was rejected together with the registry proposal).
- **On-demand wasm for data visualisation**: charts differ by spec (pure data, already in the
  frame), not by code; the chart/diagram component family continues, unrelated to this component.

## Consequences

- The main bundle's size is unchanged; the cost of an on-demand module = the glue baseline it has
  to carry (measured 526KB raw / 118KB gz) + the module itself (three-d's full render surface
  +341KB raw / +94KB gz). Glue is paid per module, so modules are cut by capability, fewer rather
  than more.
- The render core gains one mount implementation in `ui_leptos`: NodeRef on_load → import(url) →
  contract export check → mount; subscription to the `source` slot → update; ResizeObserver →
  resize; Owner drop → unmount. The core holds no three-d/glTF/ApexCharts knowledge.
- A new variant on the KDL/stage side is available automatically through serde derivation
  (`canvas { url "…" … }`).
- Relation to Chart: side by side, each owning its own payload. Chart's renderer evolution
  (ApexCharts eval → GoG spec + another implementation) is a separate matter and will get its own
  ADR later; this component neither swallows it nor retires it.
