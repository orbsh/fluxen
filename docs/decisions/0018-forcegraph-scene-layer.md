# 0018 — The force graph's render layer: a scene abstraction (three-d), edges as world-space geometry

Status: **Accepted** (2026-10-26, implemented after the user's ruling).
Date: 2026-10-26
Repo: fluxen

## Background

The native force graph (renderer in `crates/forcegraph`, the Addon boundary in ADR 0061) started
on a hand-written WebGL2 renderer: nodes were instanced spheres, edges were **screen-pixel quads
expanded in clip space**. That was the cheapest way to "make a 2.5px line visible on a real driver"
(`gl.LINES` line width is clamped to 1 device pixel).

The user's ruling of 2026-10-26 was that this road is unacceptable:

> Are the edges drawn on a 2-D projection? That is not acceptable, because other requirements may
> come later and this is only laying the foundation. Bringing in three-d's 41KB I think is
> acceptable; as the features get more complex there still has to be a layer in between, otherwise
> it is hard to understand and maintain.

The same ruling set the goals this layer has to carry (the full text is in
`docs/ideas/graph-visuals.md`): neon breathing of nodes and edges, flowing edges, node halos;
elements in the graph that are neither node nor edge; a node zoomed into a mini planet; the graph
placed inside a scene; the whole site turned 3-D with a dialogue pinned to one side of the scene
and other UI embedded in the graph; a trunk + vines morphology.

Not one of those requirements fits a screen-space primitive: flow needs a parameter along the
edge's length, a halo needs depth and post-processing, vines are curves, a trunk is a thickness at
world scale. So the question was not "should we bring in a prettier library" but that **this layer
had the wrong shape**.

## Decision

1. **The render layer uses three-d** (0.19, `default-features = false`, i.e. glow / WebGL2): it
   provides scene objects, materials, lighting, render targets, ray picking and text — exactly the
   layer those requirements add up to. The canvas stays DOM's; three-d only takes the GL context it
   has already created (`Context::from_gl_context`) and does not take over the event loop.
2. **The drawing API is WebGL2, not WebGPU.** The two are orthogonal: three-d has only glow; wgpu
   is still conditional on Linux desktop browsers (Chrome needs a recent version + a particular
   GPU, Firefox on Linux has it off by default), and on the Rust side there is no mature scene
   layer like three-d. The seam stays; changing the API changes the side behind it.
3. **Edges are world-space geometry.** A unit quad (u along the edge, v across) is mapped onto a
   parallelogram by an affine matrix, its cross width converted from pixels to world units by
   `frame` at the edge midpoint's depth. So the line width is constant on screen, the geometry has
   depth in the scene and is occluded by nodes correctly, and `u` is the parameter along the edge —
   the later flow, vines and trunk all grow on that parameter.
4. **The Frame seam.** `frame::build(camera, viewport, dpr, scene, style) -> Frame` is a pure
   function: it outputs a viewer (position, view/projection matrices, viewport) and two sets of
   instances (node transform + colour, edge transform + colour). Every decision about "how it is
   drawn" lives here, testable on the host side without a GPU; the backend only uploads and makes
   two draw calls.
5. **The old hand-written WebGL2 renderer is deleted.** No dual backend: two rendering paths are
   exactly the maintenance burden this is meant to remove, and its edge drawing was due to be
   discarded anyway.
6. **There is still only one camera.** Picking, labels and the label layer use `camera.rs`'s CPU
   projection; drawing makes `FrameViewer` implement `three_d::Viewer`, fed the matrices exported
   by the same camera. One camera, two consumers, no fork.

## Consequences

- **Size measured** (the real component, not a toy project): wasm 2,348,320 → 2,739,031 B
  (+390,711, +16.6%); gzip 709,984 → 851,259 B (+141,275, +19.9%). The earlier toy estimate from
  "one lit sphere" of +41 KB gzip understated it more than threefold: the real component also
  carries PBR materials, lighting, render targets and the effect chain's shader strings. The
  absolute number is acceptable; the cost is worth remembering.
- **three-d has no bloom.** Halos/neon mean writing the post pass yourself (bright-pass +
  separable blur + additive composite, hung on its `Effect`). Plugging it in is not the same as
  getting light.
- **No MSAA/FXAA by default.** Spheres and edges will alias; `FxAAEffect` or a self-made MSAA
  target can be hung on later.
- **The collision radius no longer reads the camera.** The former "convert a pixel radius to a
  world radius at the current zoom" formed positive feedback with the ever-present auto-fit: the
  cloud grows → the camera pulls back → the world radius grows → the cloud grows more. Measured, it
  ran to 170k world units within seconds (`d=165290 r=174848 ppu=0.00`). Collision is now a property
  of the layout itself (derived from link distance) and has nothing to do with the viewport; nodes
  are still sized in pixels on screen, and the two are no longer coupled.
- That **layout is decoupled from the viewport** is written down because it fixes more than one
  bug: a graph's shape should not change because someone scrolled a wheel.

## Screen-constant light (2026-10-27)

A node's sphere diameter is a pixel value, and the halo and the selection ring are fixed multiples
of it: the halo 5.45 radii, the selection ring hugging the halo's edge. Selection does not change
the halo — same size, same brightness; selection only adds a dashed ring outside it. Converting to
world units divides once by that node's own depth, so all three keep their on-screen size at any
zoom and their ratios hold — the sphere is always smaller than the halo, the halo always larger
than the ring.

That is deliberate, and the effect comes from it: **when zoomed out, neighbouring halos overlap
and the graph becomes a cloud.** The cloud is not a blemish but this graph's means of expressing
density — when the distance is too great to see edges, a reader should see where it is bright and
where it is sparse, not a heap of points shrunk to pinpricks. Were sizes made world-constant,
spheres would swallow the whole graph zoomed in and vanish entirely zoomed out; neither holds.

The light has two layers: the **core** (hugging the sphere, a steep falloff of exponent 5,
brightened toward white) is the source, the **halo** (4.6 radii, a gentle falloff of exponent 1.4)
is its spill. With the spill alone the picture reads as "a uniformly bright soft disc"; the core is
what gives it gradient, and where nodes are dense several cores stack and burn on their own. The
core exists in the dark theme only — on a light ground nothing is brighter than it, a white core
over a white page amounts to nothing, and dimming it is just a second sphere.

Highlighting is such a layer too: **no dimming, only brightening**. The earlier approach
multiplied unnamed nodes and edges by 0.3–0.35, which read as "only this spot matters, the whole
graph is background". Now a named node gets a wrap (the selection ring), nodes and edges within
`reach_hops` edges of it are brightened and thickened (`highlight_reach`, on by default, 1 hop),
and the rest stay as they were. The camera frames the "named + reachable" group with it, instead
of boxing only the named one — boxing one would zoom the graph until everything else fell off
screen.

For the same reason, edges are drawn as **cylinders** rather than flat ribbons: a ribbon is a
band's width face-on and a hair side-on, and once curved the same edge has a different width at
every point along itself. A cylinder's cross-section is the same everywhere and stays one width at
any angle — that is what a "light beam" should look like.

## Measured (34 nodes / 44 edges, 220×473 viewport, headless chromium + SwiftShader)

- Stable: `d=565 r=204 ppu=15 cl=11.5`, alpha converging to the floor.
- Edges really are drawn: 72/80 real-edge midpoints have ink, 32/80 non-edge midpoints (the latter
  from crossing a real edge or grazing a node).
- With the DOM overlay hidden, 6888 coloured pixels (nodes and edges both present).

## Not landed

Phase 2 (halos, breathing, flow), Phase 3 (environment/fog, nodes as planets, non-node elements),
Phase 4 (trunk/vines, which need a `role` and curves on the edge), and the whole-site 3-D with a
`space3d` container form — the user was explicit that "if the 3d component mode is a hassle it can
wait for later", so this round records direction only and implements none of it.