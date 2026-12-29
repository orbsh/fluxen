# 0110 — tiles 沿自身流向自动滚动

状态：**已接受**（2026-12-29）。修订 ADR 0098（溢出模型）与 ADR 0099（决定 6：滚动条只归 CSS 层）。

## 背景

ADR 0098/0099 把几何溢出（`grow` / `wrap` / `wrap-reverse` / `stack`）与滚动视口分开，滚动交给
通用的 `.scrolly` / `.scrollx` trait。实际结果是：一个有高度约束的 `tiles` 在作者再加一个 CSS 类之前
直接裁掉内容，而节点本身已经知道 item 轴和 `overflow` 模式。只设置 `overflow` 不能把列表变得可用：
一个意图要同时调参数和 CSS 微调。

## 决定

`tiles` 节点本身就是沿 item 流向滚动的视口。渲染器根据有效形状与方向设置 `overflow-y: auto` 或
`overflow-x: auto`，节点上不需要 `.scrolly` / `.scrollx` 类；`tiles` 同时带 `min-width: 0` 与
`min-height: 0`，让 flex/grid 父级能够约束它。

- 一维 `dir: col*`（默认）+ `grow` → `overflow-y: auto`。
- 一维 `dir: row*` + `grow` → `overflow-x: auto`。
- 一维卡片墙（`min_column` + `overflow: wrap`）→ `overflow-y: auto`。
- 一维 `overflow: wrap` / `wrap-reverse`：`dir: col*` → `overflow-x: auto`；`dir: row*` →
  `overflow-y: auto`（换行发生在交叉轴）。
- 一维 `overflow: stack` → `overflow: auto`（断点处换轴）。
- 二维网格（`fields`）：`dir: col*` → `overflow-y: auto`；`dir: row*` → `overflow-x: auto`。

`overflow: auto` 只在父级真正约束高度/宽度且内容超出时显示滚动条；几何字段 `attrs.overflow`
的含义与取值不变。不改线上字段，不升协议版本。`scrolly` / `scrollx` 仍是 frame 的通用 trait，
产品 CSS 也可显式覆盖 `tiles` 视口（例如 `overflow: visible`）。

## 后果

- 有界的 `tiles` 不再需要额外滚动类即可让 `attrs.follow` 工作。
- ADR 0099 决定 6 被修订：滚动条仍由 CSS 呈现，但 `tiles` 自己拥有视口，不再要求用户另写类。
- `examples/yaml/43.glyph-gallery.yaml` 只设置 `overflow: wrap`、`min_column` 与有界的根，卡片墙自己滚动。
