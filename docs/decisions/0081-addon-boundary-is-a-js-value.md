# 0081 — Addon payload crosses the boundary as a JS value

Status: **Accepted** (2026-12-19). Amends ADR 0059's payload/uplink representation; ADR 0007 is
already superseded by 0059.

## Background

After ADR 0080 the generic value layer moved from CBOR to `acc`. The addon host therefore encoded
each payload with `acc::encode_value_bytes` and handed the module a `Uint8Array`; every JS module
carried a copy of `acc.js` (`assets/modules/{g2chart,diagram,editor,splatviewer}/acc.js`) and the
two Rust/wasm modules (`forcegraph`, `3dbrowser`) decoded with the `acc` crate (now pinned from its own repository). Uplink worked the same
way: the module had to `acc`-encode `{code, lang}` or `{}` before `host.send(event, bytes)`.

That is a second implementation of the wire format inside every module — the drift risk the user
rejected for the Python codec and for the DevTools decoder, and the exact thing ADR 0080's rule
"reuse the Rust codec" forbids. Four identical JS copies can rot independently, and every module
author has to know presence-free value-layer tags to read a chart spec.

## Decision

- **The addon boundary passes plain JS values, never wire bytes.** `crates/ui_core/src/components/addon.rs`
  converts the slot's `serde_json::Value` once via JSON text (`serde_json::to_string` →
  `js_sys::JSON::parse`) for `mount`'s initial `data` and for each `apply` delta row; the uplink
  callback `host.send(event, value)` converts the module's JS value back with `JSON.stringify` →
  `serde_json::from_str`. `options` already crossed as a JS object (ADR 0017) and is unchanged.
- **Module contract signatures**: `mount(el, data, host, options)`, `update(ctx, data)`,
  `apply(ctx, delta)` receive a JS value (object, array, string, number, boolean or null);
  `host.send(event, value)` sends a JS value. No module imports or implements `acc`; the four
  `acc.js` copies are deleted (Dockerfile copies them no longer either).
- **Internal components see objects/typed structs.** JS modules hand their library (G2, Mermaid,
  Monaco, GaussianSplats3D) the decoded object directly. The two Rust wasm modules stringify the
  JS value in Rust (`js_sys::JSON::stringify` → `serde_json::from_str`) and parse outgoing values
  the same way (`serde_json::to_string` → `js_sys::JSON::parse`), feeding the same typed `Spec` /
  `Snapshot` structs as before. `acc` is dropped from `ui_core` and from both wasm module crates.
- **The wire is unchanged.** Frames, slot payloads and `Outflow` still speak `acc` (ADR 0080); only
  the wasm↔JS boundary inside the page changed. The generic value layer remains for wire payloads.

## Consequences

- One JSON round-trip per payload crossing (mount + each delta, and each `host.send`). Payloads are
  small chart specs/graph deltas; the cost is bounded and replaces a full acc encode+decode on the
  same path. Integer fields stay integers (JSON text is the bridge), so `weight: 5` into `f32`
  keeps working as on the native JSON path.
- Modules stay independent (no cross-module type) and no longer own a codec: the format has one
  implementation (`acc`, no longer duplicated in fluxen) and one decoder (wasm, if ever needed in the browser).
- The Rust wasm modules keep their existing wasm-bindgen contract names (`mount/update/apply/...`)
  but take `JsValue` for data instead of `&[u8]`; glue regenerated with wasm-bindgen 0.2.129.
- ADR 0059's uplink sentence ("`host.send(event, bytes)`; the host decodes the CBOR") is superseded:
  it is now `host.send(event, value)` with no codec in the host.

## Verification (2026-12-19)

- `cargo test --workspace` green; `trunk build` succeeds; wasm modules rebuilt (3dbrowser, forcegraph)
  and deployed copies refreshed.
- Browser e2e (`stage serve` :3002, Chromium 159): `00.main`, `00.radar`, `08.diagram`,
  `08.g2chart.series`, `18.editor`, `21.forcegraph.addon`, `13.canvas.3dbrowser` and
  `16.canvas.splat` render with the JS-value boundary, acc/JSON DOM parity unchanged (same canvas
  counts/sizes, no failure markers; splat viewer loads its three.js bundle asynchronously).
- Boundary probe: a temporary addon module received `{hello:"world", n:5, arr:[1,2]}` as a JS
  object (`typeof data === "object"`) and `host.send("probe", {got: data, kind: typeof data})`
  arrived in the stage console as `Outflow {dest: addonProbe, id: addon-2, data:{got:…,kind:"object"}}`
  — both directions verified through the real host boundary.
