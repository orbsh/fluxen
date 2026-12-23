# 0087 — One 3D viewer entry: format detection picks the mesh worker or the splat backend

Status: **Accepted** (2026-12-23, implemented). Verified in Chromium/SwiftShader: the unified entry
mounts a `.glb` through the OffscreenCanvas mesh worker (drag and wheel both change the canvas
pixels) and a `.ksplat` payload through the splat backend (a three.js canvas and the GS3D progress
bar appear; a deliberately invalid tiny `.ksplat` only raises its decode error, no console errors
from the entry).

## The problem

The walkthrough and examples had two viewer URLs: `/assets/3dbrowser/index.js` for meshes and
`/assets/splatviewer/index.js` for Gaussian splats. Producers had to know which renderer a file
belongs to, even though the asset itself states its format.

## The decision

1. **`/assets/3dbrowser/index.js` is the single entry.** It exports the usual four contract
   functions and owns a small view table. `mesh.js` is the existing mesh backend (OffscreenCanvas
   worker + Rust/three-d wasm); `../splatviewer/index.js` remains the splat backend and is imported
   only when a splat asset actually mounts.

2. **Detection is by asset URL extension.** Values of `data.assets` are inspected:
   `.ksplat`, `.splat`, `.ply`, `.sog` route to the splat backend; everything else routes to the
   mesh backend (GLB/GLTF/OBJ/STL). No payload shape changes; both backends already accept the same
   `{assets: {name: url}}` data.

3. **One backend per instance, never two renderers in one context.** A payload change that switches
   kind unmounts the old backend and mounts the new one; otherwise updates are delegated. Both
   backends keep their own WebGL context and loop. Splats remain on the main thread for now; mesh
   viewing keeps its OffscreenCanvas worker.

4. **Input messages carry the entry context id.** The mesh facade's drag/pan/wheel/resize/update
   messages previously omitted `ctx`, so the worker dropped them; they now include it, restoring
   camera orbit, pan, pinch and wheel zoom through the OffscreenCanvas worker.

## Consequences

- Walkthrough and `16.canvas.splat.yaml` both point at `/assets/3dbrowser/index.js`; the car
  `.ksplat` and the shoe `.glb` flow through the same entry and are routed automatically.
- The producer no longer repeats the renderer choice; a new format extends `detectKind` only.
- The splat backend's main-thread load cost is unchanged; moving it into an OffscreenCanvas worker
  is separate work. Mixed mesh+splat in one box is intentionally not supported.
