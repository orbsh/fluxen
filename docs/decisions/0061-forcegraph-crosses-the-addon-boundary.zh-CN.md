# ADR 0061: ForceGraph crosses the Addon boundary

状态：已接受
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
   快照，`updates` 每行是一个 delta（`{nodes?, links?, focus?, theme?}`），模块 merge
   后 `set_payload`；`theme` 只改表现，不进累积快照。
3. 事件经 `host.send(event, cbor)` 上行；宿主 `sink` 决定 destination。无 sink
   时沿用 Addon 的 warn 并丢弃。
4. `options` 承载原来的 `ForceGraphStyle` 词汇；它仍是模块私有袋，不再是
   Accrete 的类型化字段。这是迁移的明确代价，不假装无损。
5. `examples/yaml/00.main.yaml`、`20.forcegraph.yaml` 和 `21.forcegraph.addon.yaml`
   都使用 Addon 节点；`Accrete::forcegraph`、`ui_core::forcegraph`、`ForceGraph`、
   `ForceGraphStyle`、`LinkShape`、`Theme` 以及 `ui_core` 对 `forcegraph` 的
   依赖全部删除。

## 后果

- 渲染帧率不变：渲染、布局、拾取、帧循环都在模块 wasm 内，没有逐帧 JS 边界。
- 首挂载多一次 wasm 下载/实例化与 CBOR 解码；初始数据多一次 CBOR 编解码和
  拷贝；`apply` 只传 delta，但模块内部仍用完整 Snapshot 调 `set_payload`，
  `Scene::apply` 的 O(N) diff 不消失。
- 模块多保留一份累积 Snapshot；大图内存高于原来的原生路径。
- `ForceGraphStyle` 的 schema/patch 校验没了；`theme` 现在由 delta 行（`{theme:
  "light"|"dark"}`）控制，仍没有原生那种独立 bind 通道；原生节点的空载荷样式
  仍要由模块或模块入口重新实现。
- 挂载失败的 `data-forcegraph-failed="webgl2"` 由模块写回宿主元素；这是原生成
  本保留下来的一项可见行为。
- 宿主已有 `ResizeObserver`，模块内部也有一个；模块 `resize` 为空操作，避免双
  resize。
- 构建增加一个 wasm-bindgen 步骤；`wasm-bindgen` CLI 与 crate 版本必须一致。

## 验证（2026-12-09）

- 用 `wasm-bindgen 0.2.129` 生成 glue（与 `Cargo.lock` / Dockerfile 同版本），
  模块被 Addon 成功加载：`forcegraph_module.js` + `forcegraph_module_bg.wasm`
  资源均返回 200。
- 发送 `00.main.yaml` 后发送 `21.forcegraph.addon.yaml`：Addon 元素
  `data-module-mounted="true"`，初始 `data` 直接画出 `nodes=4 links=2`；
  追加第一行后为 `nodes=6 links=4`，追加第二行后为 `nodes=7 links=5`——
  `apply` 只消费新增行，没有重发初始快照。
- 300 节点 / 599 边的基准里，native 与 Addon 在同一帧附近达到 300 节点
  （Addon 约晚 7 ms）；模块加载和 CBOR 初始解码的固定成本明显小于布局本身。
- 迁移前页面同时保留 native `forcegraph`（左栏）和 Addon graph（右栏），两边的
  canvas 都渲染；迁移后 `00.main` / `20.forcegraph` 的 Addon graph 也各自实测
  `nodes=5 links=4` 与 `nodes=15 links=14`。浏览器 console 无 module/apply 警告；
  截图核对了节点与标签。
- 主题 delta：在同一挂载上依次发送 `{theme: "light"}` / `{theme: "dark"}`，Addon
  宿主的 `data-theme` 从 `dark` 切到 `light` 再切回 `dark`，节点数不变。
- 发现并修复一个边界差异：CBOR 的整数直接反序列化到 `Option<f32>` 会报
  `expected float`；模块先解成 `serde_json::Value` 再转 `Snapshot`，与 native
  的 JSON 路径一致。另修复 `View::mount` 后未把初始快照送入 renderer 的问题
  （症状：Addon canvas 的 `data-fg nodes=0`，直到第一行 update 才出现节点）。

## 仍未做

- 大图首挂载/内存基准；当前只有 300 节点 / 599 边的单次测量。
- 空载荷的模块宿主样式（原生组件那条）没有等价物。