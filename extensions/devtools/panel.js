// DevTools panel: lists the tab's captured WebSocket frames and decodes each one in wasm.
// Binary frames go through fluxen's own Rust decoder (acc_decoder.wasm); text frames are shown
// as JSON when they parse, as text otherwise.
import { AUTO, createDecoder } from "./decoder.js";

// The acc wire version byte (acc VERSION, the pinned acc crate): every framed binary message starts with it.
const ACC_VERSION = 10;

// Follow DevTools' appearance (chrome.devtools.panels.themeName is "default" or "dark").
// Plain-tab smoke tests fall back to the OS preference.
function applyTheme() {
  let name = null;
  try {
    name = chrome.devtools && chrome.devtools.panels && chrome.devtools.panels.themeName;
  } catch (e) {}
  const dark =
    name === "dark" ||
    (!name && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
  const theme = dark ? "dark" : "light";
  const root = document.documentElement;
  if (root.dataset.theme !== theme) root.dataset.theme = theme;
}
applyTheme();
setInterval(applyTheme, 800);
if (window.matchMedia) {
  try {
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  } catch (e) {}
}

const statusEl = document.getElementById("status");
const dirEl = document.getElementById("dir");
const urlEl = document.getElementById("urlFilter");
const clearEl = document.getElementById("clear");
const listEl = document.getElementById("list");
const detailEl = document.getElementById("detail");

/** @type {Array<any>} */
let frames = [];
let selectedSeq = 0;
let seq = 0;
let decoder = null;
let nextSeq = 0;

async function initDecoder() {
  try {
    decoder = await createDecoder(chrome.runtime.getURL("acc_decoder.wasm"));
    statusEl.textContent = "decoder ready (wasm)";
    statusEl.className = "status ok";
    for (const f of frames) delete f.__decoded;
    renderList();
    renderDetail();
  } catch (e) {
    statusEl.textContent = `decoder failed: ${e}`;
    statusEl.className = "status err";
  }
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function hexPreview(bytes, max = 256) {
  const slice = bytes.slice(0, max);
  const hex = [...slice].map((b) => b.toString(16).padStart(2, "0")).join(" ");
  return slice.length < bytes.length ? `${hex} … (${bytes.length} bytes)` : hex;
}

function decodeOne(f) {
  if (f.__decoded) return f.__decoded;
  if (f.kind !== "frame") return null;
  if (f.truncated) {
    f.__decoded = { ok: false, error: `frame truncated at ${f.len} bytes` };
    return f.__decoded;
  }
  if (f.transport === "text") {
    try {
      const v = JSON.parse(f.text);
      f.__decoded = { ok: true, value: v, codec: "json" };
    } catch (e) {
      f.__decoded = { ok: false, error: "text frame is not JSON", raw: f.text };
    }
    return f.__decoded;
  }
  const bytes = Uint8Array.from(f.bytes || []);
  if (bytes.length === 0) {
    f.__decoded = { ok: false, error: "empty frame" };
    return f.__decoded;
  }
  if (bytes[0] !== ACC_VERSION) {
    f.__decoded = {
      ok: false,
      error: `not an acc frame (first byte 0x${bytes[0].toString(16).padStart(2, "0")}, expected 0x${ACC_VERSION.toString(16).padStart(2, "0")})`,
    };
    return f.__decoded;
  }
  if (!decoder) {
    // Not cached: once the wasm is ready the frame is decoded on the next render.
    return { ok: false, error: "decoder is still loading", pending: true };
  }
  const r = decoder.decode(bytes, AUTO);
  f.__decoded = r.ok ? { ok: true, value: r.value, codec: "acc" } : { ok: false, error: r.error };
  return f.__decoded;
}

function summarize(f, d) {
  if (!d) return f.kind;
  if (!d.ok) return d.error;
  const v = d.value;
  // Action lists carry no list-row summary: nearly all frames are one action, and the
  // detail tree already shows the full action list (the panel's left pane stays quiet).
  if (Array.isArray(v)) return "";
  if (v && typeof v === "object") {
    // Outflow: direction is the coloured ↑/↓ arrow; keep just the dest name as its own column.
    if (typeof v.dest === "string") return v.dest;
    return Object.keys(v).slice(0, 5).join(", ");
  }
  return String(v);
}

function visible(f) {
  if (dirEl.value !== "all" && f.dir !== dirEl.value) return false;
  const q = urlEl.value.trim().toLowerCase();
  if (q && !(f.url || "").toLowerCase().includes(q)) return false;
  return true;
}

function timeText(t) {
  if (!t) return "";
  const d = new Date(t);
  const pad = (n, w = 2) => String(n).padStart(w, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}.${pad(d.getMilliseconds(), 3)}`;
}

function frameBadge(f, d) {
  if (f.kind === "open") return { text: "ws open", cls: "" };
  if (f.kind === "close") return { text: "ws close", cls: "" };
  const prefix = f.channel === "http" ? `${f.method || "HTTP"} ` : "";
  if (d && d.ok) return { text: prefix + d.codec, cls: d.codec };
  if (f.transport === "binary") {
    const first = f.bytes && f.bytes[0];
    return {
      text:
        prefix +
        (first === ACC_VERSION
          ? "acc?"
          : `bin 0x${first === undefined ? "??" : first.toString(16).padStart(2, "0")}`),
      cls: first === ACC_VERSION ? "" : "err",
    };
  }
  return { text: prefix + "text", cls: "" };
}

function renderList() {
  listEl.textContent = "";
  const shown = frames.filter(visible);
  if (shown.length === 0) {
    listEl.appendChild(el("p", "empty", "No matching frames."));
    return;
  }
  for (const f of shown) {
    const d = decodeOne(f);
    const b = frameBadge(f, d);
    const row = el("div", "row" + (f.seq === selectedSeq ? " sel" : ""));
    row.title = [f.url, summarize(f, d)].filter(Boolean).join(" · ");
    row.appendChild(el("span", "time", timeText(f.time)));
    row.appendChild(el("span", "dir " + (f.dir || ""), f.dir === "in" ? "↓" : f.dir === "out" ? "↑" : "·"));
    // Order: time · arrow · dest/summary (right after the arrow) · method+codec · bytes at the end.
    row.appendChild(el("span", "main", summarize(f, d)));
    row.appendChild(el("span", "badge " + b.cls, b.text));
    row.appendChild(el("span", "size", typeof f.len === "number" ? `${f.len}B` : ""));
    row.addEventListener("click", () => selectFrame(f.seq));
    listEl.appendChild(row);
  }
}

function jsonTree(value, depth = 0) {
  if (value === null) return el("span", "json null", "null");
  if (typeof value === "string") return el("span", "json str", JSON.stringify(value));
  if (typeof value === "number" || typeof value === "boolean")
    return el("span", "json prim", String(value));
  const isArr = Array.isArray(value);
  const entries = isArr ? value.map((v, i) => [String(i), v]) : Object.entries(value);
  if (entries.length === 0) return el("span", "json prim", isArr ? "[]" : "{}");
  const wrap = el("span", "json");
  const details = document.createElement("details");
  details.open = depth < 2;
  const summary = document.createElement("summary");
  summary.appendChild(el("span", "key", isArr ? `array[${entries.length}]` : `{${entries.length}}`));
  details.appendChild(summary);
  const body = el("div", "json-body");
  for (const [k, v] of entries) {
    const row = el("div", "json-row");
    if (!isArr) row.appendChild(el("span", "k", `${JSON.stringify(k)}: `));
    row.appendChild(jsonTree(v, depth + 1));
    body.appendChild(row);
  }
  details.appendChild(body);
  wrap.appendChild(details);
  return wrap;
}

function renderDetail() {
  const f = frames.find((x) => x.seq === selectedSeq);
  if (!f) {
    detailEl.textContent = "";
    detailEl.appendChild(
      el(
        "p",
        "empty",
        "Open a page that uses the fluxen acc wire (or ?codec=json) and frames will appear here.",
      ),
    );
    return;
  }
  detailEl.textContent = "";
  const head = el("div", "detail-head");
  const dirText = f.dir === "in" ? "↓ received" : f.dir === "out" ? "↑ sent" : f.kind;
  const via =
    f.channel === "http"
      ? `http ${f.method || ""}${typeof f.status === "number" ? ` ${f.status}` : ""}`.trim()
      : f.kind === "frame"
        ? "ws"
        : "ws " + f.kind;
  const parts = [
    ["via", via],
    ["dir", dirText],
    ["bytes", typeof f.len === "number" ? String(f.len) : "-"],
    ["time", timeText(f.time)],
    ["url", f.url || "-"],
  ];
  if (f.entry) parts.push(["from", f.entry]);
  if (f.redirected) parts.push(["redirected", "yes"]);
  for (const [k, v] of parts) {
    const b = el("b", "", `${k}: `);
    head.appendChild(b);
    head.appendChild(document.createTextNode(v + "  "));
  }
  detailEl.appendChild(head);

  if (f.kind !== "frame") {
    detailEl.appendChild(el("p", "empty", f.kind === "open" ? "WebSocket opened." : "WebSocket closed."));
    return;
  }
  const d = decodeOne(f);
  if (d && d.ok) {
    const bar = el("div", "toolbar");
    bar.appendChild(el("span", "status ok", `decoded as ${d.codec} (${f.dir === "out" ? "uplink Outflow" : "downlink action list"} — auto by root shape)`));
    const copy = el("button", "", "copy JSON");
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(JSON.stringify(d.value, null, 2));
        copy.textContent = "copied";
        setTimeout(() => (copy.textContent = "copy JSON"), 900);
      } catch (e) {
        copy.textContent = "copy failed";
      }
    });
    bar.appendChild(copy);
    detailEl.appendChild(bar);
    detailEl.appendChild(jsonTree(d.value, 0));
  } else {
    detailEl.appendChild(el("div", "errbox", d ? d.error : "no decode"));
    if (f.transport === "text") {
      detailEl.appendChild(el("pre", "raw", f.text));
    } else if (f.bytes) {
      const det = document.createElement("details");
      det.open = true;
      const s = document.createElement("summary");
      s.textContent = "raw bytes";
      det.appendChild(s);
      det.appendChild(el("div", "raw", hexPreview(Uint8Array.from(f.bytes))));
      detailEl.appendChild(det);
    }
  }
}

function selectFrame(s) {
  selectedSeq = s;
  renderList();
  renderDetail();
}

function addFrame(msg) {
  if (!msg || !msg.kind) return;
  msg.seq = nextSeq++;
  if (msg.kind === "frame" && msg.url === undefined) {
    const other = [...frames].reverse().find((f) => f.id === msg.id && f.url);
    if (other) msg.url = other.url;
  }
  if (msg.kind === "frame") seq += 1;
  frames.push(msg);
  if (frames.length > 400) frames.splice(0, frames.length - 400);
  if (!selectedSeq || !frames.some((f) => f.seq === selectedSeq)) selectedSeq = 0;
  renderList();
  if (selectedSeq === 0) {
    // Follow the live stream until the user clicks a frame.
    selectedSeq = msg.kind === "frame" ? msg.seq : 0;
    renderDetail();
  }
}

const port = chrome.runtime.connect({ name: "panel" });
port.onMessage.addListener((msg) => {
  if (!msg) return;
  if (msg.type === "snapshot" && Array.isArray(msg.frames)) {
    frames = [];
    nextSeq = 0;
    for (const f of msg.frames) addFrame(f);
  } else if (msg.type === "frame") {
    addFrame(msg.frame);
  }
});
let inspectedTabId = chrome.devtools && chrome.devtools.inspectedWindow
  ? chrome.devtools.inspectedWindow.tabId
  : null;
if (typeof inspectedTabId !== "number") {
  // Opened as a plain extension tab (smoke test): ?tab=<chrome tab id> feeds it the same buffer.
  const q = new URLSearchParams(location.search).get("tab");
  if (q && /^\d+$/.test(q)) inspectedTabId = Number(q);
}
if (typeof inspectedTabId === "number") {
  port.postMessage({ type: "hello", tabId: inspectedTabId });
}

dirEl.addEventListener("change", () => {
  renderList();
  renderDetail();
});
urlEl.addEventListener("input", renderList);
clearEl.addEventListener("click", () => {
  frames = [];
  selectedSeq = 0;
  port.postMessage({ type: "clear" });
  renderList();
  renderDetail();
});

initDecoder();
renderDetail();
