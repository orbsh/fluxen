// 3dbrowser 的 CDN 入口 —— ADR 0007 模块契约的实现包装。
// 宿主（ui_leptos Addon 组件）只 import 本文件，调用
//   mount(el, data, host) -> Promise<ctx> / update(ctx, data) / resize(ctx, w, h) / unmount(ctx)
// 渲染循环与输入事件归本模块（“模块自持事件循环”），wasm 字节码由
// wasm-bindgen glue（./browser3d.js，同目录）内部加载。
import init, * as wasm from "./browser3d.js";

// A worker per mounted viewer. Terminating it is the cancellation path: a page switch unmounts
// the Addon, and the worker's synchronous GLB/JPEG decode dies with it instead of blocking main.
const WORKER_URL = new URL("./decode-worker.js", import.meta.url);

function cancelDecode(view) {
  view.serial += 1;
  if (view.worker) {
    view.worker.terminate();
    view.worker = null;
  }
}

function startDecode(view, id, url) {
  cancelDecode(view);
  const serial = view.serial;
  let worker;
  try {
    worker = new Worker(WORKER_URL, { type: "module" });
  } catch (error) {
    console.warn("3dbrowser: decode worker unavailable:", error);
    wasm.fail_job(view.ctx, id);
    return;
  }
  view.worker = worker;
  const settle = () => {
    if (view.worker === worker) view.worker = null;
    worker.terminate();
  };
  worker.onmessage = (event) => {
    if (serial !== view.serial || registry.get(view.ctx) !== view) return;
    const result = event.data || {};
    if (result.ok) {
      try {
        wasm.land_model(view.ctx, id, new Uint8Array(result.bytes));
      } catch (error) {
        console.warn("3dbrowser: land model failed:", error);
        wasm.fail_job(view.ctx, id);
      }
    } else {
      console.warn("3dbrowser: decode failed:", result.error, url);
      wasm.fail_job(view.ctx, id);
    }
    settle();
  };
  worker.onerror = (event) => {
    console.warn("3dbrowser: decode worker error:", event.message || event);
    if (serial === view.serial) wasm.fail_job(view.ctx, id);
    settle();
  };
  worker.postMessage({ serial, url: new URL(url, document.baseURI).href });
}

// wasm 到首次 mount() 才下载/实例化：模块顶层的 init() 会让"本文件被 import"
// 直接等于"拉 wasm 字节"，与"用到才加载"相悖（2026-10-14）。宿主已把 import
// 推迟到载荷非空，这里再收一道。重复调用共享同一 Promise。
let runtime = null;

async function ensure() {
  if (!runtime) runtime = init();
  await runtime;
}

export async function mount(el, data, host) {
  await ensure();
  const canvas = document.createElement("canvas");
  canvas.style.width = "100%";
  canvas.style.height = "100%";
  canvas.style.display = "block";
  canvas.style.touchAction = "none";
  el.replaceChildren(canvas);

  let dpr = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.round(el.clientWidth * dpr));
  const h = Math.max(1, Math.round(el.clientHeight * dpr));
  canvas.width = w;
  canvas.height = h;

  const ctx = wasm.mount(canvas, data, host);

  // rAF 循环归模块；宿主只负责 update/resize/unmount
  const view = { ctx, canvas, el, raf: 0, drag: null, worker: null, serial: 0 };
  const loop = () => {
    try {
      wasm.frame(view.ctx);
      const job = wasm.take_job(view.ctx);
      if (job) startDecode(view, job[0], job[1]);
    } catch (e) {
      // wasm panic 在 JS 侧只有裸 `unreachable`，消息与栈必须一起打出来
      console.warn("3dbrowser frame stopped:", e && (e.message || e.toString()), e && e.stack);
      return;
    }
    view.raf = requestAnimationFrame(loop);
  };
  view.raf = requestAnimationFrame(loop);

  // Touch and mouse share one pointer map (ADR 0078): one pointer orbits (mouse left / finger),
  // two fingers pan and pinch-zoom; mouse right-button still pans. Canvas has touch-action: none,
  // so the browser never steals a gesture as a page scroll.
  const pointers = new Map();
  let pinch = null;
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
      pinch = null;
    } else {
      view.drag = null;
      pinch = pinchState();
    }
  });
  canvas.addEventListener("pointermove", (ev) => {
    const p = pointers.get(ev.pointerId);
    if (!p) return;
    p.x = ev.clientX;
    p.y = ev.clientY;
    if (pointers.size >= 2) {
      const now = pinchState();
      if (pinch) {
        // Two-finger drag pans the target; spreading the fingers zooms in (same sign as the wheel).
        wasm.push_pan(view.ctx, now.midX - pinch.midX, now.midY - pinch.midY);
        wasm.push_wheel(view.ctx, (now.dist - pinch.dist) * 0.01);
      }
      pinch = now;
      return;
    }
    if (!view.drag) return;
    const dx = ev.clientX - view.drag.x;
    const dy = ev.clientY - view.drag.y;
    // 平移判定不只看 pointerdown 那一下的 button：pointermove 的 buttons
    // 是按位掩码（bit1=左、bit2=右），右键按住期间恒为 2 —— 更贴近真实输入
    const pan = view.drag.pan || (ev.buttons & 2) !== 0;
    if (pan) wasm.push_pan(view.ctx, dx, dy);
    else wasm.push_drag(view.ctx, dx, dy);
    view.drag = { x: ev.clientX, y: ev.clientY, pan: view.drag.pan };
  });
  const endDrag = (ev) => {
    pointers.delete(ev.pointerId);
    if (pointers.size < 2) pinch = null;
    if (pointers.size === 0) {
      view.drag = null;
    } else if (pointers.size === 1) {
      const [p] = pointers.values();
      view.drag = { x: p.x, y: p.y, pan: p.pan };
    }
  };
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);
  // 右键不弹系统菜单，否则平移拖拽会被上下文菜单打断
  canvas.addEventListener("contextmenu", (ev) => ev.preventDefault());
  // 上行走 host 通道（ADR 0007 留口的最小验证）：payload 是 acc 值层字节（ADR 0080），
  // [0x09, 0x00] = acc 值层空 map；宿主 acc::decode_value_bytes 解成 `{}` 后交 ctx.send 上行。
  canvas.addEventListener("dblclick", () => {
    host.send("pick", new Uint8Array([0x09, 0x00])); // acc 值层空 map
  });
  canvas.addEventListener(
    "wheel",
    (ev) => {
      ev.preventDefault();
      wasm.push_wheel(view.ctx, -ev.deltaY * 0.01);
    },
    { passive: false },
  );

  // unmount 走 ctx id：JS 侧句柄表把 id 映射到 view（同一 id 可被 wasm 复用）
  registry.set(ctx, view);
  return ctx;
}

export function update(ctx, data) {
  wasm.update(ctx, data);
}

export function resize(ctx, w, h) {
  const view = registry.get(ctx);
  if (!view) return;
  const dpr = window.devicePixelRatio || 1;
  view.canvas.width = Math.max(1, Math.round(w * dpr));
  view.canvas.height = Math.max(1, Math.round(h * dpr));
  wasm.resize(ctx, view.canvas.width, view.canvas.height);
}

export function unmount(ctx) {
  const view = registry.get(ctx);
  if (!view) return;
  cancelAnimationFrame(view.raf);
  cancelDecode(view);
  registry.delete(ctx);
  wasm.unmount(ctx);
  view.el.replaceChildren();
}

const registry = new Map();
