# 0025 — A renderer is a URL: the framework has no visualization kinds

Status: **Accepted** (2026-11-18).

## Background

`accrete`'s node table once held five visualization nodes: `canvas`, `chart`, `editor`,
`diagram`, `forcegraph`. Their capabilities were distributed like this:

| node | url | uses the module contract | own vocabulary |
|---|---|---|---|
| `canvas` | required | yes | — |
| `chart` | `#[serde(default)]` → `/assets/g2chart/index.js` | yes | — |
| `editor` | `#[serde(default)]` → `/assets/editor/index.js` | yes | — |
| `diagram` | no field | no (`dom::eval` injects mermaid) | — |
| `forcegraph` | `/assets/forcegraph/index.js` (Addon, ADR 0061) | yes (Addon wasm module) | `options` (module-private) |

`chart`/`editor` were implemented as `canvas` plus a default url; `diagram` injected a script
itself; `forcegraph` later moved to an Addon module too (ADR 0061), its knobs now a
module-private bag like `canvas.options`. So one role (an external renderer) had four forms, and
the price was not duplicated code but **kinds living in the framework**: a new visualization
meant changing `accrete` (a new struct and enum variant), changing `ui_core` (a new component
function), and recompiling the wasm — while visualization is exactly what should be extended on
the deployment side. The default url puts it more directly: "the word `chart`" equals "draw a G2
spec with g2chart", and changing the render implementation means changing either the url or the
node, both of which work, so the word itself does not say what it is.

## The test

**Kinds live in the data and the framework needs the contract only; once the framework sets a
default for a kind or defines a vocabulary for it, the kind lives in the framework.**

`canvas` passes: the url is required (the framework cannot choose it for you), `options` is an
uninterpreted bag (ADR 0017), the payload semantics belong to the module. The other four fail.

## The decision

1. Visualization has one node only, `canvas`: `url` + `source` (payload, CBOR) + `options`
   + `attrs`. `url` is required — a canvas without a url is a bad frame, a decode failure, not
   "a legal default".
2. The module contract is unchanged (ADR 0007): an ES module exporting `mount/update/resize/unmount`.
3. Every kind lands in assets: `g2chart`, `editor`, `diagram`, `forcegraph` (the JS version) each
   with its own `index.js`, assembled by the deployment. Changing renderers means changing the url.
4. Deleted: the `Chart`/`Editor`/`Diagram` structs and enum variants,
   `default_chart_url`/`default_editor_url`, the components `chart_`/`editor_`/`diagram_`
   and `components/diagram.rs` (the inline mermaid loader).
5. This repo gains `assets/modules/diagram/index.js`: mermaid implements the contract as a module
   (both v10 `run()` and v9 `init()` supported, because the library version belongs to the
   deployment).

## Migration

    {"type":"chart"}   → {"type":"canvas","url":"/assets/g2chart/index.js"}
    {"type":"editor"}  → {"type":"canvas","url":"/assets/editor/index.js"}
    {"type":"diagram"} → {"type":"canvas","url":"/assets/diagram/index.js"}

`examples/yaml/08.chart.yaml`, `08.g2chart.yaml`, `08.diagram.yaml` are rewritten accordingly.

## Consequences

- Adding a visualization no longer changes fluxen: write a module exporting four functions, put
  it where it can be fetched, point `url` at it.
- One `cargo check` shows whether kinds are still in the framework: `enum Accrete` should have no
  variant named after a renderer.
- `forcegraph` was ruled on separately (ADR 0029): keep the `three-d` implementation in the wasm;
  ADR 0061 later moved it to an Addon module as well, and the framework holds no visualization
  variants any more. The other visualizations still go by url.