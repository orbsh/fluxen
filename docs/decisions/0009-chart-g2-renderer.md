# 0009 — The chart renderer is a G2 spec on the module channel, with no eval injection

Status: **Accepted** (2026-10-01). The node type has been removed by ADR 0025 — `chart` is now
`canvas` + `url: /assets/g2chart/index.js`, not a kind of node.

## Background

chart.rs's state is two debts: the payload is an ApexCharts spec (a typed API, not a grammar of
graphics); rendering is `dom::eval("new ApexCharts(...)")` string injection (ADR 0007's background
names it an "implementation defect", and the fix belongs to this ADR). Selection constraints (user,
2026-10-01): a JS library, GoG syntax support, not too large, good interaction. poloto (pure Rust
SVG) postponed — visual quality unsatisfying; vega/vega-lite rejected in the same round.

Candidates measured (min+gzip, checked on both tarball and loomphobia):

| library | gz | GoG | interaction |
|---|---|---|---|
| uPlot 1.6 | 21 KB | ✗ time series only | zoom/brush strong |
| Chart.js 4.5 | 67 KB | ✗ typed | mature plugin ecosystem |
| Observable Plot 0.6 | 125 KB | ✓ GoG | interaction is a documented weak point |
| ApexCharts 4.5 (the current baseline) | 150 KB | ✗ | good |
| **@antv/g2 5.4** | **321 KB** | **✓✓ a true GoG rewrite** | **built-ins the most complete (tooltip/slider/brush/zoom/legend)** |
| ECharts 6.1 | 359 KB | ✗ its own option | the whole kit |

G2 v5's API is the grammar of graphics itself (spec objects of data/transform/scale/coordinate/mark/
encode), and the spec is plain JSON — isomorphic to Accrete's "pure data + closed vocabulary"
philosophy; AI producers also know it well from training (the Chinese ecosystem). The size cost is
absorbed by ADR 0007's on-demand loading: not in the main bundle, served statically or from a CDN,
free after one browser cache.

Render check (headless chromium, measured): g2.min.js loaded from a static server, and a spec with
interval + stackY + color encode + tooltip/elementHighlight interaction rendered successfully — the
`#c` container got a canvas element, with no JS exception.
Evidence added during implementation (2026-10-01, all measured):
- Contract and payload layer (node): all four g2chart exports present; host-shaped CBOR (uint8/uint16
  headers, UTF-8 long text, empty map `{}`) round-tripped through the wrapped cbor.js.
- Full-chain render (headful chromium + CDP, an iframe mounting the real UI wasm, chart frames
  broadcast on /cli): both the inline default and the source-slot path produced a canvas
  (CHART-OK 1280x960) — and one real defect was caught and fixed on the way: a UMD `<script>`'s
  relative src resolves against the document base (`./g2.min.js` → 404 when the page is at /), so it
  must be resolved against the module itself with `new URL(..., import.meta.url)`.
- Interaction by eye (CDP Input.dispatchMouseEvent hover): the tooltip appeared and its content
  `{b, y, 5}` hit the right data row — this ADR's "effect" evidence chain closes.

## Decision

### 1. chart's payload = a G2 spec (pure data)

The `source` slot's default/set/patch content is the G2 spec object itself
(`{type, data, encode, transform, scale, coordinate, interaction, ...}`). The core neither parses nor
validates the inside (same as Canvas: the spec is the module's private vocabulary); streaming updates
go through ADR 0005's pointer (`patch path:/data/... op:append` following data rows, with
`chart.options(spec)` + `chart.render()` on the G2 side for a differential redraw; v5 has no
`chart.update()`, measured, see docs/PLAN.md §13).

The component division is unchanged (user, 2026-09-30): chart is still the data-visualisation
component, and "data + definition → a drawing" keeps its meaning — what changes is the spec vocabulary
(ApexCharts → GoG) and the render implementation (eval → module channel). Canvas does not replace it.

### 2. No eval: chart mounting reuses 0007's module channel

A new thin ES module wrapper `assets/g2chart/index.js` (about 40 lines): it exports the
mount/update/resize/unmount contract, imports the g2 library dynamically inside,
`new G2.Chart({container})` → `chart.options(spec)` → render (update is options + render too, v5 has
no `chart.update()`); the spec payload = the CBOR the host pushed (decoded, it is the spec object).
chart.rs's mounting implementation switches to the same import(url) channel as canvas.rs — the
`chart` variant's default url points at `/assets/g2chart/index.js` (the `Chart { url }` field can
override it, the same shape as Canvas, allowing a different render implementation or a pinned
version).

Result: dom::eval's JS string-injection path is gone from chart; the host has zero knowledge of G2
(the knowledge sits entirely in the wrapper module, which on the supply chain is just a
version-pinned static asset).

### 3. Assets and size

- `g2.min.js` (1058 KB raw / 321 KB gz, `@antv/g2` **5.4.8** — the version originally said only
  "pinned" with no number, and was added 2026-10-10 by looking it up from the local file's sha256) +
  the wrapper module go into `crates/ui_leptos/assets/`, with the build artifact not in git following
  3dbrowser's pattern (.gitignore + a rebuild recipe comment; the container image assembles it from
  that recipe automatically); version pinned + same-origin deployment, a cross-origin CDN following
  the CSP/SRI guidance (ADR 0007 §3, same text).
- Main-bundle wasm size unchanged (G2 is a JS asset, it does not go into the wasm).
- Phase-two slimming (outside this ADR's scope): G2's official tree-shaking usage (define custom to
  bundle only the marks/transforms used) can squeeze the common spec surface to ~250KB — the
  documentation's claim was not measured; `g2.lite` measured only 29KB saved, useless.

### 4. Retired

- ApexCharts' spec-shaped chart payload: every example in the repo (08.apexchart.yaml) is rewritten
  as a G2 spec; `assets/apexcharts.min.js`/`.css` and the global script tag in index.html are
  deleted. 08.chart.yaml (the generic shape) is kept as the e2e driver frame.
- mermaid is not in this ADR (the same fix for the diagram component goes through the same channel
  later, as a separate matter) — **closed 2026-10-14**: mermaid is a UMD global and cannot take this
  ADR's module channel, so a `script` is injected on demand at diagram's first mount instead
  (index.html's preload retires, the shape being the same as the g2chart module's `ensureG2`), see
  ADR 0015.

## Consequences

- chart/diagram's render implementation moves from "eval string injection" to "0007's module
  contract", and the core still has zero render knowledge; chart and Canvas are one family in
  mechanism and divided in semantics (a closed GoG spec vs a free payload), which matches the
  component-division ruling.
- A streaming token update to a chart = a patch pointer into the spec's data array + options on the
  same instance + render to redraw (the module's update leg), in zero conflict with the existing
  operation layer. The content must land on a data slot (writing a layout node re-renders the whole
  row and re-mounts the module host), see docs/PLAN.md §13/§Conventions.
- Wire surface: `Chart` gains a `url` field (a serde default keeps backward compatibility — an old
  frame without url still decodes); the spec content was already an opaque Value, so there is no
  schema change.
- KDL/stage get it automatically through derive; the example is rewritten 08.apexchart → 08.g2.