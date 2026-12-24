# 0096 — 一维卡片墙：`tiles.attrs.min_column`

Status: **Accepted**（2026-12-24，已实现）。验证：`cargo test --workspace` 全绿，`extensions/devtools/build.sh` 与 `decoder.test.mjs` 通过；Chromium 探针读数见「实测」。

## 背景

等宽列、容器变窄自动折行的卡片墙在 CSS 里几乎总是写成

```css
display: grid;
gap: 1rem;
grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
```

Fluxen 的 `tiles` 有两种形状：**一维列表**（`d1`，item 是任意节点，flex 的 `dir` + `wrap` 摆放）和**二维网格**（`d2`，有 `fields`，item 必须是 `entry`，按字段轨道投影并有表头和规则线）。一维列表能折行，但 flex item 由内容定宽，说不出“等宽列、每列至少 N 宽”；二维网格是另一种数据形状（`entry` + `fields`），装不下任意节点。`frame` 的 `attrs.grid` 是原始网格表，但 `frame` 是数据区，不是列表：没有 list slot、行身份、模板和 `window`/`step`。

所以这种最常见的布局今天只能写原始 CSS 模板。它值得有一个名字，但 `1.5d` 不是合适的名字。

## 决策

1. **仍然是一维。** `1.5d` 缺的是数据形状，而这里的 `d1`/`d2` 说的是**数据形状**（有没有 `fields`），不是布局等级。卡片墙没有 `entry`、没有字段投影、没有表头：它仍是 `tiles d1`，任意节点的列表。新词是列表的一种排布，不是第三种数据形状。

2. **`TilesAttr.min_column: Option<String>`**（追加在 `rules` 之后），值是 CSS 长度。它出现在没有 `fields` 的 `tiles` 上即启用卡片墙；缺省不上线。值写到容器的自定义属性 `--tile-min-column`；组件发出自己的词 `wall`，使用共享 trait `grid`，不再发 `flex` 和方向/折行 trait。

3. **卡片墙的 CSS 就是那句常见声明，加一个防溢出的保护：**

   ```css
   .tiles.d1.wall:not(.rot) {
       grid-template-columns: repeat(
           auto-fill,
           minmax(min(var(--tile-min-column, 100%), 100%), 1fr)
       );
   }
   ```

   `min(..., 100%)` 防止容器比声明的最小宽度更窄时列溢出。`auto-fill` 让所有列保持等宽，包括不完整的最后一行（空格留在末尾）；想让最后一行拉伸或按内容定宽，继续用现有 flex `d1`（`dir: row` + `wrap`）。行高默认 stretch；共享的对齐 trait（`ac-*` / `ai-*` / `jc-*` / `ji-*`）仍有效，间距走现有 `gap-*` trait。`.rot`（`window` 大小为 1）保持单格堆叠，不会被自动列覆盖。

4. **互相矛盾的组合在加载时拒绝**，由 `stage/src/proto.rs` 的 `min_column_conflict` 负责：空的 `min_column`；非空 `fields`（二维是不同的数据形状，所以与它同现直接拒）；`dir` 不是 `row`；`wrap` 不是 `wrap`。卡片墙按行排布、自己负责行，这里不发明第二根轴或反向拼写。绕过 stage 的直接 JSON 帧仍会绘制（`fields` 胜出；坏的 `dir`/`wrap` 记警告并忽略），而不是整页空白。

5. **线上代价是一个可选位。** `min_column` 是 `TilesAttr` 的第十个可选字段；presence 位图已经是两个字节，位图宽度不变。但 action schema 变了：`content::PROTOCOL_VERSION` 12 → 13（ADR 0084），重建 DevTools 解码 wasm，下游宿主在下一个发布后重新同步 schema/SDK 与 `bindings/acc-py`。

### 否决的方案

- **`1.5d` 作为第三个维度 token。** 会让读者以为有第三种数据形状；`fields` 才是 `d1`/`d2` 的分界，这个字段不碰它。
- **复用 `frame` + `attrs.grid`。** 列表需要行身份、append/remove、模板和 window；拿 `frame` 包 `tiles` 会把列表机制复制一遍，还多一层包装。
- **字段名 `auto_fill`。** 那是 CSS 关键字的名字，不是帧知道的东西：字段知道的是最小列宽。`min_column` 直接对应 `minmax(min(<value>, 100%), 1fr)` 里的数字。
- **`wrap: wall` 这样的值。** `wrap` 说的是行怎么折，不是列轨道怎么定宽；混进去会让 `wrap-reverse` 和 `nowrap` 含义模糊。单独字段让 `dir`/`wrap` 保持原样。

## 实测

来自 `examples/yaml/32.tiles-wall.yaml` 的 Chromium 探针（stage :3133，trunk release dist）：

- 示例框中的五张卡片设置 `min_column: 14rem`：计算样式 `display: grid`；框宽 1100px 时三列均为 346.66px，卡片 A–C 在第一行、D/E 在第二行，最后格留空；计算间距 20px，来自 `gap-xl`（默认根字号下 1rem）。
- class 串是 `--tiles-- tiles d1 wall _ grid __ gap-xl`；内联样式带 `--tile-min-column: 14rem;`；不发出 `flex` 或 `col` trait。
- 窄容器：框宽 180px（内容宽 160px）时唯一轨道 160px，`scrollWidth == clientWidth`（无横向溢出）。
- `window: {size: 1}` 的墙发出 `tiles d1 wall window rot _ grid __`，保持 `display: grid`、单列 1080px 与两个 `.slide` 包装（`off` / `active`），不变成自动列。
