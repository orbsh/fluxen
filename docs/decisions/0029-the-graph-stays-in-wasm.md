# 0029 — The three-dimensional graph stays in wasm

Status: **Superseded by ADR 0061** (2026-12-09). This file records the reasons for keeping the native implementation at the time; the current
implementation is the Addon wasm module at `assets/modules/forcegraph`, and the native `forcegraph` variant has been deleted.
Date: 2026-11-18
Repo: fluxen
Revision: the exception to ADR 0025 (withdrawn)

## Background

The same three-dimensional relationship graph has had two implementations:

    crates/forcegraph            4884 lines of Rust + three-d 0.19, rendering, picking and layout inside wasm
    assets/modules/forcegraph    3d-force-graph (vasturiano)'s JS module, going through the ADR 0007 contract

**Both are three-dimensional, and both are built on three.js**: `three-d` is the Rust-side binding of three.js, driving WebGL2
inside wasm; `3d-force-graph` bundles three.js into a JS library. The difference is not the dimension but where the implementation sits (inside wasm
vs outside the module boundary) and what it can do (same-frame picking, a glow layer, the orientation geometry of edges, reachability
highlighting). Calling them "the 3D version vs the other version" would read as a difference in dimension — and that is not the argument here.

Deleting the native implementation and keeping only the JS module was tried once and overturned: that deletion was handled as
"the kind lives in the data" (ADR 0025), but this graph is not "a kind of visualization" — it is this machine's **observation
surface**, and half of its capability list is something a module cannot give:

- picking and uplink events are inside wasm, in the same frame as rendering, with no round trip across a JS boundary
- `highlight_reach` / `reach_hops`: highlight the path reachable along n edges outward from the selected point
- `link_shape`: node orientation for `axes` / `tetra` (which face of a node an edge leaves from)
- layout and camera in the same code: `auto_fit` honours only the first batch, and later appends neither re-layout nor fly the camera

These three are not configuration differences; they are the difference between "the graph as an interface" and "a drawing of a
graph". A JS module is the latter.

## Decision

The decision on 2026-11-18 was: `forcegraph` is a **standalone component** — its own enum variant, its own
crate, its own component function, its own `style` vocabulary; it is not a kind of canvas and does not go the `url + options`
road; keep it, and delete the JS module version.

That decision has been superseded by ADR 0061: the renderer stays in `crates/forcegraph`, but the boundary becomes an Addon wasm
module (`assets/modules/forcegraph`), and the native `forcegraph` variant, `ForceGraphStyle` and the component
function are deleted. The module still keeps the capabilities listed here (same-frame picking, reachability highlighting, orientation geometry);
they are just inside the module wasm now, not inside the framework's enum/DSL.

## Where custom capability grows

What is shown on the graph is not "drawing a picture" but the main interface for reading this system, so its customization surface is designed by **adding a dimension**,
not by "swapping a renderer":

    payload (Snapshot)   add fields: groupings such as node_cluster / edge_cluster arrive as new properties of nodes and edges,
                         diffed by id, and the whole snapshot delivered again is still idempotent
    vocabulary (options) add knobs: layering, folding, colouring, visibility of a grouping; they are now a module-private bag,
                         interpreted by `assets/modules/forcegraph` (ADR 0061)

Neither needs a new node type, and neither needs a different renderer — and that is exactly the reason it stayed in wasm: once the dimensions multiply,
configuring across a module boundary becomes guesswork.

## Relation to ADR 0025

0025 says: the kind lives in the data, on condition that the framework neither picks an implementation for it nor defines a vocabulary
in its place. `forcegraph` satisfies neither — at the time it lived inside the framework.

This was a **conscious exception** at the time, not an oversight: inside the framework there is reason to have one graph that needs picking and layout
inside wasm, because it is used as an interface; the other visualizations (chart, editor, diagram) keep going through url. ADR 0061 later took that exception
back: the graph is still in wasm, but the boundary is an Addon module, and the framework no longer has an enum variant of the same name or a typed vocabulary.

## Consequences

- `enum Accrete` once had exactly one variant named after a renderer, and it carried a typed `style`; after ADR 0061
  both that variant and `style` are deleted, and any new kind of graph goes through an Addon module.
- The rendering details of the three-dimensional scene (label layer, colour scheme, layout-stability rules) stay in `crates/forcegraph` and
  in ADR 0018.