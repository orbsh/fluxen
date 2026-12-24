# 0094 — 二维 `tiles` 的表格规则线与垂直对齐

Status: **Accepted**（2026-12-24，已实现）。验证：`cargo test --workspace` 全绿（55 个测试目标，0 失败），
`extensions/devtools/build.sh` 与 `decoder.test.mjs` 通过；Chromium 探针见 §实测。

## 背景

二维 `tiles`（带 `attrs.fields`）是一张 grid：容器持有字段轨道，每个 entry 和表头是 `subgrid` 行（ADR 0031 §4、ADR 0035）。它的内部边框对不齐，实测（600 px 宽的表）有两个独立原因：

1. **横线按单元格画，但列间隙属于容器。** 每个 `.tiles-cell` 各自带 `border-bottom: 0.05em solid var(--border-color)`，而 `.tiles.d2` 设了 `column-gap: 0.5em`；单元格止于轨道边界，所以每条横线断成几段，列与列之间有 9.5 px 的空洞。表头单元格同样断开。
2. **`Field.align` 把单元格盒子缩小了。** `justify-self: center|end` 把网格项缩到内容宽度：同一张表里右对齐的单元格在 120 px 轨道内只有 19.13 px 宽，它的下边框也只画 19.13 px。

不止于对不齐：当时没有竖线、没有外框，水平对齐对表头无效（`text-align: left` 写死），纵向对齐是固定的 `.tiles-row { align-items: center }`，没有逐字段开关。

为 grid 间隙推荐的两种 CSS 手法都不适合这个结构。容器背景渐变要求轨道等宽且行数已知；fluxen 的轨道是每字段任意 CSS 尺寸（`minmax(0,1fr) 6rem auto`），行是动态列表项，而且容器背景会被不透明单元格盖住。逐格 `outline` 加 `overflow: hidden` 会把外缘裁掉一半而不是不画，行间距为 0 时相邻 outline 重叠，还会裁掉表内的焦点环与阴影。只取它的原则：规则线属于跨过间隙的结构，不属于内容尺寸的盒子。

## 决定

```yaml
attrs:
  rules: [outer-horizontal, outer-vertical, inner-horizontal, inner-vertical]  # 任意子集；缺省/[] = 不画
  fields:
  - {key: num, width: 6rem, align: end, valign: center}
```

1. **`TilesAttr.rules: Option<Vec<Rule>>`** —— 四个词的闭集，任意子集（16 种组合），顺序无关。物理屏幕方向：`outer-horizontal` 是顶边与底边，`outer-vertical` 是左边与右边，`inner-horizontal` 是相邻行之间的界线，`inner-vertical` 是相邻字段之间的界线。缺省或 `[]` 一条线都不画；没有隐式线。`dir: row*` 下表格转置，词的屏幕含义不变：横线分隔字段行，竖线分隔 entry 列。
2. **规则线画在结构盒上，不画在内容盒上。** entry 轴的界线（`dir: col*` 里的横线、`dir: row*` 里的竖线）是行/entry 盒（`.tiles-row`、`.tiles-head`/`.tiles-hlayer`）上的边框，盒子跨过整个交叉轴——跨过字段间隙也连续。字段轴的界线是容器间隙正中的 1 px 伪元素（`::before`）——单元格盒止于轨道边界。外框是容器上的边框。所有规则共用 `--tile-rule-color: var(--fg)`：表体规则用 `--tile-rule-width`（`0.05em`），外框与表头叶子层界线用 `--tile-rule-strong`（`calc(var(--tile-rule-width) * 2)`）；group/leaf 层间线仍用普通宽度。
3. **表头的强线是 entry 轴的内侧规则**——`dir: col*` 是 `inner-horizontal`，`dir: row*` 是 `inner-vertical`。它画在叶子层朝向 entry 的那一侧。`wrap-reverse`（以及把表头排到末尾的反向 dir）把表头移到另一侧时，层的 grid 顺序翻转，强线移到层的另一条边；group 层始终在最外侧。没有内侧规则就没有表头线。
4. **每层表头各自一个盒**（`.tiles-head` 内的 `.tiles-hlayer`）：两层表头之间的线只有在跨过列间隙的盒上才连续。`head_view` 在 `layers: 2` 时发一个 `.tiles-hlayer.group` 和一个 `.tiles-hlayer.leaf`。竖线不穿过跨字段的 group 单元格：DOM 里 span 没有内部边界；该界线出现在叶子层和表体里。
5. **对齐发生在铺满轨道的单元格内部。** `.tiles-cell` 始终填满字段轨道，没有 `justify-self` 缩盒。`Field.align`（水平，已有；缺省 `start`）与新增的 `Field.valign: start | center | end`（垂直；缺省 `center`，与原先的行居中一致）变成单元格上的组件词 token（`align-end`、`valign-center`），CSS 在单元格内部摆放内容（纵向 flex + `text-align`）。表头叶子单元格带走并跟随字段的 token；跨字段 group 单元格保持起点对齐。
6. **class token（ADR 0091/0093）。** 规则词按声明顺序作为 tiles 根上的组件词 token：`rules-outer-horizontal`、`rules-outer-vertical`、`rules-inner-horizontal`、`rules-inner-vertical`。单元格和表头叶子单元格带 `align-*` / `valign-*`。不再写内联样式。
7. **线格式代价。** `TilesAttr` 原来正好 8 个可选字段（presence 位图 1 字节）；`rules` 是第 9 个，把所有 tiles 帧的位图扩到 2 字节。`Field.valign` 是第 5 个可选字段（仍 1 字节）。两者都改变二进制帧形状：`content::PROTOCOL_VERSION` 11 → 12，重建 `extensions/devtools/acc_decoder.wasm`，reflux 在发布后需重同步 schema/SDK 与 `bindings/acc-py`。
8. **例子。** `examples/yaml/06.table.yaml` 加 `rules: [inner-horizontal]` 保持原来的观感（表头线 + 行分隔线，现在连续）；新增 `examples/yaml/31.table-rules.yaml` 展示 `dir: col` 与 `dir: row` 下的全部四条规则及 `valign`/`align` 组合。

## 为什么不

- **容器背景渐变 / 逐格 `outline` + `overflow: hidden`** —— 上面已否（任意轨道、动态行、裁切）。
- **只用 class 表达规则（`attrs.class: [rules-…]`）** —— 规则是线上的组件状态，不是消费方 class：生产者通过有类型的 attrs 选变体（ADR 0093：组件词区归渲染器）。
- **表格级对齐缺省值** —— 对齐属于字段（轨道的主人），且原本就有 `Field.align`；表格级再放一份会成为第二个可能与字段不一致的来源。
- **缩小单元格来对齐内容（旧 `justify-self`）** —— 对齐不得改变画线的盒子；盒子就是轨道。

## 后果

- 每个 tiles 帧的二进制编码多一个 presence 字节；协议版本 12。devtools decoder/扩展重建；发布后 reflux 重生成 schema 并重建 `_acc.so`。
- 默认外观变化：不写 `rules` 的表不画行线/表头线（单元格是素的）。`06.table.yaml` 写 `[inner-horizontal]` 保持原样。
- 表头单元格改为包在 `.tiles-hlayer`（group/leaf）里，不再直接挂在 `.tiles-head` 下；给表头单元格写样式的选择器用 `.tiles-head .tiles-hcell` 或表头钩子。
- 字段不再发内联 `justify-self`；每个 `.tiles-cell`/表头叶子单元格都带 `align-*` 与 `valign-*` token。

## 实测（Chromium 探针，stage :3113，trunk release dist）

`t1` —— `dir: col`，四条规则全开，带表头，字段 `[a 6rem align:end valign:start, b 6rem align:center valign:center, c valign:end]`：

- 容器 431.2×227，四边 2 px 边框（`--fg`）；表头叶子层 48 px，`border-bottom: 2px solid` `--fg`；第二 `.tiles-row` `border-top: 1px solid` `--fg`（第一行无）；表头/表体线跨满 429.2 px 内宽。
- 单元格宽 120 / 120 / 169.2 px —— 与轨道相等，即使 `align: end`（旧的 19.13 px 缩盒已消失）；`align-end` 内容右缘 295.4 = 单元格右缘，`align-center` 内容中心 365.4 = 单元格中心；`valign-start` 内容顶 67（单元格顶 59 + 8 px padding），`valign-center` 内容顶 101（单元格 59..181，高 38 的内容中心在 120）。
- 单元格 2 的 `::before` 竖线：1 px × 单元格高（`--fg`），`left: -5.5px` 落在 10 px 列间隙中（轨道 1 止于 260.4，轨道 2 始于 270.4，线在 264.9..265.9 = 间隙中心）；表头叶子单元格有同样的线。

`t2` —— `dir: row`，四条规则全开，表头 + 两个 entry，3 列各 143.1 px：表头叶子层 `border-right: 2px solid --fg`；第二个 entry `border-left: 1px solid --fg`；字段行界线是每个 entry 第二个单元格与第二个叶子表头单元格上的 `border-top: 1px --fg`（y 293，跨 entry 连续）；单元格填满 143.1×55 px 盒。

`t3` —— 两层表头（`price/retail`、`price/list`），`rules: [outer-vertical, inner-horizontal]`：容器 `border-left/right: 2px`（`--fg`）；group 层 `border-bottom: 1px`（y 349+47），叶子层 `border-bottom: 2px`（y 406+48）；表头宽 250 px = 轨道 120+120+间隙 10。

`w1` —— `dir: col`、`wrap: wrap-reverse`、`rules: [outer-horizontal, inner-horizontal]`、两层表头：entry 在前，表头在 y 120..225，叶子层在上（`border-top: 2px --fg`）、group 层在下（`border-top: 1px`）；第二行 `border-top: 1px`；容器顶/底 2 px（`--fg`）。

`w2` —— `dir: row`、`wrap: wrap-reverse`、`rules: [outer-vertical, inner-vertical]`：entry 在左，表头在 x 424.7..494，叶子层在左（`border-left: 2px --fg`）、group 在右（`border-left: 1px`）；第二 entry `border-left: 1px`；容器左/右 2 px（`--fg`）。

组合：`w3` `rules: [outer-horizontal]` → 只有容器顶/底 2 px（`--fg`），没有表头/行/单元格线；`w4` `rules: [inner-vertical]`（col）→ 只有 `::before` 竖线，没有表头线；`w5` `rules: [inner-vertical]`（row）→ 表头 `border-right: 2px` + 第二 entry `border-left: 1px`；`t4` 无线 → 所有边框为 0 且无 `::before`。反向 dir（`col-reverse`、`row-reverse`）把表头放到下/右，强线落在朝表体的一边（`border-top: 2px` / `border-left: 2px`）。控制台零错误；`FAILED: none`。
