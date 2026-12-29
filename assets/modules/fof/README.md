# fof Addon module

FoF (Form of Figures) crosses the fluxen Addon boundary (FoF ADR 0011, 0097). The drawing, hit
testing and interaction state machine live in FoF's wasm carrier
(`~/world/fof/crates/fof-wasm`); this directory only holds the thin JS adaptor that translates
page tokens into FoF style tokens and forwards the Addon contract:

```text
mount(el, data, host, options) -> ctx
update(ctx, data) / apply(ctx, delta) / resize(ctx, w, h) / unmount(ctx)
```

Payload `data`: `{ spec, data?, state? }` — a FoF spec (JSON object), an optional data table
and an optional reader state; FoF data on the JSON carrier is columnar (`ids` plus `columns` arrays;
the decoder also accepts the legacy row shape). The fluxen `data` slot is the initial snapshot only; `updates` is an
ordinary list slot whose rows are FoF deltas, each forwarded once to `apply`. A delta is any
subset of `{ spec?, data?, row_delta?, state?, style?, color_scheme? }`; `color_scheme` tunes
the shared OKLCH scheme (omitted/`null` resets to the default Morandi scheme; the legacy
`series_colors`/`sequential_colors` arrays are removed) and `style` merges full style overrides;
`row_delta` is FoF's id-keyed `append`/`update`/`remove` delta. Options are mount-time configuration (`{ margin?, style?, events? }`);
colours may be CSS colour strings or `{r,g,b,a}` objects, and unspecified tokens are read from
the page (`--fg`, `--bg`, `--muted-fg`, `--primary`, `--error`, `--warn`, `--border-color`).
The Addon uses FoF v2's OKLCH Morandi `ColorScheme` as its only colour source; pass
`options.style.color_scheme` to override/tune it (`lightness`, `chroma`, `hue_range`, `overrides`,
`data`, `highlight`). Legacy `series_colors`/`sequential_colors` are no longer accepted.
Host events (hover, leave, select, activate, focus, brush, legend_toggle, zoom, controls and
table events) go up through `host.send(event, value)` and land in the Addon `sink` destination.
Hovering a continuous cartesian axis highlights it; the wheel zooms that axis around the pointer
position (cursor-anchored, marks clipped to the plot) and double-click resets that axis; the same
`{axis, zoom}` payload is reported in a `zoom` event so linked hosts can keep `reader.zoom` in
sync. The
publication level is controlled by `options.events` (alias `options.event_level`):
`off`/`none`/`0` sends none; `deterministic`/`default`/`1` (the default) sends discrete events
(`select`, `activate`, `focus`, committed `brush`, `legend_toggle`, controls and table events)
and `hover` only when a point/row is entered or changes, with one `leave` carrying `row_id`
when the point is left; per-pointer-move `hover` samples and `brush_preview` are dropped;
`all`/`verbose`/`pointer`/`2` sends every raw wasm event including per-move hover coordinates
and drag previews (raw telemetry bypasses the hover debounce). In the default level non-active
hover events (`hover`, `leave`, `table_hover`) go through a trailing debounce (default 100 ms,
override with `options.hover_debounce_ms`; row dedupe still keeps one event per entered row),
while click and keyboard events stay immediate. Internal tooltip and guide handling still consumes the raw event stream at
every level. The module renders two DOM
overlays inside a `data-fof-root` wrapper: a guide-layer SVG (`[data-fof-guides]`) and a tooltip
(`[data-fof-tooltip]`) driven by hover events and FoF's `tooltip` layout (only when the spec
declares `interaction.tooltip`); guide shapes are vertical x guides for cartesian lines (with
hollow intersection dots and a cross-series comparison), horizontal bar-top guides for cartesian
bars, radial guides for polar lines and concentric rings for polar bars, a series legend
(`[data-fof-legend-item]`) laid out at the top-left of the plot through `legend_layout_wrapped`;
clicking a legend entry calls `legend_click_wrapped`, and a continuous colour legend
(`[data-fof-color-legend]`) painted from `wasm.color_legend` (gradient stops plus tick labels).
Pass `options.legend = false` to disable the series legend overlay, or
`options.color_legend = false` to disable the continuous colour legend. Every chart mount carries the built-in settings panel (`[data-fof-controls]`): a small gear
button (`[data-fof-settings-toggle]`) sits at the top-right corner with the series legend at the
top-left (in an expanded top margin; the continuous colour legend sits beside the gear);
clicking it slides the panel in from the right (covering part of the plot) and clicking
again closes it; clicking outside the panel, moving focus out of it, or pressing Escape also
closes it. Control, legend and category-colour edits cross-fade the canvas over ~220ms (skipped
under `prefers-reduced-motion`). All coordinate/mark/stack pill sliders (the universal display vocabulary; the spec's
own choice is only the initial recommendation and incompatible combinations fall back instead of
being rejected), OKLCH L/C sliders, category colour pickers (with override clear; each is an
OKLCH field ported from fluxen's colour field — swatch + `oklch(L C H)` literal opening
L/C/H sliders with numeric boxes and colour bars, converted to the FoF sRGB token on apply and
emitted as `{control: "category_color", category, color}`), legend
visibility checkboxes and a `data-fof-control="reset"` colour reset button restoring the
mount-time scheme live inside that panel; controls are re-read from the wasm context after every
`apply`/`update`, so external changes update the embedded controls too. Control edits are reported through `host.send("control", ...)`:
select switches `{control, value}`, fill/stroke toggles `{control: "fill"|"stroke", value}`,
L/C slider changes `{control, value}`, category colours
`{control, category, color}` (or `color: null` on clear), and reset `{control: "reset", value: null}`;
legend checkbox changes keep emitting `legend_toggle`. The single `[data-fof-control="surface"]`
pill group holds Fill and Stroke toggles; it shows the options the current mark supports and
applies mark defaults (bar/point/text: fill on, optional bar stroke; line: stroke on, fill
optional). Pass
`options.table = true` to mount the same data as a DOM table instead of a canvas
chart (the table uses FoF's `table_model` view model, supports sortable headers
(click cycles asc/desc/off and emits `table_sort`), paging and row selection,
double-click cell editing emitting `table_edit`, a page-size selector, a cross-column local filter input
(matching string columns by substring and numeric columns by parsed value) and column visibility
checkboxes, a page-scope checkbox (`data-fof-table-page-scope`, emitting `table_view { page_scope }`
to restrict a linked chart to the current page), row hover emitting `table_hover` plus immediate
hover highlight, sets and emits `table_focus { row_id }` with `table_select` on row click, emits `table_view` through `host.send`, and updates from
`update`/`apply` row deltas,
`{ view }` deltas for projection/sort/page state or `{ state }` deltas for selection/shared filter). The wasm events are delivered after the context borrow is released (FoF ADR 0107),
so callbacks may query `tooltip`/`legend_layout` synchronously without deferring.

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

Examples: `examples/yaml/34.fof.addon.yaml` (mount from a data slot, append a row delta through
the `updates` list slot, and route interaction events to `sink: {dest: fof/select}`),
`examples/yaml/37.fof.table.yaml` (table display mode with initial sort and pagination),
`examples/yaml/38.fof.bar.addon.yaml` (bar chart with bar-top guide and controls),
`examples/yaml/39.fof.polar.addon.yaml` (polar weighted donut with aggregate/percent transforms),
`examples/yaml/40.fof.radar.addon.yaml` (polar closed line radar with radial guides),
`examples/walkthrough.py` (the full fluxen walkthrough: FoF line chart grown by row deltas plus
three polar radar charts), and the focused `examples/walkthrough_fof.py` (line, `top_n` bar,
aggregated polar weighted donut and a table view, with built-in controls), all through the Addon
boundary.
