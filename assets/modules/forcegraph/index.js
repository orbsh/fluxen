// forcegraph 的 Addon 入口。图形逻辑全部在 Rust/wasm 里；本文件只负责按需
// 实例化 wasm，并把 Addon 契约转发进去：
//   mount(el, data, host, options) -> ctx
//   update(ctx, data) / apply(ctx, delta) / resize(ctx, w, h) / unmount(ctx)
// data 与 delta 是宿主编码的 acc 值层字节（ADR 0080）；事件经 host.send(event, bytes) 上行。
// 部署：同目录放 forcegraph_module.js + forcegraph_module_bg.wasm（构建配方见 Cargo.toml）。
import init, * as wasm from "./forcegraph_module.js";

let runtime = null;

async function ensure() {
  if (!runtime) runtime = init();
  await runtime;
}

export async function mount(el, data, host, options) {
  await ensure();
  return wasm.mount(el, data, host, options);
}

// 完整替换只用于没有 updates 的模块兼容；有 updates 时宿主只调用 apply。
export function update(id, data) {
  wasm.update(id, data);
}

// 增量行：每行是 CBOR 编码的 Snapshot 片段，wasm 侧合并到累积快照后重绘。
export function apply(id, delta) {
  wasm.apply(id, delta);
}

// 宿主尺寸变化。图形自己的 canvas ResizeObserver 仍在 wasm 内；这里不重复监听。
export function resize(_id, _w, _h) {}

export function unmount(id) {
  wasm.unmount(id);
}