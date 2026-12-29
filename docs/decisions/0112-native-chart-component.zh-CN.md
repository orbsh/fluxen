# 0112 — FoF 核心作为 fluxen 原生 `chart` 组件

[English](0112-native-chart-component.md) | 简体中文

- 状态：**提案**（2026-12-29）；尚未实现
- 修订：仅对 FoF 修订 ADR 0025 与 ADR 0059
- 计划协议：21 → 22（新增 `Accrete::chart` 节点）

## 背景

FoF 目前以 Addon 模块进入 fluxen：`examples/yaml/34.fof.addon.yaml` 挂载 `/assets/fof/index.js`，它通过通用 `mount/update/apply/resize/unmount` 契约加载独立的 `fof-wasm` wasm 实例。槽载荷和增量穿过 JSON/JS 边界，Canvas 绘制和指针处理都在 `fof-wasm` 内，交互事件经 `host.send` 回到 Addon 的 `sink`。这能工作，但图表的工作状态、命中测试和控件都留在 fluxen 之外：宿主无法让图与 fluxen `tiles` 共享行选择/悬停/焦点/刷选/缩放，不能用 fluxen 节点画控件、tooltip、图例，每张图还要多一套 wasm 运行时。

FoF 已经有平台无关的核心 crate（`fof`：类型化 spec/data/state、变换、scene、scale、mark、坐标、命中测试、tooltip、控件、workspace/table/link 查询、校验、以及可选 feature 下的 SVG/PNG/schema）。浏览器载体（`fof-wasm`）现在把 JS 绑定和 Canvas2D 绘制、文字测量、指针/键盘/滚轮处理、DOM 生命周期混在一起。原生 fluxen 组件需要的是这层拆分，而不是新渲染引擎。

ADR 0025 确立了 renderer is a URL、框架没有可视化 kind；ADR 0059 定义了通用 Addon 契约。本 ADR 有意做一个例外：FoF 是封闭的类型化可视化语法，它的 scene 和交互状态本来就是数据，而 fluxen 想要的是原生状态/事件集成，而不是又一个外部模块。其他外部渲染器（editor、diagram、3dbrowser、splatviewer、forcegraph、g2chart）继续走 URL Addon。

实测体积（fluxen `a901539` / FoF v0.3.0）：fluxen 核心 wasm 3,836,362 B 裸大小（gzip -9 为 1,194,989 B）；只开 `acc-carrier` 把 FoF core 编进来约增加 981,101 B 裸大小 / 289,344 B gzip，开启 `json + schema + png` 后增量约 1,762,650 B 裸大小 / 580,219 B gzip。当前独立 `fof_wasm_bg.wasm` 为 3,389,559 B 裸大小，其中 1,133,585 B 是未 strip 的 `name` 段；strip 后是 2,255,965 B（gzip 688,909 B）。g2chart Addon 资源为 1,117,857 B 裸大小（gzip 340,240 B）。

## 决策

1. **FoF 分成两层。** `fof` crate 保持平台无关核心，并保持 host-agnostic：不知道 fluxen 的样式 token、槽、上行词表，不依赖 `web-sys`/`wasm-bindgen`/DOM 类型。它的浏览器层（Canvas2D 绘制、文字测量、DPR/resize、指针/键盘/滚轮处理、事件映射）从 JS 导出层移到共享的 web 绑定 crate（FoF 侧记为 ADR 0113）。FoF Addon 删除；`fof-wasm` 在一致性验证后退役（可复用的浏览器代码移到 `fof-web`），fluxen 不保留 FoF Addon 绑定。通用 `Addon` 宿主对其他模块不动。
2. **fluxen 直接依赖 FoF core。** `crates/ui_core`（或 fluxen 侧 chart 模块）直接依赖 `fof`，配置 `default-features = false` 和最小运行时 feature（`acc-carrier`；浏览器默认 bundle 不开启 `json`/`schema`/`png`，除非有具体消费方需要）。fluxen 不依赖 `fof-wasm`，不再通过 `Addon` 挂载 FoF，迁移完成后不再部署 `/assets/fof/index.js` 和第二份 FoF wasm。跨仓依赖像 `acc` 一样固定到已发布的 FoF 修订/tag。
3. **新增封闭的原生 `chart` 节点。** `crates/accrete` 增加 `Accrete::chart(Chart)`。节点包含 `id`、`attrs: ChartAttr`（`class`、`selector`；没有 `url`、没有 `tag`、没有动态 `Addon` 包）、`data: Option<Source>` 承载初始 FoF 载荷 `{spec, data?, state?, style?}`、`updates: Option<Source>` 承载普通列表槽增量行（`{spec?, data?, row_delta?, state?, style?}`）以及 `sink: Option<Sink>` 承载交互事件。字段拼写在实现中最终确定，但线上没有模块 URL、没有不透明的 options：FoF 专用样式覆盖随类型化载荷走，FoF 表格视图不再作为 chart 模式——fluxen 页面用同一份数据上的 `tiles`（ADR 0108）。`Chart` 是新的节点类型，追加到 `Accrete`；协议 21 → 22，DevTools 解码器/schema/示例/文档同步重建。
4. **单一进程内状态和事件路径。** `ui_core` 的 Chart 组件在 fluxen 响应式状态中持有 FoF 的 `ReaderState`/`WorkspaceState`，直接调用 `fof::build_scene_with`/`WorkspaceState` reducer，并通过共享 Canvas2D web 层绘制 scene。槽写入（`data`/`updates`）直接更新状态，不走 JSON → JS → wasm 转换。指针/键盘/滚轮在同一个组件内处理，并用 FoF core 的查询做命中测试。选择、悬停、焦点、刷选、缩放、legend_toggle、control 和表格相关事件通过现有 `ctx.emit(sink, id, payload)` 发出，沿用当前 FoF 事件名和载荷形状，但不再经过通用 Addon 宿主回调。
5. **宿主界面归 fluxen。** 图表控件、图例、tooltip 从 FoF 导出的描述符（`ChartControls`、`TooltipLayout`、legend layout）生成，可以用 fluxen DOM 节点/CSS 和 fluxen 样式 token 渲染；canvas 仍是图形表面。图表样式把 fluxen 语义 token 映射为 `fof::Style`，并响应主题变化。`tiles` 继续作为表格表面；共享行 id 可以同时驱动图和 fluxen 表格，不再使用 Addon 的 DOM 表格模式。键盘/焦点状态可以参与 fluxen 的焦点系统。
6. **迁移顺序。** 先在 FoF 拆分 core/web 绑定，并保留当前 FoF Addon 行为作为一致性基线。然后在 fluxen 加原生 `chart` 节点和组件，把 FoF 示例（`34.fof.addon.yaml`、`37`–`40`、`walkthrough_fof.py` 及 `walkthrough.py` 中构建的 FoF 图）迁到 `chart`，验证画布像素、事件载荷、槽更新、resize、键盘/悬停/选择/刷选/缩放与现网一致。删除 fluxen 侧 FoF Addon（`assets/modules/fof/`、`crates/ui_leptos/assets/fof/`、Docker FoF 构建/pin、相关引用）并退役 `fof-wasm`；通用 Addon 宿主不动。单独迁移剩余 g2chart 示例（`00.radar.yaml`、`08.chart.yaml`、`08.g2chart*.yaml`）到 `chart`，然后删除 g2chart wrapper、`g2.min.js` Docker 构建步骤、g2chart 测试和文档引用；g2chart 不属于 core 依赖切换的一部分。
7. **通用 Addon 保留，FoF Addon 删除。** `Addon` 及宿主契约/组件对其他 URL 模块不变（3dbrowser、splatviewer、forcegraph、editor、diagram；g2chart 由后续独立迁移处理）。FoF 专用 Addon 模块（`assets/modules/fof/`）、部署的 FoF wasm/glue、Docker FoF 构建/pin 和 FoF Addon 示例都删除，不保留兼容路径。fluxen 只以原生 `chart` 组件暴露 FoF，不再保留第二套 FoF Addon。

## 否决方案

- **原生 Chart 与 FoF Addon 并存兼容。** 用户已明确：FoF Addon 不再需要，因为内置组件已经取代；并存会重复 wasm/资源、Docker 构建和两套图表状态路径。直接删除，不维护并行路径。
- **继续只做 FoF Addon 并优化 JS 桥。** 保留当前隔离和按需加载，但图表状态和交互仍在 fluxen 之外：不能共享 `tiles` 的选择/悬停/焦点，不能用原生控件/tooltip/图例，也没有单条进程内事件路径；有图的页面仍要第二套 wasm 运行时和重复共享依赖。
- **把 `fof-wasm` 直接编进 fluxen wasm。** JS 绑定和 Canvas2D/DOM 生命周期仍是外部宿主契约；只合并字节而不做原生节点，没有状态/事件集成，还会重复 wasm-bindgen 导出。
- **做成所有图表渲染器的原生插件注册表。** ADR 0025/0059 明确拒绝把 kind 放进框架；只有 FoF 获得原生组件，因为它的 scene/state/query 模型是封闭类型化语法，fluxen 想把它放进进程内。其他渲染器继续作为 Addon。
- **切依赖时顺便删除 g2chart。** 示例和测试仍引用 g2chart；删除是那些示例迁到 `chart` 之后的独立迁移。

## 后果

- fluxen 核心 wasm 在只开 FoF `acc-carrier` 的最小 feature 下约增加 0.98 MB 裸大小（gzip 约 0.29 MB），开 `json`/`schema`/`png` 会增加更多；没有图的页面也要背 FoF 引擎。这是换取原生状态/交互集成的代价；只有未来 wire schema 仍保持封闭且确有体积需要时，才考虑做可选构建。
- 部署总资源可以变小：迁移后去掉独立 FoF Addon wasm（最多 3.39 MB 裸大小 / 0.79 MB gzip；strip 名称段后约 2.26 MB 裸大小），迁移 g2chart 示例后其 1.12 MB 裸大小 / 0.34 MB gzip 的资源和 Docker 下载步骤也消失。
- `content::PROTOCOL_VERSION` 21 → 22；`accrete` schema、DevTools 解码器、`llms`、README/文档、示例以及下游 schema/SDK 消费方都要在实现时同步重建。
- FoF 仍是独立库和独立发布节奏；fluxen 固定一个 FoF core 修订。FoF 不引入 fluxen 词表；fluxen 负责 token/事件/Ctx 映射。共享的 web 绑定 crate 必须保持纯 web-sys/js-sys（不能有第二套 Canvas 绘制）。
- 不写自定义宿主桥也能获得更丰富的交互：图/表行 id 联动、原生焦点/键盘、原生图例/控件/tooltip、共享样式 token；移除 Addon 路径前，原生组件必须与现 Addon 的事件载荷和画布行为完成一致性验证。
