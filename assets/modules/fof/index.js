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
//
// Deltas (`apply`): any subset of `{ spec?, data?, row_delta?, state?, style?, color_scheme? }`.
// `color_scheme` tunes the shared OKLCH scheme (omitted/`null` falls back to the default Morandi
// scheme; the legacy palette arrays are gone); `style` merges full style overrides. The fluxen
// host feeds every row of an Addon `updates` list slot to `apply` as one delta.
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

const DEFAULT_COLOR_SCHEME = {
  lightness: 0.68,
  chroma: 0.06,
  hue_range: { start: 0, end: 360 },
  category: {},
  data: {
    low: { l: 0.84, c: 0.035, h: 230 },
    high: { l: 0.48, c: 0.1, h: 280 },
  },
  overrides: {},
  highlight: {
    hover: { lightness: 0.08, chroma: 0.02 },
    focus: { lightness: 0.12, chroma: 0.03 },
    selected: { lightness: -0.1, chroma: -0.01 },
  },
};

function colorSchemeFrom(given) {
  const base = DEFAULT_COLOR_SCHEME;
  if (!given || typeof given !== "object") return base;
  const overrides = {};
  if (given.overrides && typeof given.overrides === "object") {
    for (const [key, value] of Object.entries(given.overrides)) {
      overrides[key] = toRgba(value);
    }
  }
  const highlight = given.highlight || {};
  const data = given.data || {};
  return {
    lightness: given.lightness ?? base.lightness,
    chroma: given.chroma ?? base.chroma,
    hue_range: { ...base.hue_range, ...(given.hue_range || {}) },
    category: { ...base.category, ...(given.category || {}) },
    data: {
      ...base.data,
      ...data,
      low: { ...base.data.low, ...(data.low || {}) },
      high: { ...base.data.high, ...(data.high || {}) },
    },
    overrides,
    highlight: {
      hover: { ...base.highlight.hover, ...(highlight.hover || {}) },
      focus: { ...base.highlight.focus, ...(highlight.focus || {}) },
      selected: { ...base.highlight.selected, ...(highlight.selected || {}) },
    },
  };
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
  const scheme = colorSchemeFrom(given.color_scheme);
  return {
    font_family: given.font_family ?? (computed.fontFamily || "system-ui, sans-serif"),
    font_size: given.font_size ?? 12,
    text_color: toRgba(given.text_color, foreground),
    axis_color: toRgba(given.axis_color, muted),
    axis_width: given.axis_width ?? 1,
    tick_length: given.tick_length ?? 4,
    label_gap: given.label_gap ?? 5,
    color_scheme: scheme,
    stroke_width: given.stroke_width ?? 2,
    point_radius: given.point_radius ?? 4,
    size_range: given.size_range ?? [3, 9],
    grid_color: given.grid_color === null ? null : toRgba(given.grid_color, boundary),
    grid_width: given.grid_width ?? 1,
    donut_hole: given.donut_hole ?? 0,
    background: given.background === null ? null : toRgba(given.background, background),
    selection_color: given.selection_color == null ? null : toRgba(given.selection_color, accent),
    hover_color: given.hover_color == null ? null : toRgba(given.hover_color, accent),
    focus_color: given.focus_color == null ? null : toRgba(given.focus_color, accent),
  };
}

function marginFrom(options) {
  const margin = options && options.margin ? options.margin : {};
  return {
    top: margin.top ?? 40,
    right: margin.right ?? 42,
    bottom: margin.bottom ?? 52,
    left: margin.left ?? 50,
  };
}

const mounts = new Map();
let tableSeq = 0;
const LEGEND_INSET = 8;

function formatCell(value) {
  if (value === null || value === undefined) return "";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}

function rowsFromData(data) {
  if (!data || typeof data !== "object") return [];
  if (Array.isArray(data.rows)) return data.rows;
  if (Array.isArray(data.ids) && data.columns && typeof data.columns === "object") {
    const names = Object.keys(data.columns);
    return data.ids.map((id, index) => {
      const fields = {};
      for (const name of names) {
        const column = data.columns[name];
        fields[name] = Array.isArray(column) && index < column.length ? column[index] : null;
      }
      return { id, fields };
    });
  }
  return [];
}

function tableFilterPredicate(text, columns) {
  const clauses = columns.map((field) => ({
    op: "like",
    field,
    pattern: `*${text}*`,
    ignore_case: true,
  }));
  if (text.trim() !== "") {
    const numeric = Number(text);
    if (Number.isFinite(numeric)) {
      for (const field of columns) {
        clauses.push({ op: "compare", field, cmp: "eq", value: numeric });
      }
    }
  }
  if (clauses.length === 0) return null;
  return clauses.length === 1 ? clauses[0] : { op: "or", clauses };
}

function renderTable(state) {
  const request = {
    data: { rows: state.rows },
    shared_filter: state.shared_filter ?? null,
    view: state.view,
    selection: state.selection,
    hover: state.hover ?? null,
    focus: state.focus ?? null,
  };
  let model;
  try {
    model = wasm.table_model(request);
  } catch (error) {
    state.table.textContent = `table error: ${error && error.message ? error.message : error}`;
    state.controls.textContent = "";
    return;
  }
  state.view.page = model.page;
  state.view.page_size = model.page_size;
  const doc = state.wrapper.ownerDocument;
  const table = doc.createElement("table");
  table.setAttribute("data-fof-table", "");
  table.style.cssText =
    "border-collapse:collapse;width:100%;font-size:12px;color:var(--fg, #141414);";
  const thead = doc.createElement("thead");
  const headRow = doc.createElement("tr");
  for (const column of model.columns) {
    const th = doc.createElement("th");
    const active = (model.sort || []).find((key) => key.field === column);
    th.textContent = active ? `${column} ${active.order === "asc" ? "▲" : "▼"}` : column;
    th.style.cssText =
      "text-align:left;padding:2px 6px;border-bottom:1px solid var(--border-color, #d8d8d8);font-weight:600;cursor:pointer;user-select:none;";
    th.addEventListener("click", () => {
      const nextOrder = !active ? "asc" : active.order === "asc" ? "desc" : null;
      state.view.sort = nextOrder ? [{ field: column, order: nextOrder }] : [];
      state.view.page = 0;
      if (state.host && typeof state.host.send === "function") {
        state.host.send("table_sort", { field: column, order: nextOrder });
      }
      renderTable(state);
    });
    headRow.appendChild(th);
  }
  thead.appendChild(headRow);
  table.appendChild(thead);
  const tbody = doc.createElement("tbody");
  if (model.rows.length === 0) {
    const emptyRow = doc.createElement("tr");
    const emptyCell = doc.createElement("td");
    emptyCell.colSpan = Math.max(1, model.columns.length);
    emptyCell.textContent = "No rows";
    emptyCell.style.cssText =
      "padding:6px;color:var(--muted-fg, #646464);font-style:italic;text-align:center;";
    emptyRow.appendChild(emptyCell);
    tbody.appendChild(emptyRow);
  }
  for (const row of model.rows) {
    const tr = doc.createElement("tr");
    tr.setAttribute("data-fof-table-row", row.id);
    if (row.selected) tr.setAttribute("data-fof-table-selected", "");
    if (row.hovered) tr.setAttribute("data-fof-table-hovered", "");
    if (row.focused) tr.setAttribute("data-fof-table-focused", "");
    const rowBackground = row.selected
      ? "var(--primary-soft, #e8eefc)"
      : row.hovered
        ? "var(--hover-soft, rgba(74, 111, 165, 0.08))"
        : row.focused
          ? "var(--focus-soft, rgba(74, 111, 165, 0.12))"
          : "transparent";
    tr.style.cssText = `background:${rowBackground};cursor:pointer;${
      row.focused ? "outline:1px solid var(--primary, #4a6fa5);outline-offset:-1px;" : ""
    }`;
    tr.addEventListener("mouseenter", () => {
      if (!row.selected) tr.style.background = "var(--hover-soft, rgba(74, 111, 165, 0.08))";
      if (state.hover === row.id) return;
      state.hover = row.id;
      if (state.host && typeof state.host.send === "function") {
        state.host.send("table_hover", { row_id: row.id });
      }
    });
    tr.addEventListener("mouseleave", () => {
      if (!row.selected) tr.style.background = "transparent";
      if (state.hover !== row.id) return;
      state.hover = null;
      if (state.host && typeof state.host.send === "function") {
        state.host.send("table_hover", { row_id: null });
      }
    });
    tr.addEventListener("click", () => {
      const index = state.selection.indexOf(row.id);
      if (index >= 0) state.selection.splice(index, 1);
      else state.selection.push(row.id);
      state.focus = row.id;
      if (state.host && typeof state.host.send === "function") {
        state.host.send("table_focus", { row_id: row.id });
        state.host.send("table_select", { row_id: row.id, selected: index < 0 });
      }
      renderTable(state);
    });
    for (let cellIndex = 0; cellIndex < row.cells.length; cellIndex += 1) {
      const cell = row.cells[cellIndex];
      const td = doc.createElement("td");
      td.textContent = formatCell(cell);
      td.style.cssText = "padding:2px 6px;border-bottom:1px solid var(--border-color, #eeeeee);";
      td.title = "double-click to edit";
      td.addEventListener("dblclick", () => {
        const column = model.columns[cellIndex];
        if (!column) return;
        const input = doc.createElement("input");
        input.value = formatCell(cell);
        input.style.cssText =
          "width:100%;font:inherit;font-size:11px;padding:0 2px;background:var(--bg, #ffffff);color:var(--fg, #141414);border:1px solid var(--primary, #4a6fa5);";
        input.addEventListener("click", (event) => event.stopPropagation());
        td.replaceChildren(input);
        input.focus();
        input.select();
        let done = false;
        const commit = (save) => {
          if (done) return;
          done = true;
          if (!save) {
            td.textContent = formatCell(cell);
            return;
          }
          const text = input.value;
          let value = text;
          if (typeof cell === "number" && text.trim() !== "" && Number.isFinite(Number(text))) {
            value = Number(text);
          } else if (typeof cell === "boolean" && (text === "true" || text === "false")) {
            value = text === "true";
          }
          const target = state.rows.find((entry) => entry.id === row.id);
          if (target && target.fields && typeof target.fields === "object") {
            target.fields[column] = value;
          }
          if (state.host && typeof state.host.send === "function") {
            state.host.send("table_edit", { row_id: row.id, field: column, value });
          }
          renderTable(state);
        };
        input.addEventListener("blur", () => commit(true));
        input.addEventListener("keydown", (event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            input.blur();
          } else if (event.key === "Escape") {
            event.preventDefault();
            commit(false);
          }
        });
      });
      tr.appendChild(td);
    }
    tbody.appendChild(tr);
  }
  table.appendChild(tbody);
  state.table.replaceChildren(table);
  const total = model.total_rows;
  const allPages = model.page_size === 0;
  const first = total === 0 ? 0 : allPages ? 1 : model.page * model.page_size + 1;
  const last = total === 0
    ? 0
    : allPages
      ? total
      : Math.min(total, (model.page + 1) * model.page_size);
  state.controls.replaceChildren();
  const label = doc.createElement("span");
  label.textContent = `${first}-${last} / ${total} (page ${model.page + 1}/${model.total_pages})`;
  label.style.cssText = "font-size:11px;color:var(--muted-fg, #646464);";
  const prev = doc.createElement("button");
  prev.textContent = "Prev";
  prev.disabled = model.page === 0;
  prev.addEventListener("click", () => {
    state.view.page = Math.max(0, state.view.page - 1);
    if (state.host && typeof state.host.send === "function") {
      state.host.send("table_view", { page: state.view.page });
    }
    renderTable(state);
  });
  const next = doc.createElement("button");
  next.textContent = "Next";
  next.disabled = model.page + 1 >= model.total_pages;
  next.addEventListener("click", () => {
    state.view.page += 1;
    if (state.host && typeof state.host.send === "function") {
      state.host.send("table_view", { page: state.view.page });
    }
    renderTable(state);
  });
  state.controls.appendChild(prev);
  state.controls.appendChild(label);
  state.controls.appendChild(next);
  const filter = doc.createElement("input");
  filter.type = "search";
  filter.setAttribute("data-fof-table-filter", "");
  filter.placeholder = "Filter";
  filter.value = state.filterText || "";
  filter.style.cssText =
    "width:110px;font-size:11px;padding:1px 4px;background:var(--bg, #ffffff);color:var(--fg, #141414);border:1px solid var(--border-color, #d8d8d8);border-radius:3px;";
  filter.addEventListener("change", () => {
    state.filterText = filter.value.trim();
    state.view.local_filter = state.filterText
      ? tableFilterPredicate(state.filterText, model.columns)
      : null;
    state.view.page = 0;
    if (state.host && typeof state.host.send === "function") {
      state.host.send("table_view", {
        local_filter: state.view.local_filter,
        page: 0,
      });
    }
    renderTable(state);
  });
  state.controls.appendChild(filter);
  const fields = [];
  for (const row of state.rows) {
    if (row.fields && typeof row.fields === "object") {
      for (const key of Object.keys(row.fields)) {
        if (!fields.includes(key)) fields.push(key);
      }
    }
  }
  const visibleFields = state.view.columns.length ? state.view.columns : fields.slice();
  for (const field of fields) {
    const wrap = doc.createElement("label");
    wrap.style.cssText = "display:inline-flex;align-items:center;gap:2px;font-size:11px;";
    const input = doc.createElement("input");
    input.type = "checkbox";
    input.checked = visibleFields.includes(field);
    input.disabled = input.checked && visibleFields.length === 1;
    input.setAttribute("data-fof-table-column", field);
    input.addEventListener("change", () => {
      const current = state.view.columns.length ? state.view.columns.slice() : fields.slice();
      let next = input.checked
        ? current.includes(field)
          ? current
          : current.concat(field)
        : current.filter((name) => name !== field);
      if (next.length === fields.length) next = [];
      else if (next.length === 0) next = [field];
      state.view.columns = next;
      state.view.page = 0;
      if (state.host && typeof state.host.send === "function") {
        state.host.send("table_view", { columns: next, page: 0 });
      }
      renderTable(state);
    });
    const caption = doc.createElement("span");
    caption.textContent = field;
    wrap.appendChild(input);
    wrap.appendChild(caption);
    state.controls.appendChild(wrap);
  }
  const pageSize = doc.createElement("select");
  pageSize.setAttribute("data-fof-table-page-size", "");
  pageSize.style.cssText =
    "font-size:11px;background:var(--bg, #ffffff);color:var(--fg, #141414);border:1px solid var(--border-color, #d8d8d8);border-radius:3px;";
  const sizes = [
    [10, "10 / page"],
    [20, "20 / page"],
    [50, "50 / page"],
    [0, "All"],
  ];
  if (!sizes.some(([value]) => value === state.view.page_size)) {
    sizes.push([state.view.page_size, `${state.view.page_size} / page`]);
  }
  for (const [value, text] of sizes) {
    const option = doc.createElement("option");
    option.value = String(value);
    option.textContent = text;
    if (value === state.view.page_size) option.selected = true;
    pageSize.appendChild(option);
  }
  pageSize.addEventListener("change", () => {
    state.view.page_size = Number(pageSize.value);
    state.view.page = 0;
    if (state.host && typeof state.host.send === "function") {
      state.host.send("table_view", {
        page_size: state.view.page_size,
        page: 0,
      });
    }
    renderTable(state);
  });
  state.controls.appendChild(pageSize);
  const pageScopeWrap = doc.createElement("label");
  pageScopeWrap.style.cssText = "display:inline-flex;align-items:center;gap:2px;font-size:11px;";
  pageScopeWrap.title = "Restrict the linked chart to this table page";
  const pageScope = doc.createElement("input");
  pageScope.type = "checkbox";
  pageScope.checked = Boolean(state.page_scope);
  pageScope.setAttribute("data-fof-table-page-scope", "");
  pageScope.addEventListener("change", () => {
    state.page_scope = pageScope.checked;
    if (state.host && typeof state.host.send === "function") {
      state.host.send("table_view", { page_scope: state.page_scope });
    }
    renderTable(state);
  });
  const pageScopeCaption = doc.createElement("span");
  pageScopeCaption.textContent = "page scope";
  pageScopeWrap.appendChild(pageScope);
  pageScopeWrap.appendChild(pageScopeCaption);
  state.controls.appendChild(pageScopeWrap);
}
const LEGEND_ROW_GAP = 4;

function colorCss(color) {
  if (!color) return "transparent";
  const alpha = color.a === undefined ? 255 : color.a;
  return `rgba(${color.r}, ${color.g}, ${color.b}, ${alpha / 255})`;
}

function srgbToLinear(value) {
  return value <= 0.04045 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4);
}

function linearToSrgb(value) {
  const clamped = Math.max(0, Math.min(1, value));
  return clamped <= 0.0031308 ? clamped * 12.92 : 1.055 * Math.pow(clamped, 1 / 2.4) - 0.055;
}

function oklabToLinearSrgb(l, a, b) {
  const l_ = l + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = l - 0.0894841775 * a - 1.291485548 * b;
  const l3 = l_ * l_ * l_;
  const m3 = m_ * m_ * m_;
  const s3 = s_ * s_ * s_;
  return [
    4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
    -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
    -0.0041960863 * l3 - 0.7034186147 * m3 + 1.707614701 * s3,
  ];
}

function inSrgbGamut(rgb) {
  const eps = 1e-6;
  return rgb.every((channel) => channel >= -eps && channel <= 1 + eps);
}

function oklchToRgba(l, c, h, alpha = 255) {
  const lightness = Number.isFinite(l) ? Math.max(0, Math.min(1, l)) : 0;
  let chroma = Number.isFinite(c) ? Math.max(0, c) : 0;
  const hue = Number.isFinite(h) ? h : 0;
  const rad = (hue * Math.PI) / 180;
  const cos = Math.cos(rad);
  const sin = Math.sin(rad);
  let rgb = oklabToLinearSrgb(lightness, cos * chroma, sin * chroma);
  if (!inSrgbGamut(rgb)) {
    let low = 0;
    let high = chroma;
    for (let i = 0; i < 32; i += 1) {
      const mid = (low + high) / 2;
      const candidate = oklabToLinearSrgb(lightness, cos * mid, sin * mid);
      if (inSrgbGamut(candidate)) low = mid;
      else high = mid;
    }
    chroma = low;
    rgb = oklabToLinearSrgb(lightness, cos * chroma, sin * chroma);
  }
  const byte = (channel) => Math.round(linearToSrgb(channel) * 255);
  return { r: byte(rgb[0]), g: byte(rgb[1]), b: byte(rgb[2]), a: alpha };
}

function rgbaToOklch(color) {
  const r = srgbToLinear(Math.max(0, Math.min(255, Number(color && color.r) || 0)) / 255);
  const g = srgbToLinear(Math.max(0, Math.min(255, Number(color && color.g) || 0)) / 255);
  const b = srgbToLinear(Math.max(0, Math.min(255, Number(color && color.b) || 0)) / 255);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const lightness = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  const chroma = Math.hypot(a, bb);
  let hue = (Math.atan2(bb, a) * 180) / Math.PI;
  if (hue < 0) hue += 360;
  if (chroma < 1e-9) hue = 0;
  return { l: lightness, c: chroma, h: hue };
}

function wrapHue(hue) {
  if (hue >= 0 && hue <= 360) return hue;
  return ((hue % 360) + 360) % 360;
}

function formatOklchTerm(term, value) {
  return term === "H" ? String(Math.round(value)) : value.toFixed(2);
}

function oklchLiteral(l, c, h) {
  return `oklch(${l.toFixed(2)} ${c.toFixed(2)} ${Math.round(h)})`;
}

function ensureColorPickerStyle(doc) {
  if (doc.querySelector("style[data-fof-color-style]")) return;
  const style = doc.createElement("style");
  style.setAttribute("data-fof-color-style", "");
  style.textContent = `
.fof-color-row { display:flex; align-items:center; gap:4px; }
.fof-color-row[data-term="L"] input[type="range"] { --bar: linear-gradient(to right, oklch(0 0 0), oklch(1 0 0)); }
.fof-color-row[data-term="C"] input[type="range"] { --bar: linear-gradient(to right, oklch(var(--l, 0.7) 0 var(--h, 0)), oklch(var(--l, 0.7) 0.4 var(--h, 0))); }
.fof-color-row[data-term="H"] input[type="range"] { --bar: linear-gradient(to right, oklch(0.7 0.15 0), oklch(0.7 0.15 30), oklch(0.7 0.15 60), oklch(0.7 0.15 90), oklch(0.7 0.15 120), oklch(0.7 0.15 150), oklch(0.7 0.15 180), oklch(0.7 0.15 210), oklch(0.7 0.15 240), oklch(0.7 0.15 270), oklch(0.7 0.15 300), oklch(0.7 0.15 330), oklch(0.7 0.15 360)); }
.fof-color-row input[type="range"] { appearance:none; -webkit-appearance:none; height:14px; flex:1 1 auto; min-width:70px; background:transparent; cursor:pointer; }
.fof-color-row input[type="range"]::-webkit-slider-runnable-track { height:14px; border-radius:7px; background:var(--bar, var(--secondary, #e8e8e8)); box-shadow:inset 0 0 0 1px var(--border-color, #d8d8d8); }
.fof-color-row input[type="range"]::-webkit-slider-thumb { appearance:none; -webkit-appearance:none; width:10px; height:10px; margin-top:2px; border:none; border-radius:50%; background:var(--fg, #141414); box-shadow:0 0 0 2px var(--bg, #ffffff); }
.fof-color-row input[type="range"]::-moz-range-track { height:14px; border-radius:7px; background:var(--bar, var(--secondary, #e8e8e8)); box-shadow:inset 0 0 0 1px var(--border-color, #d8d8d8); }
.fof-color-row input[type="range"]::-moz-range-thumb { width:10px; height:10px; border:none; border-radius:50%; background:var(--fg, #141414); box-shadow:0 0 0 2px var(--bg, #ffffff); }
.fof-color-row input[type="range"]:focus-visible { outline:2px solid var(--fg, #141414); outline-offset:2px; }
`;
  (doc.head || doc.documentElement).appendChild(style);
}

function makeOverlay(wrapper, attr, css) {
  const node = wrapper.ownerDocument.createElement("div");
  node.setAttribute(attr, "");
  node.style.cssText = css;
  wrapper.appendChild(node);
  return node;
}

function hideTooltip(state) {
  state.tooltip.style.display = "none";
  state.tooltip.textContent = "";
  if (state.guides) {
    state.guides.replaceChildren();
    state.guides.style.display = "none";
  }
  state.hover = null;
}

function drawGuide(state, guide) {
  const svg = state.guides;
  if (!svg) return;
  const doc = svg.ownerDocument;
  const ns = "http://www.w3.org/2000/svg";
  svg.replaceChildren();
  if (!guide || !guide.shape) {
    svg.style.display = "none";
    return;
  }
  const shape = guide.shape;
  const add = (name, attrs) => {
    const element = doc.createElementNS(ns, name);
    for (const [key, value] of Object.entries(attrs)) {
      element.setAttribute(key, String(value));
    }
    svg.appendChild(element);
    return element;
  };
  const lineStyle =
    "stroke:var(--muted-fg, #9a9a9a);stroke-width:1;stroke-dasharray:4 3;fill:none;";
  if (shape.kind === "vertical") {
    add("line", { x1: shape.x, y1: shape.y0, x2: shape.x, y2: shape.y1, style: lineStyle });
  } else if (shape.kind === "horizontal") {
    add("line", { x1: shape.x0, y1: shape.y, x2: shape.x1, y2: shape.y, style: lineStyle });
  } else if (shape.kind === "radial") {
    add("line", {
      x1: shape.cx,
      y1: shape.cy,
      x2: shape.x,
      y2: shape.y,
      style: lineStyle,
    });
  } else if (shape.kind === "ring") {
    add("circle", {
      cx: shape.cx,
      cy: shape.cy,
      r: shape.r,
      style: lineStyle,
    });
  }
  for (const point of guide.points || []) {
    const color = point.color ? colorCss(point.color) : "var(--fg, #141414)";
    add("circle", {
      cx: point.x,
      cy: point.y,
      r: 3.2,
      "data-fof-guide-point": point.row_id,
      style: `stroke:${color};stroke-width:1.2;fill:${
        point.hollow ? "var(--bg, #ffffff)" : color
      };`,
    });
  }
  svg.style.display = "block";
}

function showTooltip(state, layout) {
  const node = state.tooltip;
  drawGuide(state, layout.guide);
  node.textContent = "";
  if (layout.title) {
    const title = node.ownerDocument.createElement("div");
    title.className = "fof-tooltip-title";
    title.style.fontWeight = "600";
    title.textContent = layout.title.value;
    node.appendChild(title);
  }
  const comparison = Array.isArray(layout.comparison) ? layout.comparison : [];
  const rows = comparison.length
    ? comparison.map((item) => ({
        id: item.row_id,
        label: item.series ?? item.row_id,
        value: item.value,
        color: item.color ?? null,
      }))
    : (layout.entries || []).map((entry) => ({
        id: null,
        label: entry.field,
        value: entry.value,
        color: null,
      }));
  for (const entry of rows) {
    const line = node.ownerDocument.createElement("div");
    line.className = "fof-tooltip-entry";
    line.style.cssText = "display:flex;align-items:center;gap:4px;";
    if (entry.color) {
      const swatch = node.ownerDocument.createElement("span");
      swatch.style.cssText = `display:inline-block;width:8px;height:8px;border-radius:2px;background:${colorCss(entry.color)};`;
      line.appendChild(swatch);
    }
    const text = node.ownerDocument.createElement("span");
    text.textContent = `${entry.label}: ${entry.value}`;
    if (entry.id && entry.id === layout.row_id) text.style.fontWeight = "600";
    line.appendChild(text);
    node.appendChild(line);
  }
  node.style.left = `${layout.x}px`;
  node.style.top = `${layout.y}px`;
  node.style.display = "block";
}

function clearLegend(state) {
  state.legend.textContent = "";
}

function refreshColorLegend(state) {
  const node = state.colorLegend;
  node.textContent = "";
  let info = null;
  try {
    info = wasm.color_legend(state.id);
  } catch (_error) {
    info = null;
  }
  if (!info || !info.stops || info.stops.length < 2 || state.colorLegendEnabled === false) {
    node.style.display = "none";
    return;
  }
  const doc = node.ownerDocument;
  const title = doc.createElement("div");
  title.textContent = info.field;
  title.style.cssText =
    "font-size:10px;opacity:0.75;margin-bottom:2px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;";
  node.appendChild(title);
  const bar = doc.createElement("div");
  bar.setAttribute("data-fof-color-legend-bar", "");
  const stops = info.stops
    .map((stop) => `${colorCss(stop.color)} ${(stop.position * 100).toFixed(2)}%`)
    .join(", ");
  bar.style.cssText = `height:8px;border-radius:2px;background:linear-gradient(to right, ${stops});`;
  node.appendChild(bar);
  const ticks = doc.createElement("div");
  ticks.style.cssText = "position:relative;height:12px;margin-top:1px;";
  for (const tick of info.ticks || []) {
    const label = doc.createElement("span");
    label.textContent = tick.label;
    label.style.cssText = `position:absolute;left:${(tick.position * 100).toFixed(2)}%;transform:translateX(-50%);white-space:nowrap;font-size:10px;`;
    ticks.appendChild(label);
  }
  node.appendChild(ticks);
  node.style.display = "block";
}

function refreshLegend(state) {
  const wrapper = state.wrapper;
  const width = wrapper.clientWidth;
  const height = wrapper.clientHeight;
  clearLegend(state);
  refreshColorLegend(state);
  if (width <= 0 || height <= 0 || state.legendEnabled === false) return;
  let items = [];
  const originX = LEGEND_INSET;
  const originY = LEGEND_INSET;
  const maxWidth = Math.max(1, width - 2 * LEGEND_INSET - 34);
  try {
    items = wasm.legend_layout_wrapped(state.id, originX, originY, maxWidth);
    if (!items || items.length === 0) return;
  } catch (_error) {
    return;
  }
  state.legendOriginX = originX;
  state.legendOriginY = originY;
  state.legendMaxWidth = maxWidth;
  for (const item of items) {
    const entry = wrapper.ownerDocument.createElement("div");
    entry.setAttribute("data-fof-legend-item", "");
    entry.setAttribute("data-series", item.series);
    entry.style.cssText = [
      "position:absolute",
      `left:${item.x}px`,
      `top:${item.y}px`,
      `width:${item.width}px`,
      `height:${item.height}px`,
      "display:flex",
      "align-items:center",
      `gap:${LEGEND_ROW_GAP}px`,
      "box-sizing:border-box",
      "overflow:hidden",
      "pointer-events:auto",
      "cursor:pointer",
      "font-size:12px",
      "line-height:1",
      "color:var(--fg, #141414)",
      item.hidden ? "opacity:0.45" : "",
    ]
      .filter(Boolean)
      .join(";");
    const swatch = wrapper.ownerDocument.createElement("span");
    swatch.style.cssText = [
      `width:${item.swatch_size}px`,
      `height:${item.swatch_size}px`,
      "flex:none",
      "box-sizing:border-box",
      "border-radius:2px",
      `background:${item.hidden ? "transparent" : colorCss(item.color)}`,
      `border:1px solid ${item.hidden ? colorCss(item.color) : "transparent"}`,
    ].join(";");
    const label = wrapper.ownerDocument.createElement("span");
    label.textContent = item.series;
    label.style.cssText =
      "min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;";
    entry.appendChild(swatch);
    entry.appendChild(label);
    entry.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const rect = wrapper.getBoundingClientRect();
      const x = event.clientX - rect.left;
      const y = event.clientY - rect.top;
      try {
        wasm.legend_click_wrapped(
          state.id,
          x,
          y,
          state.legendOriginX,
          state.legendOriginY,
          state.legendMaxWidth,
          0,
        );
      } catch (_error) {
        // A stale context during teardown is harmless.
      }
      hideTooltip(state);
      refreshLegend(state);
      refreshControls(state);
    });
    state.legend.appendChild(entry);
  }
}

function updateSchemeOverride(state, category, rgba) {
  const current =
    state.style.color_scheme && typeof state.style.color_scheme === "object"
      ? state.style.color_scheme
      : { ...DEFAULT_COLOR_SCHEME };
  const overrides = { ...(current.overrides || {}) };
  if (rgba) overrides[category] = rgba;
  else delete overrides[category];
  state.style = { ...state.style, color_scheme: { ...current, overrides } };
}

function setSettingsOpen(state, open) {
  if (!state || !state.controls) return;
  state.controlsOpen = Boolean(open);
  state.controls.style.transform = state.controlsOpen ? "translateX(0)" : "translateX(100%)";
  if (state.settingsButton) {
    state.settingsButton.setAttribute("aria-expanded", state.controlsOpen ? "true" : "false");
  }
}

function snapshotCanvas(state) {
  const doc = state.wrapper.ownerDocument;
  const canvas = state.wrapper.querySelector("canvas[data-fof-canvas]");
  if (!canvas || !canvas.width || !canvas.height) return null;
  const overlay = doc.createElement("canvas");
  overlay.setAttribute("data-fof-transition-overlay", "");
  overlay.width = canvas.width;
  overlay.height = canvas.height;
  overlay.style.cssText =
    "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;z-index:1;";
  try {
    const ctx = overlay.getContext("2d");
    if (!ctx) return null;
    ctx.drawImage(canvas, 0, 0);
  } catch (_error) {
    return null;
  }
  return overlay;
}

function animateCanvasChange(state, mutate, duration = 220) {
  const reduced =
    typeof window !== "undefined" &&
    window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const previousOverlay = state.transitionOverlay;
  if (previousOverlay) {
    previousOverlay.remove();
    state.transitionOverlay = null;
  }
  const overlay = reduced ? null : snapshotCanvas(state);
  mutate();
  if (!overlay) return;
  state.wrapper.appendChild(overlay);
  state.transitionOverlay = overlay;
  let start = null;
  const step = (now) => {
    if (state.transitionOverlay !== overlay) return;
    if (start === null) start = now;
    const progress = Math.min(1, (now - start) / duration);
    const eased = 1 - Math.pow(1 - progress, 3);
    overlay.style.opacity = String(1 - eased);
    if (progress < 1) {
      requestAnimationFrame(step);
    } else {
      overlay.remove();
      if (state.transitionOverlay === overlay) state.transitionOverlay = null;
    }
  };
  requestAnimationFrame(step);
}

function syncCanvasSize(state) {
  if (!state || state.mode === "table") return;
  const width = Math.max(1, Math.round(state.wrapper.clientWidth));
  const height = Math.max(1, Math.round(state.wrapper.clientHeight));
  if (Math.abs(width - state.viewWidth) < 0.5 && Math.abs(height - state.viewHeight) < 0.5) return;
  state.viewWidth = width;
  state.viewHeight = height;
  try {
    wasm.resize(state.id, width, height);
  } catch (_error) {
    return;
  }
  hideTooltip(state);
  refreshLegend(state);
}

function refreshControls(state) {
  const box = state.controls;
  if (!box) return;
  const hadFocus = box.contains(box.ownerDocument.activeElement);
  if (hadFocus) state.ignoreFocusCloseUntil = Date.now() + 120;
  let model;
  try {
    model = wasm.context_controls(state.id);
  } catch (_error) {
    return;
  }
  if (!model) return;
  const doc = box.ownerDocument;
  box.replaceChildren();
  const heading = doc.createElement("div");
  heading.textContent = "Settings";
  heading.style.cssText =
    "font-weight:600;font-size:12px;padding-bottom:4px;border-bottom:1px solid var(--border-color, #d8d8d8);";
  box.appendChild(heading);
  const addSelect = (name, label, control, setter) => {
    if (!control || !Array.isArray(control.options) || control.options.length <= 1) return;
    const wrap = doc.createElement("div");
    wrap.style.cssText = "display:flex;flex-direction:column;gap:3px;";
    const caption = doc.createElement("span");
    caption.textContent = label;
    caption.style.cssText = "color:var(--muted-fg, #646464);font-size:10px;";
    const pills = doc.createElement("div");
    pills.setAttribute("data-fof-control", name);
    pills.style.cssText =
      "display:flex;align-items:center;gap:1px;padding:2px;box-sizing:border-box;width:100%;border:1px solid var(--border-color, #d8d8d8);border-radius:999px;background:var(--bg, #ffffff);overflow:hidden;";
    for (const option of control.options) {
      const button = doc.createElement("button");
      button.type = "button";
      button.textContent = option.label;
      button.title = option.label;
      button.setAttribute("data-fof-option", JSON.stringify(option.value));
      button.setAttribute("aria-pressed", option.selected ? "true" : "false");
      button.style.cssText =
        `flex:1 1 0;min-width:0;border:none;border-radius:999px;padding:3px 4px;font-size:10px;line-height:1.2;cursor:pointer;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;` +
        (option.selected
          ? "background:var(--primary, #3b82f6);color:#ffffff;"
          : "background:transparent;color:var(--fg, #141414);");
      button.addEventListener("click", (event) => {
        event.preventDefault();
        event.stopPropagation();
        if (option.selected) return;
        let applied = false;
        try {
          animateCanvasChange(state, () => setter(option.value));
          applied = true;
        } catch (_error) {
          // Ignore rejected switches (the state stays valid).
        }
        if (applied && state.host && typeof state.host.send === "function") {
          state.host.send("control", { control: name, value: option.value });
        }
        hideTooltip(state);
        refreshLegend(state);
        refreshControls(state);
      });
      pills.appendChild(button);
    }
    wrap.appendChild(caption);
    wrap.appendChild(pills);
    box.appendChild(wrap);
  };
  addSelect("coordinate", "coord", model.coordinate, (value) =>
    wasm.set_coordinate(state.id, value),
  );
  addSelect("mark", "mark", model.mark, (value) => wasm.set_mark(state.id, value));
  addSelect("stack", "stack", model.stack, (value) => wasm.set_stack(state.id, value));
  const surfaceOptions = [];
  if (model.fill) surfaceOptions.push({ name: "fill", label: "Fill", control: model.fill });
  if (model.stroke) surfaceOptions.push({ name: "stroke", label: "Stroke", control: model.stroke });
  if (surfaceOptions.length > 0) {
    const wrap = doc.createElement("div");
    wrap.style.cssText = "display:flex;flex-direction:column;gap:3px;";
    const caption = doc.createElement("span");
    caption.textContent = "fill / stroke";
    caption.style.cssText = "color:var(--muted-fg, #646464);font-size:10px;";
    const pills = doc.createElement("div");
    pills.setAttribute("data-fof-control", "surface");
    pills.style.cssText =
      "display:flex;align-items:center;gap:1px;padding:2px;box-sizing:border-box;width:100%;border:1px solid var(--border-color, #d8d8d8);border-radius:999px;background:var(--bg, #ffffff);overflow:hidden;";
    for (const option of surfaceOptions) {
      const button = doc.createElement("button");
      button.type = "button";
      button.textContent = option.label;
      button.title = option.label;
      button.setAttribute("data-fof-option", option.name);
      button.setAttribute("aria-pressed", option.control.value ? "true" : "false");
      button.style.cssText =
        `flex:1 1 0;min-width:0;border:none;border-radius:999px;padding:3px 4px;font-size:10px;line-height:1.2;cursor:pointer;white-space:nowrap;` +
        (option.control.value
          ? "background:var(--primary, #3b82f6);color:#ffffff;"
          : "background:transparent;color:var(--fg, #141414);");
      button.addEventListener("click", (event) => {
        event.preventDefault();
        event.stopPropagation();
        const next = !option.control.value;
        try {
          animateCanvasChange(state, () => {
            if (option.name === "fill") wasm.set_fill(state.id, next);
            else wasm.set_stroke(state.id, next);
          });
        } catch (_error) {
          // Ignore rejected surface toggles.
        }
        if (state.host && typeof state.host.send === "function") {
          state.host.send("control", { control: option.name, value: next });
        }
        hideTooltip(state);
        refreshLegend(state);
        refreshControls(state);
      });
      pills.appendChild(button);
    }
    wrap.appendChild(caption);
    wrap.appendChild(pills);
    box.appendChild(wrap);
  }
  const addSlider = (name, label, slider) => {
    if (!slider) return;
    const wrap = doc.createElement("label");
    wrap.style.cssText = "display:inline-flex;align-items:center;gap:3px;";
    const caption = doc.createElement("span");
    caption.textContent = label;
    const input = doc.createElement("input");
    input.type = "range";
    input.setAttribute("data-fof-control", name);
    input.min = String(slider.min);
    input.max = String(slider.max);
    input.step = String(slider.step);
    input.value = String(slider.value);
    input.style.cssText = "width:58px;";
    const readout = doc.createElement("span");
    readout.textContent = Number(slider.value).toFixed(2);
    readout.style.cssText = "min-width:26px;color:var(--muted-fg, #646464);";
    input.addEventListener("input", () => {
      const scheme = {
        ...DEFAULT_COLOR_SCHEME,
        ...(state.style.color_scheme || {}),
      };
      scheme[name] = Number(input.value);
      state.style = { ...state.style, color_scheme: scheme };
      readout.textContent = Number(input.value).toFixed(2);
      try {
        wasm.apply(state.id, { style: state.style });
      } catch (_error) {
        // Keep the last valid style if apply rejects the scheme.
      }
      hideTooltip(state);
      refreshLegend(state);
    });
    input.addEventListener("change", () => {
      if (state.host && typeof state.host.send === "function") {
        state.host.send("control", { control: name, value: Number(input.value) });
      }
      refreshControls(state);
    });
    wrap.appendChild(caption);
    wrap.appendChild(input);
    wrap.appendChild(readout);
    box.appendChild(wrap);
  };
  addSlider("lightness", "L", model.lightness);
  addSlider("chroma", "C", model.chroma);
  ensureColorPickerStyle(doc);
  for (const category of model.categories || []) {
    const wrap = doc.createElement("div");
    wrap.style.cssText = "display:flex;flex-direction:column;gap:3px;";
    const head = doc.createElement("div");
    head.style.cssText = "display:flex;align-items:center;gap:4px;";
    const caption = doc.createElement("span");
    caption.textContent = category.category;
    caption.title = category.category;
    caption.style.cssText = "flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;";
    head.appendChild(caption);
    let overridden = Boolean(category.overridden);
    const clear = doc.createElement("button");
    clear.type = "button";
    clear.textContent = "×";
    clear.title = "clear colour override";
    clear.style.cssText = `display:${overridden ? "inline" : "none"};font-size:11px;padding:0 2px;border:none;background:none;color:var(--muted-fg, #646464);cursor:pointer;`;
    head.appendChild(clear);
    wrap.appendChild(head);

    const seed = rgbaToOklch(category.color);
    const terms = { l: seed.l, c: seed.c, h: seed.h };
    const field = doc.createElement("div");
    field.setAttribute("data-fof-control", `category:${category.category}`);
    field.tabIndex = 0;
    field.title = category.overridden ? "pinned colour" : "auto colour";
    field.style.cssText =
      "position:relative;display:flex;align-items:center;gap:5px;padding:2px 5px;border:1px solid var(--border-color, #d8d8d8);border-radius:4px;background:var(--bg, #ffffff);cursor:pointer;min-width:0;";
    const swatch = doc.createElement("span");
    swatch.style.cssText = "display:inline-block;width:14px;height:14px;border-radius:3px;flex:0 0 auto;box-sizing:border-box;";
    const literal = doc.createElement("span");
    literal.style.cssText =
      "flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-family:var(--mono, ui-monospace, monospace);font-size:10px;";
    field.appendChild(swatch);
    field.appendChild(literal);
    wrap.appendChild(field);

    const panel = doc.createElement("div");
    panel.style.cssText =
      "display:none;flex-direction:column;gap:4px;padding:4px;box-sizing:border-box;border:1px solid var(--border-color, #d8d8d8);border-radius:4px;background:var(--bg, #ffffff);";
    wrap.appendChild(panel);

    const paint = () => {
      swatch.style.background = oklchLiteral(terms.l, terms.c, terms.h);
      literal.textContent = oklchLiteral(terms.l, terms.c, terms.h);
      literal.title = literal.textContent;
      for (const row of rows) {
        row.element.style.setProperty("--l", terms.l.toFixed(4));
        row.element.style.setProperty("--c", terms.c.toFixed(4));
        row.element.style.setProperty("--h", String(Math.round(terms.h)));
      }
    };
    const applyColor = (commit) => {
      const rgba = oklchToRgba(terms.l, terms.c, terms.h, 255);
      try {
        wasm.set_category_color(state.id, category.category, rgba);
        updateSchemeOverride(state, category.category, rgba);
      } catch (_error) {
        return;
      }
      overridden = true;
      clear.style.display = "inline";
      field.title = "pinned colour";
      hideTooltip(state);
      refreshLegend(state);
      if (commit && state.host && typeof state.host.send === "function") {
        state.host.send("control", {
          control: "category_color",
          category: category.category,
          color: rgba,
        });
      }
    };
    const rows = [];
    for (const [term, min, max, step, key] of [
      ["L", 0, 1, 0.01, "l"],
      ["C", 0, 0.4, 0.01, "c"],
      ["H", 0, 360, 1, "h"],
    ]) {
      const row = doc.createElement("div");
      row.className = "fof-color-row";
      row.dataset.term = term;
      row.style.cssText = "display:flex;align-items:center;gap:4px;";
      const label = doc.createElement("span");
      label.textContent = term;
      label.style.cssText = "width:10px;color:var(--muted-fg, #646464);font-size:10px;";
      const slider = doc.createElement("input");
      slider.type = "range";
      slider.min = String(min);
      slider.max = String(max);
      slider.step = String(step);
      slider.value = String(key === "h" ? Math.round(terms.h) : terms[key]);
      slider.setAttribute("data-fof-color-term", term);
      slider.style.cssText = "flex:1 1 auto;min-width:60px;";
      const number = doc.createElement("input");
      number.type = "number";
      number.min = String(min);
      number.max = String(max);
      number.step = String(step);
      number.value = formatOklchTerm(term, terms[key]);
      number.style.cssText =
        "width:46px;font-family:var(--mono, ui-monospace, monospace);font-size:10px;padding:0 2px;border:1px solid var(--border-color, #d8d8d8);border-radius:3px;background:var(--bg, #ffffff);color:var(--fg, #141414);";
      slider.addEventListener("input", () => {
        const value = parseFloat(slider.value);
        if (!Number.isFinite(value)) return;
        if (key === "h") terms.h = wrapHue(value);
        else terms[key] = Math.max(min, Math.min(max, value));
        number.value = formatOklchTerm(term, terms[key]);
        paint();
        applyColor(false);
      });
      slider.addEventListener("change", () => applyColor(true));
      number.addEventListener("input", () => {
        const value = parseFloat(number.value);
        if (!Number.isFinite(value)) return;
        if (key === "h") terms.h = wrapHue(value);
        else terms[key] = Math.max(min, Math.min(max, value));
        slider.value = String(value);
        paint();
        applyColor(false);
      });
      number.addEventListener("change", () => {
        number.value = formatOklchTerm(term, terms[key]);
        applyColor(true);
      });
      row.appendChild(label);
      row.appendChild(slider);
      row.appendChild(number);
      panel.appendChild(row);
      rows.push({ term, key, element: row, slider, number });
    }
    paint();

    let open = false;
    let pinned = false;
    const setOpen = (next) => {
      open = Boolean(next);
      panel.style.display = open ? "flex" : "none";
      field.setAttribute("aria-expanded", open ? "true" : "false");
    };
    setOpen(false);
    field.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      pinned = !pinned;
      setOpen(pinned);
      if (open) field.focus();
    });
    field.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        pinned = !pinned;
        setOpen(pinned);
      } else if (event.key === "Escape") {
        pinned = false;
        setOpen(false);
      }
    });
    wrap.addEventListener("pointerenter", () => {
      if (!open) setOpen(true);
    });
    wrap.addEventListener("pointerleave", () => {
      if (!pinned && !wrap.contains(doc.activeElement)) setOpen(false);
    });
    wrap.addEventListener("focusin", () => {
      if (!open) setOpen(true);
    });
    wrap.addEventListener("focusout", (event) => {
      if (!pinned && !wrap.contains(event.relatedTarget)) setOpen(false);
    });
    panel.addEventListener("click", (event) => event.stopPropagation());
    panel.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        pinned = false;
        setOpen(false);
        field.focus();
      }
    });
    clear.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      try {
        animateCanvasChange(state, () => {
          wasm.set_category_color(state.id, category.category, null);
          updateSchemeOverride(state, category.category, null);
        });
        if (state.host && typeof state.host.send === "function") {
          state.host.send("control", {
            control: "category_color",
            category: category.category,
            color: null,
          });
        }
      } catch (_error) {
        // Ignore clearing errors.
      }
      hideTooltip(state);
      refreshLegend(state);
      refreshControls(state);
    });
    box.appendChild(wrap);
  }
  const reset = doc.createElement("button");
  reset.type = "button";
  reset.textContent = "reset colours";
  reset.setAttribute("data-fof-control", "reset");
  reset.style.cssText =
    "font-size:11px;line-height:1.2;padding:1px 5px;border:1px solid var(--border-color, #d8d8d8);border-radius:3px;background:var(--bg, #ffffff);color:var(--fg, #141414);cursor:pointer;";
  reset.addEventListener("click", () => {
    const scheme = state.initialScheme ? JSON.parse(JSON.stringify(state.initialScheme)) : null;
    state.style = { ...state.style, color_scheme: scheme };
    try {
      animateCanvasChange(state, () => {
        wasm.apply(state.id, { style: state.style });
      });
      if (state.host && typeof state.host.send === "function") {
        state.host.send("control", { control: "reset", value: null });
      }
    } catch (_error) {
      // Keep the current chart if reset rejects a style.
    }
    hideTooltip(state);
    refreshLegend(state);
    refreshControls(state);
  });
  box.appendChild(reset);
  for (const entry of model.legend || []) {
    const wrap = doc.createElement("label");
    wrap.style.cssText = "display:inline-flex;align-items:center;gap:3px;";
    const input = doc.createElement("input");
    input.type = "checkbox";
    input.checked = !entry.hidden;
    input.setAttribute("data-fof-control", `legend:${entry.series}`);
    input.addEventListener("change", () => {
      try {
        animateCanvasChange(state, () => {
          wasm.toggle_series(state.id, entry.series);
        });
      } catch (_error) {
        // Ignore series toggle errors.
      }
      const hidden = !input.checked;
      if (state.host && typeof state.host.send === "function") {
        let hidden_series = [];
        try {
          const model = wasm.context_controls(state.id);
          hidden_series = (model.legend || []).filter((item) => item.hidden).map((item) => item.series);
        } catch (_error) {
          // Fall back to a partial event when controls are unavailable.
        }
        state.host.send("legend_toggle", {
          type: "legend_toggle",
          series: entry.series,
          hidden,
          hidden_series,
        });
      }
      hideTooltip(state);
      refreshLegend(state);
      refreshControls(state);
    });
    const caption = doc.createElement("span");
    caption.textContent = entry.series;
    wrap.appendChild(input);
    wrap.appendChild(caption);
    box.appendChild(wrap);
  }
  syncCanvasSize(state);
}

function handleEvent(state, event, payload) {
  if (!state) return;
  if (event === "hover") {
    if (!payload || !payload.row) {
      state.hover = null;
      hideTooltip(state);
      return;
    }
    state.hover = payload.row.id;
    try {
      const layout = wasm.tooltip(state.id, payload.row.id, payload.x, payload.y);
      if (layout) showTooltip(state, layout);
      else hideTooltip(state);
    } catch (_error) {
      hideTooltip(state);
    }
  } else if (event === "leave") {
    state.hover = null;
    hideTooltip(state);
  } else if (event === "legend_toggle") {
    hideTooltip(state);
    refreshLegend(state);
    refreshControls(state);
  } else if (event === "zoom") {
    hideTooltip(state);
  }
}

// Host event publication levels. Default "deterministic" suppresses the per-pointer-move
// hover sample stream and drag preview samples; hosts that need raw pointer telemetry can
// opt into "all" (or level 2). Level 0 disables host events altogether.
const EVENT_LEVELS = {
  off: 0,
  none: 0,
  default: 1,
  deterministic: 1,
  settled: 1,
  all: 2,
  verbose: 2,
  pointer: 2,
};

function eventLevelFrom(options) {
  const raw = options && (options.events ?? options.event_level);
  if (raw === undefined || raw === null) return 1;
  if (typeof raw === "number") return raw <= 0 ? 0 : raw >= 2 ? 2 : 1;
  const level = EVENT_LEVELS[String(raw).toLowerCase()];
  return level === undefined ? 1 : level;
}

const DEFAULT_HOVER_DEBOUNCE_MS = 100;

function hoverDebounceFrom(options) {
  const raw = options && (options.hover_debounce_ms ?? options.hoverDebounceMs);
  if (raw === undefined || raw === null) return DEFAULT_HOVER_DEBOUNCE_MS;
  const value = Number(raw);
  return Number.isFinite(value) && value >= 0 ? value : DEFAULT_HOVER_DEBOUNCE_MS;
}

// Wraps a host so internal tooltip/guide handling always sees every wasm event, while the
// external host only sees events allowed by the selected publication level. Non-active hover
// events (`hover`, `leave`, `table_hover`) settle through a trailing debounce (default 100 ms)
// and row dedupe; click/keyboard events are never delayed. Raw `all` telemetry bypasses this.
function makeEventPublisher(host, options) {
  const level = eventLevelFrom(options);
  const hoverDebounceMs = hoverDebounceFrom(options);
  const rawSend = (event, payload) => {
    if (host && typeof host.send === "function") host.send(event, payload);
  };
  let sentHoverRow = null;
  let targetHoverRow = null;
  let pendingHoverPayload = null;
  let hoverTimer = null;
  let pendingTableHover = null;
  let tableHoverTimer = null;
  const clearHoverTimer = () => {
    if (hoverTimer !== null) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
  };
  const clearTableHoverTimer = () => {
    if (tableHoverTimer !== null) {
      clearTimeout(tableHoverTimer);
      tableHoverTimer = null;
    }
  };
  const emitLeave = (previous) => {
    rawSend("leave", { type: "leave", row_id: previous });
  };
  const flushHover = () => {
    hoverTimer = null;
    const rowId = targetHoverRow;
    const payload = pendingHoverPayload;
    pendingHoverPayload = null;
    if (rowId === sentHoverRow) return;
    if (rowId === null) {
      const previous = sentHoverRow;
      sentHoverRow = null;
      if (previous !== null) emitLeave(previous);
      return;
    }
    sentHoverRow = rowId;
    rawSend("hover", payload);
  };
  const scheduleHover = (rowId, payload) => {
    if (rowId === targetHoverRow) return;
    targetHoverRow = rowId;
    pendingHoverPayload = payload;
    clearHoverTimer();
    if (hoverDebounceMs <= 0) {
      flushHover();
      return;
    }
    hoverTimer = setTimeout(flushHover, hoverDebounceMs);
  };
  const flushTableHover = () => {
    tableHoverTimer = null;
    const payload = pendingTableHover;
    pendingTableHover = null;
    if (payload === null) return;
    rawSend("table_hover", payload);
  };
  const scheduleTableHover = (payload) => {
    pendingTableHover = payload;
    clearTableHoverTimer();
    if (hoverDebounceMs <= 0) {
      flushTableHover();
      return;
    }
    tableHoverTimer = setTimeout(flushTableHover, hoverDebounceMs);
  };
  return {
    send(event, payload) {
      if (level === 0) return;
      if (level >= 2) {
        rawSend(event, payload);
        return;
      }
      if (event === "hover") {
        const rowId = payload && payload.row && payload.row.id !== undefined ? payload.row.id : null;
        scheduleHover(rowId, payload);
        return;
      }
      if (event === "leave") {
        clearHoverTimer();
        targetHoverRow = null;
        pendingHoverPayload = null;
        if (sentHoverRow === null) return;
        const previous = sentHoverRow;
        sentHoverRow = null;
        emitLeave(previous);
        return;
      }
      if (event === "table_hover") {
        scheduleTableHover(payload);
        return;
      }
      if (event === "brush_preview") return;
      rawSend(event, payload);
    },
    cancel() {
      clearHoverTimer();
      clearTableHoverTimer();
      pendingHoverPayload = null;
      pendingTableHover = null;
    },
  };
}

export async function mount(el, data, host, options) {
  await ensure();
  if (options && options.table) {
    const wrapper = el.ownerDocument.createElement("div");
    wrapper.setAttribute("data-fof-root", "");
    wrapper.setAttribute("data-fof-table-root", "");
    wrapper.style.cssText = "position:relative;width:100%;height:100%;overflow:auto;";
    const controls = el.ownerDocument.createElement("div");
    controls.style.cssText = "display:flex;gap:8px;align-items:center;margin-bottom:4px;";
    const table = el.ownerDocument.createElement("div");
    wrapper.appendChild(controls);
    wrapper.appendChild(table);
    el.appendChild(wrapper);
    const id = `table-${++tableSeq}`;
    const source = data && data.data ? data.data : data && data.spec && data.spec.data ? data.spec.data : { rows: [] };
    const state = {
      mode: "table",
      id,
      wrapper,
      table,
      controls,
      host: makeEventPublisher(host, options),
      rows: rowsFromData(source),
      selection: data && data.state && Array.isArray(data.state.selection) ? data.state.selection.slice() : [],
      shared_filter: data && data.state && data.state.shared_filter ? data.state.shared_filter : null,
      hover: data && data.state && data.state.hover ? data.state.hover : null,
      focus: data && data.state && data.state.focus ? data.state.focus : null,
      view: Object.assign(
        { columns: [], sort: [], page: 0, page_size: 20, local_filter: null },
        (options && options.view) || {},
      ),
      filterText: "",
      page_scope: Boolean(
        data && data.state && (data.state.page_scope ?? data.state.table_page_scope),
      ),
    };
    mounts.set(id, state);
    renderTable(state);
    return id;
  }
  const style = styleFrom(el, options);
  const margin = marginFrom(options);
  const root = el.ownerDocument.createElement("div");
  root.setAttribute("data-fof-root", "");
  root.style.cssText = "position:relative;width:100%;height:100%;overflow:hidden;";
  el.appendChild(root);
  const wrapper = el.ownerDocument.createElement("div");
  wrapper.setAttribute("data-fof-plot", "");
  wrapper.style.cssText = "position:relative;width:100%;height:100%;";
  root.appendChild(wrapper);
  const controlsBox = makeOverlay(
    wrapper,
    "data-fof-controls",
    "position:absolute;top:0;right:0;bottom:0;width:220px;max-width:80%;z-index:4;display:flex;flex-direction:column;gap:6px;align-items:stretch;box-sizing:border-box;padding:40px 8px 8px;overflow-y:auto;background:var(--bg, #ffffff);border-left:1px solid var(--border-color, #d8d8d8);box-shadow:-2px 0 8px rgba(0,0,0,0.08);font-size:11px;line-height:1.2;color:var(--fg, #141414);pointer-events:auto;transform:translateX(100%);transition:transform 0.18s ease;",
  );
  const settingsButton = (() => {
    const button = wrapper.ownerDocument.createElement("button");
    button.type = "button";
    button.setAttribute("data-fof-settings-toggle", "");
    button.setAttribute("aria-label", "Chart settings");
    button.setAttribute("aria-expanded", "false");
    button.title = "Settings";
    button.style.cssText =
      "position:absolute;right:8px;top:8px;z-index:5;display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;padding:0;border-radius:6px;background:var(--bg, #ffffff);color:var(--fg, #141414);border:1px solid var(--border-color, #d8d8d8);box-shadow:0 1px 4px rgba(0,0,0,0.12);cursor:pointer;line-height:1;";
    button.innerHTML =
      '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>';
    wrapper.appendChild(button);
    return button;
  })();
  const tooltip = makeOverlay(
    wrapper,
    "data-fof-tooltip",
    "position:absolute;z-index:3;display:none;pointer-events:none;box-sizing:border-box;padding:6px 8px;border-radius:6px;background:var(--bg, #ffffff);color:var(--fg, #141414);border:1px solid var(--border-color, #d8d8d8);box-shadow:0 2px 8px rgba(0,0,0,0.12);font-size:12px;line-height:1.4;white-space:nowrap;",
  );
  const guides = wrapper.ownerDocument.createElementNS("http://www.w3.org/2000/svg", "svg");
  guides.setAttribute("data-fof-guides", "");
  guides.style.cssText =
    "position:absolute;inset:0;width:100%;height:100%;z-index:1;display:none;pointer-events:none;overflow:visible;";
  wrapper.appendChild(guides);
  const legend = makeOverlay(
    wrapper,
    "data-fof-legend",
    "position:absolute;inset:0;z-index:2;pointer-events:none;",
  );
  const colorLegend = makeOverlay(
    wrapper,
    "data-fof-color-legend",
    "position:absolute;top:6px;right:42px;z-index:2;display:none;pointer-events:none;width:140px;box-sizing:border-box;font-size:10px;line-height:1.2;color:var(--fg, #141414);",
  );
  const mountWidth = wrapper.clientWidth;
  const mountHeight = wrapper.clientHeight;
  tooltip.style.display = "none";
  const idRef = { value: null };
  const publisher = makeEventPublisher(host, options);
  const forwardedHost = Object.assign({}, host || {}, {
    send(event, payload) {
      const state = idRef.value === null ? null : mounts.get(idRef.value);
      handleEvent(state, event, payload);
      publisher.send(event, payload);
    },
  });
  let id;
  try {
    id = wasm.mount(wrapper, data, forwardedHost, { style, margin });
  } catch (error) {
    root.remove();
    throw error;
  }
  idRef.value = id;
  const state = {
    id,
    wrapper,
    root,
    viewWidth: mountWidth,
    viewHeight: mountHeight,
    tooltip,
    guides,
    style,
    host: publisher,
    initialScheme: style.color_scheme ? JSON.parse(JSON.stringify(style.color_scheme)) : null,
    controls: controlsBox,
    settingsButton,
    controlsOpen: false,
    legend,
    colorLegend,
    hover: null,
    legendEnabled: !(options && options.legend === false),
    colorLegendEnabled: !(options && options.color_legend === false),
    legendOriginX: LEGEND_INSET,
    legendOriginY: 0,
    legendMaxWidth: 1,
  };
  mounts.set(id, state);
  if (settingsButton) {
    settingsButton.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      setSettingsOpen(state, !state.controlsOpen);
    });
  }
  const ownerDocument = wrapper.ownerDocument;
  const closeSettingsOutside = (event) => {
    if (!state.controlsOpen) return;
    const target = event.target;
    if (controlsBox.contains(target)) return;
    if (settingsButton && settingsButton.contains(target)) return;
    setSettingsOpen(state, false);
  };
  const closeSettingsOnFocusOut = (event) => {
    if (!state.controlsOpen) return;
    if (Date.now() < (state.ignoreFocusCloseUntil || 0)) return;
    const next = event.relatedTarget;
    if (next && (controlsBox.contains(next) || (settingsButton && settingsButton.contains(next)))) {
      return;
    }
    setTimeout(() => {
      if (!state.controlsOpen) return;
      if (Date.now() < (state.ignoreFocusCloseUntil || 0)) return;
      const active = ownerDocument.activeElement;
      if (controlsBox.contains(active)) return;
      if (settingsButton && settingsButton.contains(active)) return;
      setSettingsOpen(state, false);
    }, 0);
  };
  const closeSettingsOnKey = (event) => {
    if (event.key === "Escape" && state.controlsOpen) {
      setSettingsOpen(state, false);
      if (settingsButton && typeof settingsButton.focus === "function") settingsButton.focus();
    }
  };
  ownerDocument.addEventListener("pointerdown", closeSettingsOutside, true);
  controlsBox.addEventListener("focusout", closeSettingsOnFocusOut);
  ownerDocument.addEventListener("keydown", closeSettingsOnKey);
  state.documentListeners = () => {
    ownerDocument.removeEventListener("pointerdown", closeSettingsOutside, true);
    controlsBox.removeEventListener("focusout", closeSettingsOnFocusOut);
    ownerDocument.removeEventListener("keydown", closeSettingsOnKey);
  };
  refreshLegend(state);
  refreshControls(state);
  syncCanvasSize(state);
  if (typeof ResizeObserver !== "undefined") {
    state.resizeObserver = new ResizeObserver(() => syncCanvasSize(state));
    state.resizeObserver.observe(wrapper);
  }
  return id;
}

export function update(id, data) {
  const tableState = mounts.get(id);
  if (tableState && tableState.mode === "table") {
    const source = data && data.data ? data.data : data && data.spec && data.spec.data ? data.spec.data : { rows: [] };
    tableState.rows = rowsFromData(source);
    if (data && data.state) {
      if (Array.isArray(data.state.selection)) tableState.selection = data.state.selection.slice();
      if ("shared_filter" in data.state) tableState.shared_filter = data.state.shared_filter;
      if ("hover" in data.state) tableState.hover = data.state.hover;
      if ("focus" in data.state) tableState.focus = data.state.focus;
      if ("page_scope" in data.state) tableState.page_scope = Boolean(data.state.page_scope);
      if ("table_page_scope" in data.state) tableState.page_scope = Boolean(data.state.table_page_scope);
    }
    renderTable(tableState);
    return null;
  }
  const result = wasm.update(id, data);
  const state = mounts.get(id);
  if (state) {
    hideTooltip(state);
    refreshLegend(state);
    refreshControls(state);
  }
  return result;
}

export function apply(id, delta) {
  const tableState = mounts.get(id);
  if (tableState && tableState.mode === "table") {
    if (delta && delta.view && typeof delta.view === "object") {
      tableState.view = Object.assign({}, tableState.view, delta.view);
      if ("local_filter" in delta.view && !delta.view.local_filter) {
        tableState.filterText = "";
      }
    }
    if (delta && delta.state) {
      if (Array.isArray(delta.state.selection)) {
        tableState.selection = delta.state.selection.slice();
      }
      if ("shared_filter" in delta.state) {
        tableState.shared_filter = delta.state.shared_filter;
      }
      if ("hover" in delta.state) tableState.hover = delta.state.hover;
      if ("focus" in delta.state) tableState.focus = delta.state.focus;
      if ("page_scope" in delta.state) tableState.page_scope = Boolean(delta.state.page_scope);
      if ("table_page_scope" in delta.state) tableState.page_scope = Boolean(delta.state.table_page_scope);
    }
    if (delta && delta.data && (Array.isArray(delta.data.rows) || Array.isArray(delta.data.ids))) {
      tableState.rows = rowsFromData(delta.data);
    } else if (delta && delta.row_delta) {
      const rowDelta = delta.row_delta;
      if (Array.isArray(rowDelta.append)) tableState.rows.push(...rowDelta.append);
      if (Array.isArray(rowDelta.update)) {
        for (const row of rowDelta.update) {
          const index = tableState.rows.findIndex((existing) => existing.id === row.id);
          if (index >= 0) tableState.rows[index] = row;
          else tableState.rows.push(row);
        }
      }
      if (Array.isArray(rowDelta.remove)) {
        tableState.rows = tableState.rows.filter((row) => !rowDelta.remove.includes(row.id));
      }
    }
    renderTable(tableState);
    return null;
  }
  const state = mounts.get(id);
  let payload = delta;
  if (state && state.style && delta && ("color_scheme" in delta || delta.style)) {
    const nextStyle = { ...state.style };
    if ("color_scheme" in delta) {
      nextStyle.color_scheme = colorSchemeFrom(delta.color_scheme);
    }
    if (delta.style && typeof delta.style === "object") {
      Object.assign(nextStyle, delta.style);
    }
    state.style = nextStyle;
    payload = { ...delta, style: nextStyle };
    delete payload.color_scheme;
  }
  const result = wasm.apply(id, payload);
  if (state) {
    hideTooltip(state);
    refreshLegend(state);
    refreshControls(state);
  }
  return result;
}

export function resize(id, width, height) {
  const tableState = mounts.get(id);
  if (tableState && tableState.mode === "table") return null;
  const result = wasm.resize(id, width, height);
  const state = mounts.get(id);
  if (state) {
    state.viewWidth = width;
    state.viewHeight = height;
    hideTooltip(state);
    refreshLegend(state);
  }
  return result;
}

export function unmount(id) {
  const state = mounts.get(id);
  if (state && state.mode === "table") {
    if (state.host && typeof state.host.cancel === "function") state.host.cancel();
    state.wrapper.remove();
    mounts.delete(id);
    return null;
  }
  if (state) {
    if (state.host && typeof state.host.cancel === "function") state.host.cancel();
    if (state.resizeObserver) state.resizeObserver.disconnect();
    if (state.documentListeners) state.documentListeners();
    if (state.transitionOverlay) state.transitionOverlay.remove();
    (state.root || state.wrapper).remove();
    mounts.delete(id);
  }
  return wasm.unmount(id);
}
