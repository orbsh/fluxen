// Mesh backend of the unified 3dbrowser entry: OffscreenCanvas worker owns WebGL2, the render
// loop and GLB/JPEG decode. The main thread keeps only the canvas, input forwarding and the
// loading overlay. The entry (index.js) picks this backend for meshes and splatviewer for
// gaussian-splat formats; both export the same four contract functions.
const WORKER_URL = new URL("./render-worker.js", import.meta.url);
const registry = new Map();
let nextId = 1;

function overlay_build(el) {
  const overlay = document.createElement("div");
  overlay.className = "browser3d-loading";
  overlay.style.display = "none";
  overlay.innerHTML =
    "<style>" +
    ".browser3d-loading{position:absolute;inset:0;display:grid;place-items:center;background:rgb(127 127 127 / 6%)}" +
    ".browser3d-loading>span{width:2.2rem;height:2.2rem;border-radius:50%;border:3px solid rgb(127 127 127 / 25%);border-top-color:rgb(70 140 240 / 95%);animation:browser3d-spin .9s linear infinite}" +
    "@keyframes browser3d-spin{to{transform:rotate(1turn)}}" +
    "</style><span></span>";
  el.append(overlay);
  return overlay;
}

export async function mount(el, data, host) {
  const canvas = document.createElement("canvas");
  canvas.style.width = "100%";
  canvas.style.height = "100%";
  canvas.style.display = "block";
  canvas.style.touchAction = "none";
  el.replaceChildren(canvas);
  if (getComputedStyle(el).position === "static") el.style.position = "relative";
  const overlay = overlay_build(el);

  const dpr = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(el.clientWidth * dpr));
  const h = Math.max(1, Math.round(el.clientHeight * dpr));
  const ctx = nextId++;
  const worker = new Worker(WORKER_URL, { type: "module" });
  const view = {
    ctx,
    canvas,
    el,
    worker,
    overlay,
    pointers: new Map(),
    drag: null,
    pinch: null,
    ready: null,
  };
  const setLoading = (on) => {
    overlay.style.display = on ? "" : "none";
  };
  worker.onmessage = (event) => {
    const m = event.data || {};
    if (m.type === "mounted") {
      if (view.ready) {
        const ready = view.ready;
        view.ready = null;
        ready.resolve();
      }
    } else if (m.type === "mount-error") {
      if (view.ready) {
        const ready = view.ready;
        view.ready = null;
        ready.reject(new Error(m.error || "3dbrowser: mount failed"));
      }
    } else if (m.type === "loading") {
      setLoading(!!m.on);
    } else if (m.type === "send") {
      try {
        if (host && typeof host.send === "function") host.send(m.event, m.value);
      } catch (error) {
        console.warn("3dbrowser: host send failed:", error);
      }
    }
  };
  worker.onerror = (event) => {
    const error = new Error(event.message || "3dbrowser: worker failed");
    if (view.ready) {
      const ready = view.ready;
      view.ready = null;
      ready.reject(error);
    }
    console.warn(error.message);
  };
  registry.set(ctx, view);

  const offscreen = canvas.transferControlToOffscreen();
  await new Promise((resolve, reject) => {
    view.ready = { resolve, reject };
    worker.postMessage({ type: "mount", ctx, canvas: offscreen, data, width: w, height: h }, [
      offscreen,
    ]);
  });

  const pointers = view.pointers;
  const pinchState = () => {
    const [a, b] = [...pointers.values()].slice(0, 2);
    return {
      dist: Math.hypot(b.x - a.x, b.y - a.y),
      midX: (a.x + b.x) / 2,
      midY: (a.y + b.y) / 2,
    };
  };
  canvas.addEventListener("pointerdown", (ev) => {
    canvas.setPointerCapture(ev.pointerId);
    pointers.set(ev.pointerId, { x: ev.clientX, y: ev.clientY, pan: ev.button === 2 });
    if (pointers.size === 1) {
      view.drag = { x: ev.clientX, y: ev.clientY, pan: ev.button === 2 };
      view.pinch = null;
    } else {
      view.drag = null;
      view.pinch = pinchState();
    }
  });
  canvas.addEventListener("pointermove", (ev) => {
    const p = pointers.get(ev.pointerId);
    if (!p) return;
    p.x = ev.clientX;
    p.y = ev.clientY;
    if (pointers.size >= 2) {
      const now = pinchState();
      if (view.pinch) {
        worker.postMessage({
          type: "pan",
          ctx,
          dx: now.midX - view.pinch.midX,
          dy: now.midY - view.pinch.midY,
        });
        worker.postMessage({ type: "wheel", ctx, delta: (now.dist - view.pinch.dist) * 0.01 });
      }
      view.pinch = now;
      return;
    }
    if (!view.drag) return;
    const dx = ev.clientX - view.drag.x;
    const dy = ev.clientY - view.drag.y;
    const pan = view.drag.pan || (ev.buttons & 2) !== 0;
    worker.postMessage({ type: pan ? "pan" : "drag", ctx, dx, dy });
    view.drag = { x: ev.clientX, y: ev.clientY, pan: view.drag.pan };
  });
  const endDrag = (ev) => {
    pointers.delete(ev.pointerId);
    if (pointers.size < 2) view.pinch = null;
    if (pointers.size === 0) {
      view.drag = null;
    } else if (pointers.size === 1) {
      const [p] = pointers.values();
      view.drag = { x: p.x, y: p.y, pan: p.pan };
    }
  };
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);
  canvas.addEventListener("contextmenu", (ev) => ev.preventDefault());
  canvas.addEventListener("dblclick", () => {
    if (host && typeof host.send === "function") host.send("pick", {});
  });
  canvas.addEventListener(
    "wheel",
    (ev) => {
      ev.preventDefault();
      worker.postMessage({ type: "wheel", ctx, delta: -ev.deltaY * 0.01 });
    },
    { passive: false },
  );
  return ctx;
}

export function update(ctx, data) {
  const view = registry.get(ctx);
  if (view) view.worker.postMessage({ type: "update", ctx, data });
}

export function resize(ctx, w, h) {
  const view = registry.get(ctx);
  if (!view) return;
  const dpr = window.devicePixelRatio || 1;
  view.worker.postMessage({
    type: "resize",
    ctx,
    width: Math.max(1, Math.round(w * dpr)),
    height: Math.max(1, Math.round(h * dpr)),
  });
}

export function unmount(ctx) {
  const view = registry.get(ctx);
  if (!view) return;
  view.worker.terminate();
  registry.delete(ctx);
  view.el.replaceChildren();
}
