# ADR 0081：Addon 边界传 JS 值，不传线上字节

状态：已接受（2026-12-19）。修改 ADR 0059 的 payload/上行表示；ADR 0007 已由 0059 取代。

## 背景

ADR 0080 把通用值层从 CBOR 换成 `acc` 后，addon 宿主用 `acc::encode_value_bytes` 编码载荷、把 `Uint8Array` 交给模块；每个 JS 模块自带一份 `acc.js`（`assets/modules/{g2chart,diagram,editor,splatviewer}/acc.js`），两个 Rust/wasm 模块（`forcegraph`、`3dbrowser`）用 `acc` crate（现从独立仓库钉版本）解码。上行同样：模块要先 `acc` 编码 `{code, lang}` 或 `{}`，再调 `host.send(event, bytes)`。

这等于在每个模块里再实现一遍线上格式——正是用户在 Python 编码器和 DevTools 解码器上否决过的漂移风险，也违反 ADR 0080「复用 Rust 编码器」那条规则。四份相同的 JS 副本会各自腐烂，每个模块作者还得懂值层标签才能读一个 chart spec。

## 决策

- **addon 边界传普通 JS 值，不传线上字节。** `crates/ui_core/src/components/addon.rs` 用 JSON 文本把槽里的 `serde_json::Value` 转一次（`serde_json::to_string` → `js_sys::JSON::parse`），用于 `mount` 的初始 `data` 和每行 `apply` delta；上行回调 `host.send(event, value)` 用 `JSON.stringify` → `serde_json::from_str` 转回。`options` 本来就以 JS 对象传（ADR 0017），不变。
- **模块契约签名**：`mount(el, data, host, options)`、`update(ctx, data)`、`apply(ctx, delta)` 收到 JS 值（对象、数组、字符串、数字、布尔或 null）；`host.send(event, value)` 发 JS 值。模块不 import 也不实现 `acc`；四份 `acc.js` 删除（Dockerfile 也不再拷贝）。
- **内部组件拿到对象/类型化结构。** JS 模块把解好的对象直接交给内部库（G2、Mermaid、Monaco、GaussianSplats3D）。两个 Rust wasm 模块在 Rust 侧 stringify JS 值（`js_sys::JSON::stringify` → `serde_json::from_str`），上行同样 `serde_json::to_string` → `js_sys::JSON::parse`，送入原来的 `Spec` / `Snapshot` 类型；`ui_core` 和两个 wasm 模块 crate 去掉 `acc` 依赖。
- **线上不变。** 帧、槽载荷与 `Outflow` 仍是 `acc`（ADR 0080）；只改了页面内 wasm↔JS 这条边界。通用值层仍服务于线上载荷。

## 后果

- 每次跨越边界多一次 JSON 往返（mount + 每行 delta，以及每次 `host.send`）。载荷是小的 chart spec / 图 delta，代价有界，替代了同一条路上完整的 acc 编解码。整数字段经 JSON 文本仍是整数，`weight: 5` 进 `f32` 的行为与本地 JSON 路径一致。
- 模块保持独立（没有跨模块类型），但不再拥有编解码器：格式只有一份实现（`acc`，不再在 fluxen 内重复），浏览器侧需要解码时只有一份 wasm 解码器。
- 两个 Rust wasm 模块的契约导出名不变（`mount/update/apply/...`），但数据参数从 `&[u8]` 改成 `JsValue`；glue 用 wasm-bindgen 0.2.129 重新生成。
- ADR 0059 的上行句子（「`host.send(event, bytes)`；宿主解码 CBOR」）被取代：现在是 `host.send(event, value)`，宿主里没有 codec。

## 验证（2026-12-19）

- `cargo test --workspace` 全绿；`trunk build` 成功；wasm 模块（3dbrowser、forcegraph）重新构建并刷新部署副本。
- 浏览器 e2e（`stage serve` :3002，Chromium 159）：`00.main`、`00.radar`、`08.diagram`、`08.g2chart.series`、`18.editor`、`21.forcegraph.addon`、`13.canvas.3dbrowser`、`16.canvas.splat` 在新边界下全部渲染，acc/JSON 的 DOM 对照不变（canvas 数量/尺寸一致、无失败标记；splat 的 three.js 包异步加载）。
- 边界探针：临时 addon 模块收到的 `{hello:"world", n:5, arr:[1,2]}` 是 JS 对象（`typeof data === "object"`），`host.send("probe", {got: data, kind: typeof data})` 以 `Outflow {dest: addonProbe, id: addon-2, data:{got:…,kind:"object"}}` 到达 stage console——两个方向都经真实宿主边界验证。
