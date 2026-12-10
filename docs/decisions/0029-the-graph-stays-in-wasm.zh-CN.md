# ADR 0029: The three-dimensional graph stays in wasm

状态：已被 ADR 0061 取代（2026-12-09）。本文记录当时保留原生实现的理由；当前实现是
`assets/modules/forcegraph` 的 Addon wasm 模块，原生 `forcegraph` 变体已删除。
日期：2026-11-18
仓库：fluxen
修订：ADR 0025 的例外（已撤销）

## 背景

同一张三维关系图有过两个实现：

    crates/forcegraph            4884 行 Rust + three-d 0.19，wasm 里渲染、拾取、布局
    assets/modules/forcegraph 3d-force-graph（vasturiano）的 JS 模块，走 ADR 0007 契约

**两个都是三维的，而且都基于 three.js**：`three-d` 是 Rust 侧的 three.js 绑定，在 wasm 里
驱动 WebGL2；`3d-force-graph` 把 three.js 打包进 JS 库。差别不在维度，在实现位置（wasm 内
vs 模块边界外）与能力（同帧拾取、发光层、边的朝向几何、可达高亮）。把它们说成"3D 版 vs
另一版"会读成维度差异——那不是本文的论据。

把原生实现删掉、只留 JS 模块的路走过一次，被推翻：那次删除按"种类住在数据里"（ADR
0025）处理，但这份图不是"一种可视化"，是这台机器的**观察面**——它的能力清单里有一半
是模块给不了的：

- 拾取与上行事件在 wasm 里，和渲染同一帧，不需要跨 JS 边界回传
- `highlight_reach` / `reach_hops`：从选中点向外 n 条边的可达路径高亮
- `link_shape`：`axes` / `tetra` 的节点朝向（边从节点的哪个面离开）
- 布局与相机在同一份代码里：`auto_fit` 只认第一批，之后的追加不重排、不飞相机

这三项不是配置差异，是"图作为界面"与"图画"的差异。JS 模块是后者。

## 决定

2026-11-18 当时的决定是：`forcegraph` 是一个**独立组件**——自己的 enum 变体、自己的
crate、自己的组件函数、自己的 `style` 词表，不是 canvas 的一种，也不走 `url + options`
那条路；保留它，删掉 JS 模块那一版。

这个决定已由 ADR 0061 取代：渲染器仍留在 `crates/forcegraph`，但边界改成 Addon wasm
模块（`assets/modules/forcegraph`），原生 `forcegraph` 变体、`ForceGraphStyle` 和组件
函数已删除。模块仍保留本文列出的能力（同帧拾取、可达高亮、朝向几何），只是它们现在
在模块 wasm 内部，而不是框架的 enum/DSL 内部。

## 定制能力往哪里长

图上的显示不是"画一张图"，是读这个系统的主要界面，所以它的定制面按**加一个维度**设计，
而不是"换一个渲染器"：

    载荷（Snapshot）   加字段：node_cluster / edge_cluster 这类分组，作为节点与边的新属性
                       进来，按 id 差量，整份快照重复送达仍然幂等
    词表（options）    加旋钮：分组的分层、折叠、着色、可见性；现在是模块私有袋，
                       由 `assets/modules/forcegraph` 解释（ADR 0061）

两条都不需要新的节点类型，也不需要换渲染器——这正是它留在 wasm 里的理由：维度一多，
跨模块边界的配置就成了猜谜。

## 与 ADR 0025 的关系

0025 说：种类住在数据里，条件是框架既不为它选实现、也不替它定义词表。`forcegraph`
两条都不满足——当时它就住在框架里。

这是当时**自觉的例外**，不是疏忽：框架内值得有一个需要 wasm 内拾取与布局的图，因为
它要当界面用；其余可视化（chart、editor、diagram）继续走 url。ADR 0061 后来把这个例外
收回：图仍在 wasm 里，但边界是 Addon 模块，框架不再有同名 enum 变体或类型化词表。

## 后果

- `enum Accrete` 里曾有唯一一个跟渲染器同名的变体，且带着类型化 `style`；ADR 0061 后
  这个变体和 `style` 都已删除，新增另一种图继续走 Addon 模块。
- 三维场景的渲染细节（标签层、配色、布局稳定规则）留在 `crates/forcegraph` 与
  ADR 0018 里。
