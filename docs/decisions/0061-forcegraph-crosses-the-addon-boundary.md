# 0061 — ForceGraph crosses the addon boundary

Status: **Accepted** (2026-12-09).

## Background

ADR 0029 kept the 3-D graph in wasm not because it "has to be compiled into the framework" but
because same-frame picking, reachable highlighting and edge-orientation geometry are capabilities
outside the module boundary. The Addon contract can already carry a wasm module with DOM, uplink
events and incremental data; keeping `forcegraph` as the only native visualisation variant would stop
JS projects from reusing it, and would leave one exception to Addon's data model inside the framework.

User's ruling (2026-12-09): take option 2 — a separate wasm module + JS glue, using the existing Addon
mechanism, adding no native backend/registry. A browser needs JS instantiation glue to load wasm, but
the graphics logic stays in Rust/wasm, with no business JS written.

## Decision

1. `assets/modules/forcegraph` is a separate workspace that does only the Addon boundary; it depends on
   `crates/forcegraph` and copies no graphics implementation.
2. The contract follows ADR 0007/0060: `mount/update/apply/resize/unmount`; `data` is the initial
   snapshot, each `updates` row is a delta (`{nodes?, links?, focus?, theme?}`), the module merges and
   then `set_payload`s; `theme` changes presentation only and does not enter the accumulated snapshot.
3. Events go up through `host.send(event, cbor)`; the host's `sink` decides the destination. With no
   sink, Addon's warn-and-drop applies.
4. `options` carries the old `ForceGraphStyle` vocabulary; it is still a module-private bag, no longer
   a typed Accrete field. This is the migration's explicit cost, not pretended to be lossless.
5. `examples/yaml/00.main.yaml`, `20.forcegraph.yaml` and `21.forcegraph.addon.yaml` all use the Addon
   node; `Accrete::forcegraph`, `ui_core::forcegraph`, `ForceGraph`, `ForceGraphStyle`, `LinkShape`,
   `Theme` and `ui_core`'s dependency on `forcegraph` are all deleted.

## Consequences

- The render frame rate is unchanged: rendering, layout, picking and the frame loop all sit inside the
  module wasm, with no per-frame JS boundary.
- A first mount costs one extra wasm download/instantiation and CBOR decode; the initial data costs
  one extra CBOR encode/decode and a copy; `apply` ships only deltas, but the module still calls
  `set_payload` with a complete Snapshot, so `Scene::apply`'s O(N) diff does not disappear.
- The module keeps one more accumulated Snapshot; memory on a large graph is higher than on the old
  native path.
- `ForceGraphStyle`'s schema/patch validation is gone; `theme` is now driven by a delta row
  (`{theme: "light"|"dark"}`), still without the separate bind channel the native path had; the native
  node's empty-payload styling still has to be reimplemented by the module or by its entry.
- A failed mount's `data-forcegraph-failed="webgl2"` is written back onto the host element by the
  module; this is one visible behaviour kept from the native cost.
- The host already has a `ResizeObserver` and the module has one inside too; the module's `resize` is
  a no-op, avoiding a double resize.
- The build gains one wasm-bindgen step; the `wasm-bindgen` CLI and the crate version must match.

## Verification (2026-12-09)

- Glue generated with `wasm-bindgen 0.2.129` (the same version as `Cargo.lock` / the Dockerfile), and
  the module loaded by Addon successfully: both the `forcegraph_module.js` +
  `forcegraph_module_bg.wasm` resources returned 200.
- After sending `00.main.yaml`, sending `21.forcegraph.addon.yaml`: the Addon element was
  `data-module-mounted="true"`, the initial `data` drew `nodes=4 links=2` directly; after appending the
  first row `nodes=6 links=4`, after the second `nodes=7 links=5` — `apply` consumed only the new rows,
  re-sending no initial snapshot.
- In a 300-node / 599-edge benchmark, native and Addon both reached 300 nodes around the same frame
  (Addon about 7 ms later); the fixed cost of module load and initial CBOR decode is clearly smaller
  than the layout itself.
- Before the migration the page kept the native `forcegraph` (left column) and the Addon graph (right
  column) at once, and both canvases rendered; after it, `00.main` / `20.forcegraph`'s Addon graphs
  each measured `nodes=5 links=4` and `nodes=15 links=14`. No module/apply warning in the browser
  console; nodes and labels were checked against a screenshot.
- Theme delta: sending `{theme: "light"}` / `{theme: "dark"}` in turn on the same mount, the Addon
  host's `data-theme` went from `dark` to `light` and back to `dark`, with the node count unchanged.
- One boundary difference found and fixed: deserialising a CBOR integer straight into `Option<f32>`
  reports `expected float`; the module decodes into `serde_json::Value` first and then converts to
  `Snapshot`, matching the native path's JSON. Also fixed the initial snapshot not being handed to the
  renderer after `View::mount` (symptom: the Addon canvas's `data-fg nodes=0`, with nodes appearing
  only at the first update row).

## Still not done

- First-mount/memory benchmarks on large graphs; there is only a single 300-node / 599-edge
  measurement.
- The empty-payload module host styling (the native component's) has no equivalent.