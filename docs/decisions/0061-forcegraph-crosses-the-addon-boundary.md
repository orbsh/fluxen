# ADR 0061: ForceGraph crosses the Addon boundary

状态：已接受（原型）
日期：2026-12-09
仓库：fluxen

## 背景

ADR 0029 把三维图留在 wasm 的原因不是“必须编译进框架”，而是同帧拾取、可达
高亮、边的朝向几何这些能力在模块边界之外。Addon 契约已经能承载带 DOM、上行
事件和增量数据的 wasm 模块；继续把 `forcegraph` 作为唯一的原生可视化变体，
会让 JS 项目无法复用它，也让 Addon 的数据模型在框架里留下一个例外。

用户裁决（2026-12-09）：走方案 2——独立 wasm 模块 + JS glue，使用现有 Addon
机制，不新增 native backend/registry。浏览器加载 wasm 需要 JS 实例化胶水，但
图形逻辑仍在 Rust/wasm，不写业务 JS。

## 决定

1. `assets/modules/forcegraph` 是独立 workspace，只做 Addon 边界；它依赖
   `crates/forcegraph`，不复制图形实现。
2. 契约沿用 ADR 0007/0060：`mount/update/apply/resize/unmount`；`data` 是初始化
   快照，`updates` 每行是一个 delta（`{nodes?, links?, focus?}`），模块 merge 后
   `set_payload`。
3. 事件经 `host.send(event, cbor)` 上行；宿主 `sink` 决定 destination。无 sink
   时沿用 Addon 的 warn 并丢弃。
4. `options` 承载原来的 `ForceGraphStyle` 词汇；它仍是模块私有袋，不再是
   Accrete 的类型化字段。这是迁移的明确代价，不假装无损。
5. 示例 `examples/yaml/21.forcegraph.addon.yaml` 作为原型；`00.main.yaml` 的
   native 变体暂时保留，等 prototype 的首挂载/大图内存测量通过后再迁。

## 后果

- 渲染帧率不变：渲染、布局、拾取、帧循环都在模块 wasm 内，没有逐帧 JS 边界。
- 首挂载多一次 wasm 下载/实例化与 CBOR 解码；初始数据多一次 CBOR 编解码和
  拷贝；`apply` 只传 delta，但模块内部仍用完整 Snapshot 调 `set_payload`，
  `Scene::apply` 的 O(N) diff 不消失。
- 模块多保留一份累积 Snapshot；大图内存高于 native 路径。
- `ForceGraphStyle` 的 schema/patch 校验、`theme` 独立通道、native 的 WebGL2
  失败提示/空载荷样式都要由模块或模块入口重新实现。
- 宿主已有 `ResizeObserver`，模块内部也有一个；原型让模块 `resize` 为空操作，
  避免双 resize。
- 构建增加一个 wasm-bindgen 步骤；`wasm-bindgen` CLI 与 crate 版本必须一致。

## 未完成

- 全量迁移 `00.main` 和 `20.forcegraph`，删除 `Accrete::forcegraph` 与
  `ui_core::forcegraph`（在原型指标通过后）。
- 大图首挂载/内存基准；如果不可接受，保留 native 主界面路径，只把外部 JS
  使用场景交给 Addon。