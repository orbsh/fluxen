# fof Addon module

FoF (Form of Figures) crosses the fluxen Addon boundary (ADR 0011). The drawing, hit testing
and interaction state machine live in FoF's wasm carrier (`~/world/fof/crates/fof-wasm`); this
directory only holds the thin JS adaptor that translates page tokens into FoF style tokens and
forwards the Addon contract:

```text
mount(el, data, host, options) -> ctx
update(ctx, data) / apply(ctx, delta) / resize(ctx, w, h) / unmount(ctx)
```

Payload `data`: `{ spec, data?, state? }` — a FoF spec (JSON object), an optional data table and
an optional reader state. Deltas passed to `apply` are any subset of
`{ spec?, data?, row_delta?, state? }`; `row_delta` is FoF's id-keyed `append`/`update`/`remove`
delta. Options are mount-time configuration (`{ margin?, style? }`); colours may be CSS colour
strings or `{r,g,b,a}` objects, and unspecified tokens are read from the page
(`--fg`, `--bg`, `--muted-fg`, `--primary`, `--error`, `--warn`). Interaction events (hover,
leave, select, brush) go up through `host.send(event, value)`.

The deployed copy needs `fof_wasm.js` and `fof_wasm_bg.wasm` next to `index.js`. The container
image builds them from the published FoF repository at the commit pinned by `FOF_COMMIT` in the
fluxen `Dockerfile` (with the matching wasm-bindgen `0.2.130` CLI and a checked commit tarball).
For local development, build them from FoF:

```sh
cd ~/world/fof
cargo build -p fof-wasm --release --target wasm32-unknown-unknown --offline
wasm-bindgen --target web --out-dir crates/fof-wasm/pkg \
  target/wasm32-unknown-unknown/release/fof_wasm.wasm
cp crates/fof-wasm/pkg/fof_wasm.js crates/fof-wasm/pkg/fof_wasm_bg.wasm \
   ~/world/fluxen/crates/ui_leptos/assets/fof/
cp ~/world/fluxen/assets/modules/fof/index.js \
   ~/world/fluxen/crates/ui_leptos/assets/fof/
```

Example: `examples/yaml/34.fof.addon.yaml`.
