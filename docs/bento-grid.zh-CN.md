# Bento Grid 与卡片组合

Bento Grid 是一种**分区**布局：把彼此独立的卡片放在同一套 CSS 网格上，先固定列数、行高、间距与外边距，再让每张卡片声明自己的跨度。卡片尺寸承担优先级——通常是一张 2×2 主角卡加一圈 1×1 卡片——卡片是同一平面上的兄弟，不是嵌套层级。它与[层叠卡片设计语言](https://github.com/orbsh/wiki/blob/main/layered-card-design-language.md)分层正交：页面可以在内容层里放一块 Bento 网格，但页面骨架本身要么是分区布局，要么是包含布局。

## 特质

- 网格容器：用带 `attrs.grid` 的 `frame`（`grid-template-columns`、`grid-auto-rows`、`gap`、`grid-auto-flow: "dense"`）。`attrs.grid` 让元素走 grid 布局并写入这些 CSS 网格属性；内边距用 `box`，间距用 `gap` 或 `gap-*`。
- 跨度：`.span-col-2|3|4` 与 `.span-row-2|3|4` 在单个轴上跨轨道；同一张卡片组合两个类就是 2×2 之类的格子。`.span-all` 占满所有列。
- 卡片表面与动效：`.is-card` 提供表面、圆角与柔和阴影；`.is-hover-lift` 加轻微悬停位移；`.is-squircle` 在支持的引擎上启用 `corner-shape: squircle`，不支持时退回普通圆角。
- Bento 的常见参数：桌面 4 列、间距 16–24px、行高 180–250px、卡片圆角 24–32px、内边距 24–32px。这些数值留在宿主的令牌里，不在每页重复；公共特质读 `--round` 与 `--pad`。

## 示例

`examples/yaml/35.bento.yaml` 是一套可运行的 4 列网格：180px 行高、2×2 主角卡、2×1 宽卡、1×2 高卡与 1×1 卡片。容器是带 `attrs.grid` 的 `frame`；每张卡片组合 `.box`、`.is-card`、`.is-hover-lift`、`.is-squircle` 与跨度特质。

## 响应式重置

跨度特质不携带断点：它们就是普通的网格项声明，会随宿主替换轨道列表而保留。在宿主的断点处必须同时重置两个轴：

```css
@media (max-width: 768px) {
  .bento { grid-template-columns: 1fr; }
  .bento > * { grid-column: auto; grid-row: auto; }
}
```

不重置的话，单列网格上的 `span-col-2` 卡片会强行造出隐式第二列。dense 排布可能让视觉顺序与 DOM 顺序不同；DOM 顺序要保持阅读顺序与 Tab 焦点顺序。

## 为什么不做成组件

Fluxen 不需要 `bento` 节点：网格是 `frame` + `attrs.grid`，跨度、表面、动效与角形都是可组合特质。Bento 的内容规则（只设一个主角、尺寸档位两三种、每卡一条短信息）属于编辑决策而非渲染器行为，留在宿主的设计指引里。
