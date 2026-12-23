// Unified 3D browser entry (ADR 0007 contract). One URL accepts both mesh models and Gaussian
// splats, picks the backend from the asset URL, and exposes the same four functions:
//   mount(el, data, host) -> Promise<ctx> / update(ctx, data) / resize(ctx, w, h) / unmount(ctx)
// Meshes run in the OffscreenCanvas worker backend (mesh.js + render-worker.js); splat scenes
// delegate to the existing three.js/GaussianSplats3D backend (splatviewer/index.js). They are
// never rendered in one WebGL context — the entry switches backend when the payload changes kind.
import * as mesh from "./mesh.js";

const SPLAT_URL = new URL("../splatviewer/index.js", import.meta.url);
const SPLAT_RE = /\.(ksplat|splat|ply|sog)(?:$|[?#])/i;
let splatMod = null;
const views = new Map();
let nextId = 1;

function loadSplat() {
  if (!splatMod) splatMod = import(SPLAT_URL.href);
  return splatMod;
}

function assetUrls(data) {
  const assets = data && typeof data === "object" ? data.assets : null;
  if (!assets || typeof assets !== "object") return [];
  return Object.values(assets).filter((v) => typeof v === "string");
}

// Splat formats are binary/extension declared; every other asset URL goes to the mesh backend.
function detectKind(data) {
  const urls = assetUrls(data);
  return urls.some((u) => SPLAT_RE.test(u)) ? "splat" : "mesh";
}

function backendFor(kind) {
  return kind === "splat" ? loadSplat() : Promise.resolve(mesh);
}

async function startBackend(entry, data) {
  const serial = ++entry.serial;
  const mod = await backendFor(entry.kind);
  if (serial !== entry.serial) return;
  const inner = await mod.mount(entry.el, data, entry.host);
  if (serial !== entry.serial) {
    try {
      mod.unmount(inner);
    } catch (_) {}
    return;
  }
  entry.backend = mod;
  entry.inner = inner;
  if (entry.rev !== entry.mountedRev) {
    try {
      entry.backend.update(entry.inner, entry.pending);
    } catch (error) {
      console.warn("3dbrowser: pending update failed:", error);
    }
  }
}

export async function mount(el, data, host) {
  const id = nextId++;
  const entry = {
    id,
    el,
    host,
    kind: detectKind(data),
    backend: null,
    inner: null,
    serial: 0,
    rev: 0,
    mountedRev: 0,
    pending: data,
  };
  views.set(id, entry);
  try {
    entry.mountedRev = entry.rev;
    await startBackend(entry, data);
  } catch (error) {
    views.delete(id);
    throw error;
  }
  return id;
}

function switchBackend(entry, kind, data) {
  const oldMod = entry.backend;
  const oldInner = entry.inner;
  entry.kind = kind;
  entry.backend = null;
  entry.inner = null;
  entry.serial++;
  if (oldMod && oldInner != null) {
    try {
      oldMod.unmount(oldInner);
    } catch (error) {
      console.warn("3dbrowser: backend unmount failed:", error);
    }
  }
  const serial = entry.serial;
  const rev = entry.rev;
  (async () => {
    try {
      const mod = await backendFor(entry.kind);
      if (serial !== entry.serial) return;
      const inner = await mod.mount(entry.el, data, entry.host);
      if (serial !== entry.serial) {
        try {
          mod.unmount(inner);
        } catch (_) {}
        return;
      }
      entry.backend = mod;
      entry.inner = inner;
      if (entry.rev !== rev) {
        try {
          entry.backend.update(entry.inner, entry.pending);
        } catch (error) {
          console.warn("3dbrowser: pending update failed:", error);
        }
      }
    } catch (error) {
      console.warn("3dbrowser: backend switch failed:", error);
    }
  })();
}

export function update(ctx, data) {
  const entry = views.get(ctx);
  if (!entry) return;
  entry.rev++;
  entry.pending = data;
  const kind = detectKind(data);
  if (kind !== entry.kind) {
    switchBackend(entry, kind, data);
    return;
  }
  if (entry.backend && entry.inner != null) {
    try {
      entry.backend.update(entry.inner, data);
    } catch (error) {
      console.warn("3dbrowser: update failed:", error);
    }
  }
}

export function resize(ctx, w, h) {
  const entry = views.get(ctx);
  if (!entry || !entry.backend || entry.inner == null) return;
  try {
    entry.backend.resize(entry.inner, w, h);
  } catch (error) {
    console.warn("3dbrowser: resize failed:", error);
  }
}

export function unmount(ctx) {
  const entry = views.get(ctx);
  if (!entry) return;
  entry.serial++;
  const mod = entry.backend;
  const inner = entry.inner;
  entry.backend = null;
  entry.inner = null;
  views.delete(ctx);
  if (mod && inner != null) {
    try {
      mod.unmount(inner);
    } catch (error) {
      console.warn("3dbrowser: unmount failed:", error);
    }
  }
  entry.el.replaceChildren();
}
