// FoF Addon module entry (ADR 0011 / 0097 in FoF): the thin fluxen-side adaptor over the FoF wasm
// carrier.
//
// `fof_wasm.js` / `fof_wasm_bg.wasm` are built from FoF's `crates/fof-wasm` and deployed next to
// this file. This file translates fluxen's page tokens into FoF's style tokens and forwards the
// Addon contract (mount/apply/update/resize/unmount). Interaction events are sent back through the
// host's `send(event, value)` callback by the wasm side.
//
// Payload: `{ spec, data?, state? }` (FoF spec JSON, optional data table, optional reader state).
// Options: optional `{ margin?, style? }` overrides; colours may be any CSS colour string or an
// `{r,g,b,a}` object. Unspecified tokens come from the page (`--fg`, `--bg`, `--muted-fg`,
// `--primary`, `--error`, `--warn`, `--border-color`) resolved by the browser, so the module follows
// the page theme.
// Deltas (`apply`): any subset of `{ spec?, data?, row_delta?, state? }`. The fluxen host feeds
// every row of an Addon `updates` list slot to `apply` as one delta.
import init, * as wasm from "./fof_wasm.js";

let runtime = null;

async function ensure() {
  if (!runtime) runtime = init();
  await runtime;
}

let probeContext = null;

function toRgba(value, fallback) {
  if (value === undefined) return toRgba(fallback);
  if (value === null) return null;
  if (typeof value === "object") {
    return { r: value.r ?? 0, g: value.g ?? 0, b: value.b ?? 0, a: value.a ?? 255 };
  }
  if (!probeContext) {
    const canvas = document.createElement("canvas");
    canvas.width = 1;
    canvas.height = 1;
    probeContext = canvas.getContext("2d", { willReadFrequently: true });
  }
  probeContext.clearRect(0, 0, 1, 1);
  probeContext.fillStyle = "#000000";
  probeContext.fillStyle = value;
  probeContext.fillRect(0, 0, 1, 1);
  const data = probeContext.getImageData(0, 0, 1, 1).data;
  return { r: data[0], g: data[1], b: data[2], a: data[3] };
}

function resolveToken(el, token, fallback) {
  const raw = getComputedStyle(el).getPropertyValue(token).trim();
  if (!raw) return fallback;
  const probe = document.createElement("span");
  probe.style.color = `var(${token})`;
  probe.style.display = "none";
  el.appendChild(probe);
  const resolved = getComputedStyle(probe).color || fallback;
  probe.remove();
  return resolved;
}

function styleFrom(el, options) {
  const given = options && options.style ? options.style : {};
  const computed = getComputedStyle(el);
  const foreground = resolveToken(el, "--fg", "#141414");
  const background = resolveToken(el, "--bg", "#ffffff");
  const muted = resolveToken(el, "--muted-fg", "#646464");
  const accent = resolveToken(el, "--primary", "#1e50c8");
  const error = resolveToken(el, "--error", "#c8501e");
  const warn = resolveToken(el, "--warn", "#28a05a");
  const boundary = resolveToken(el, "--border-color", "#d8d8d8");
  const palette = Array.isArray(given.series_colors)
    ? given.series_colors
    : [accent, error, warn];
  return {
    font_family: given.font_family ?? (computed.fontFamily || "system-ui, sans-serif"),
    font_size: given.font_size ?? 12,
    text_color: toRgba(given.text_color, foreground),
    axis_color: toRgba(given.axis_color, muted),
    axis_width: given.axis_width ?? 1,
    tick_length: given.tick_length ?? 4,
    label_gap: given.label_gap ?? 5,
    series_colors: palette.map((color) => toRgba(color)),
    sequential_colors: Array.isArray(given.sequential_colors)
      ? given.sequential_colors.map((color) => toRgba(color))
      : null,
    stroke_width: given.stroke_width ?? 2,
    point_radius: given.point_radius ?? 4,
    size_range: given.size_range ?? [3, 9],
    grid_color: given.grid_color === null ? null : toRgba(given.grid_color, boundary),
    grid_width: given.grid_width ?? 1,
    donut_hole: given.donut_hole ?? 0,
    background: given.background === null ? null : toRgba(given.background, background),
    selection_color: given.selection_color === null
      ? null
      : toRgba(given.selection_color, accent),
    hover_color: given.hover_color === null ? null : toRgba(given.hover_color, accent),
    focus_color: given.focus_color === null ? null : toRgba(given.focus_color, accent),
  };
}

function marginFrom(options) {
  const margin = options && options.margin ? options.margin : {};
  return {
    top: margin.top ?? 20,
    right: margin.right ?? 20,
    bottom: margin.bottom ?? 40,
    left: margin.left ?? 50,
  };
}

export async function mount(el, data, host, options) {
  await ensure();
  return wasm.mount(el, data, host, {
    style: styleFrom(el, options),
    margin: marginFrom(options),
  });
}

export function update(id, data) {
  return wasm.update(id, data);
}

export function apply(id, delta) {
  return wasm.apply(id, delta);
}

export function resize(id, width, height) {
  return wasm.resize(id, width, height);
}

export function unmount(id) {
  return wasm.unmount(id);
}
