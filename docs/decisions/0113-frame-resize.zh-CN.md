# 0113 — frame 边缘调整尺寸（本地）与 rank 刻度度量

- 状态：已接受
- 日期：2026-12-29

## 背景

frame 之前没有办法让使用者调整自身尺寸。需要可调整面板的产品只能加包装组件、重复 frame 的 chrome，
并在渲染器外另写指针处理。首个消费方是 reSKILL 的任务详情对话区：默认 `aspect-ratio: 2 / 1`
（高为宽的一半），需要拖拽上沿改变高度占比。

另外，离散 picker 区间（`kind: number` + 内联 SVG `unit`）此前用 `1.7em` 刻度和 `0.55em` 的
`var(--surface)` 数值，而产品参照的 skiff rank fuse 是 13px 图标 + 8px 粗体数值，使用
`var(--bg)` 并带 `var(--tint)` 光晕。产品只能在本地覆写 `.rx-task-rank .notch`，而不是依赖组件契约。

## 决策

1. **在 `frame` 上增加可选属性负责调整尺寸。** `FrameAttr.resize` 形状为
   `{edge?: "top" | "bottom" | "left" | "right", min?: number, max?: number}`；缺省 = 固定尺寸。
   边同时决定轴：top/bottom 改高度，left/right 改宽度。默认 edge 为 `top`，最小默认 24px，最大无限。
   不新增节点类型，也不做包装组件：调整尺寸是 frame 自身行为，包装组件会重复 chrome，并把盒子归属与行为拆开。
2. **调整尺寸状态完全在浏览器本地。** `attrs.resize` 存在时，`frame` 在该边画一条不可见的绝对定位命中区
   （8px，`ns-resize`/`ew-resize`，`touch-action: none`）。`pointerdown` 捕获指针并记录起始矩形；
   `pointermove` 按指针位移计算下一尺寸，夹在 `[min, max]`，直接写根 frame 的内联 `width`/`height`。
   拖拽过程不发帧、不通知服务端。`pointerup`/`pointercancel` 释放捕获。刷新页面回到声明的 CSS 尺寸。
   pointerdown 阻止冒泡，避免从调整手柄开始触发可拖拽 frame 的 cargo 拖拽。
3. **本次不做持久化。** 产品若需要记住或共享尺寸，以后可通过 sink/attr 上报；默认保持临时本地 UI 状态，
   与 tree 展开同一模式。
4. **统一区间刻度度量。** `:where(.interval)` 声明 `--notch-size: 13px` 与 `--notch-value: 8px`；
   `.notch` 用该尺寸做盒子与字号，`b` 为 8px 粗体、`var(--bg)` 墨色并带
   `text-shadow: 0 0 1px var(--tint), 0 0 2px var(--tint)`。产品不再需要本地覆写 `.notch`。

## 后果

- `accrete::FrameAttr` 新增可选 `resize` 字段以及 `FrameResize`/`ResizeEdge` 线形类型；
  `ui_core::components::frame` 负责命中区与指针处理。线形向后兼容（缺省即不变），不新增 Accrete 分支，不需要协议版本升级。
- 测试：`crates/accrete/tests/resize.rs` 钉住解码/编码/默认值/缺省；`crates/ui_core/tests/frame_resize.rs`
  钉住手柄 CSS 与刻度度量变量。浏览器验证记录在 `docs/PLAN.md`。
- reSKILL 可在 vendored fluxen 跟上本 ADR 后删掉 `.rx-task-rank .notch` 覆写，并可在 bundle 更新后
  给任务详情对话 frame 加 `resize: {edge: top, min: 120}`。
