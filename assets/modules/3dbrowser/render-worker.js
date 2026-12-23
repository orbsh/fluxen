// Rendering half of 3dbrowser: owns the OffscreenCanvas WebGL2 context, the render loop and
// GLB decode/upload. Keeping all of that in this worker means loading a model never blocks the
// page's main thread; terminating the worker (index.js unmount) is the cancellation path.
import init, * as wasm from "./browser3d.js";

let ready = null;
function ensure() {
  if (!ready) ready = init();
  return ready;
}

const views = new Map();

function startJob(view, id, url) {
  view.busy = true;
  postMessage({ type: "loading", on: true });
  fetch(url)
    .then((response) => {
      if (!response.ok) throw new Error(`${response.status} ${response.statusText}`);
      return response.arrayBuffer();
    })
    .then((buffer) => {
      if (view.dead) return;
      try {
        wasm.load_model(view.ctx, id, url, new Uint8Array(buffer));
      } catch (error) {
        console.warn("3dbrowser: decode failed:", error && (error.message || error));
        try {
          wasm.fail_job(view.ctx, id);
        } catch (_) {}
      }
    })
    .catch((error) => {
      console.warn("3dbrowser: decode failed:", error);
      try {
        wasm.fail_job(view.ctx, id);
      } catch (_) {}
    })
    .finally(() => {
      view.busy = false;
      postMessage({ type: "loading", on: false });
    });
}

function schedule(view) {
  const tick = () => {
    if (view.dead) return;
    try {
      wasm.frame(view.ctx);
      if (!view.busy) {
        const job = wasm.take_job(view.ctx);
        if (job) startJob(view, job[0], job[1]);
      }
    } catch (error) {
      console.warn(
        "3dbrowser frame stopped:",
        error && (error.message || error.toString()),
        error && error.stack,
      );
      return;
    }
    view.timer = setTimeout(tick, 16);
  };
  view.timer = setTimeout(tick, 16);
}

self.onmessage = async (event) => {
  const m = event.data || {};
  try {
    if (m.type === "mount") {
      await ensure();
      const canvas = m.canvas;
      canvas.width = m.width;
      canvas.height = m.height;
      const view = {
        ctx: wasm.mount(canvas, m.data ?? {}, {}),
        canvas,
        dead: false,
        busy: false,
        timer: 0,
      };
      views.set(m.ctx, view);
      postMessage({ type: "mounted", ctx: m.ctx });
      schedule(view);
      return;
    }
    const view = views.get(m.ctx);
    if (!view) return;
    if (m.type === "update") wasm.update(view.ctx, m.data);
    else if (m.type === "resize") {
      view.canvas.width = m.width;
      view.canvas.height = m.height;
      wasm.resize(view.ctx, m.width, m.height);
    } else if (m.type === "drag") wasm.push_drag(view.ctx, m.dx, m.dy);
    else if (m.type === "pan") wasm.push_pan(view.ctx, m.dx, m.dy);
    else if (m.type === "wheel") wasm.push_wheel(view.ctx, m.delta);
  } catch (error) {
    if (m.type === "mount") {
      postMessage({ type: "mount-error", ctx: m.ctx, error: error && (error.message || String(error)) });
    } else {
      console.warn("3dbrowser worker:", error);
    }
  }
};
