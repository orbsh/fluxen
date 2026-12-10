# 0017 — A module's options are one dynamic bag; the semantics belong to the module

Status: **Accepted** (2026-10-23, implemented after the user's ruling that day).

## Background

The user, 2026-10-23: "Canvas gets one more variant, 3d-force-graph, with k10r as the example to
follow. Things like the base size of edges and nodes should be configurable options. … A variant
like this does not go into accrete: add a dynamic `Value` type to canvas's options, pack the extra
options into it and hand it to the js it references, and let the js side deal with them."

Two things were settled at once:

1. A force-directed graph renderer is needed (k10r's `docs/kg-demo-3d.html` is a measured
   reference implementation).
2. This class of renderer's own configuration (base node/edge size, force parameters, colours …)
   **does not enter the DSL**.

ADR 0007's Canvas had only `id / url / attrs / source / sink`: `attrs` is size and CSS hooks,
`source` is the **data region** (a streamed payload). A renderer's static configuration had nowhere
to land. Three candidates:

- **One Accrete variant per renderer** (`Graph { nodeSize, linkWidth, … }`) — rejected. The DSL's
  closed vocabulary would be polluted library by library: change the graph library and the wire
  changes, and the core still has to understand keys it does not know. That is what the user's
  ruling says in so many words ("a variant like this does not go into accrete").
- **A capability/registry abstraction** — already rejected in ADR 0007 (paying up front for an
  imagined plugin market); not revived.
- **Stuff it into the data region** (`source.default.options`) — rejected. The data region is a
  stream: the configuration would be re-pushed with every frame's payload, and a slot write would
  change the configuration along with it; configuration and data are two legs with different
  lifetimes.

## The decision

### 1. `options` is the only dynamic bag in Accrete

```rust
Canvas {
    id: Option<String>,
    url: String,
    attrs: Option<SizeAttr>,
    options: Option<Value>,        // wire tag `options`, absent by default
    source: Option<Source>,
    sink: Option<Sink>,
}
```

The core interprets none of it: it knows no keys, validates nothing, exports no schema. On
default/`Null` the host passes `{}` and the module applies its own defaults. There is exactly one
criterion on its shape — **it is configuration at mount time, not data**.

### 2. The host contract widens to four parameters: `mount(el, data, host, options)`

- `options` crosses as a **JS object**: the `Value` on the wire is serialised by the host into JSON
  text and `JSON.parse`d into an object at the mount hop.
- **No CBOR envelope.** The data face (`data`) uses CBOR because it is a stream and the module must
  decode defensively; configuration is a one-shot static value, and the module should not carry a
  second decoder for it. ADR 0007's "data crosses the boundary, objects do not" constrains
  cross-module handles and runtime objects (something like `host`); a plain JSON object is not a
  handle — it has no identity, no methods, and cannot call back into the host.
- The other three parameters of the contract do not move; `update/resize/unmount` get no options
  (they do not need them).

### 3. Same rank as `url`: static at mount time

options are configuration **at mount time** exactly like url: changing them does not take effect
hot, they take a remount (another row / another node). This is not a new restriction; it copies
url's existing rule — ADR 0007 literally writes "a url change = a remount (no hot swapping)".
Putting configuration on the update leg would drag in a whole new mechanism for "how does a module
reconfigure hot", and the gain does not pay for it.

### 4. The 3-D graph: an Addon module

This section originally demonstrated the `options` bag with a canvas module
(`assets/modules/forcegraph/`, 3d-force-graph). That graph was later promoted by ADR 0018 (the
scene layer) and ADR 0029 (the graph stays in wasm) into a native component
`crates/forcegraph` plus a `forcegraph` variant; ADR 0061 then wrapped the renderer as a wasm
Addon module, the node went back to `url + options`, and the native variant was deleted.

`options` as the mechanism for "a renderer's own configuration does not enter the DSL" still
holds; the current 3-D graph shape is in ADR 0061.

## Consequences

- The wire gains one optional key, **backwards compatible**: an old frame without options is empty
  configuration, and any module keeps working as before.
- Adding a renderer = a new module + a new `url`/`options`, the DSL's shape unchanged; the core
  never knows about the graph.
- Cost one: options **has no schema validation**. A mistyped key gives only the module's
  `console.warn` and "this one used its default", not a bad frame. That is the necessary
  consequence of handing the semantics to the module — validating the schema on the core side
  would mean the core starting to know every renderer's vocabulary.
- Cost two: `patch` can write `/options/...`, but it takes a remount to take effect (§3). Written
  in and not in effect is a shape that is easy to misjudge, so this line has to stay in the
  document; it is not a defect, it is the same rule as url.
- Zero change on the `stage`/KDL side: the new field is available automatically through serde
  derivation (`canvas { url "…" options { … } }`).
- Boundary clarified: this item covers only the shape where "the renderer is an external module";
  native nodes that render DOM (such as ADR 0063's `tree`) do not fall under this rule, they are
  variants, not modules.
