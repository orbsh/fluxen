# 0099 — tiles 线上轴：overflow、header side、follow

状态：**Accepted**（2026-12-24）。把 ADR 0098 的模型落成具体字段。由 ADR 0100 修订（内置窗口指示器），由 ADR 0110 修订（tiles 沿流向自动滚动）。协议 17：本 ADR 最初以协议 15 落地，换轴值叫 `rotate`；发版前改名为 `stack`（协议 16 是指示器那一轮，17 是改名），不留 `rotate` 别名。

## 背景

ADR 0098 把溢出拆成正交轴，具体线上名字留给后续 ADR。旧的 `TilesAttr.wrap` 同时承载了两件不同的事：一维换行，以及二维表头在哪一侧（`wrap-reverse` 把表头移到下/右）。`min_column` 是一个临时的一维卡片墙字段，跟随尾部是 `window` 缺席时的隐式副作用。本 ADR 让这些字段直接说出自己的意思。

## 决定

1. **用 `overflow` 取代 `wrap`。** `TilesAttr.overflow` 是闭枚举：

       wrap | wrap-reverse | grow | stack

   - `wrap`——交叉轴扩展（增加行）；`wrap-reverse` 反转这些行。
   - `grow`——主轴扩展：不换行，布局保持一条线并沿主轴继续变大；更大的范围怎么露出来由宿主/父容器的滚动或裁剪 trait 决定。
   - `stack`——换轴扩展。当前用于 `dir` 为 `row` 或 `row-reverse` 的一维列表：tile 的 inline 尺寸低于 CSS 断点时（本轮默认 `24rem`，写在 `component.css`），直接子项各占一整行，沿另一根轴堆叠。`dir` 为 `col*` 的 `stack` 在加载时被拒。
   - 缺席时默认值是 `grow`（两种形状都是）：列表不特别声明时沿主轴增长。一维列表需要增加交叉轴行时显式写 `wrap`。二维网格只接受 `overflow: grow`（或缺席）；`wrap`、`wrap-reverse`、`stack` 在加载时被拒，因为 entry 已经横跨整条轨道。旧的 `attrs.wrap` 键退役，加载时拒绝并在错误里写出替代拼法。

2. **`min_column` 是交叉轴 wrap 的参数，不是溢出模式。** 它仍是 `TilesAttr.min_column`（一个 CSS 长度），但只对一维列表有效，且要求 `overflow` 为 `wrap`、`dir` 缺席或为 `row`。它把这个 wrap 变成等宽列卡片墙（`repeat(auto-fill, minmax(min(value, 100%), 1fr))`）；渲染器发自己的词 `wall` 和共享 trait `grid`，不再发 `flex`/`wrap`。与 `fields`、非 `row` 的 `dir`、或除 `wrap` 外的 `overflow` 同现会被拒。

3. **表头在哪一侧是自己的字段。** `Header.side: start | end`（默认 `start`，缺席不上线）把表头放在字段轴的起始/末端。`wrap-reverse` 不再移动表头；二维网格里 `wrap` 根本不是几何模式。渲染器在 `side: end` 时发自己的词 `head-end`；`component.css` 用 `head-end` 而不是 `wrap-reverse` 来移动表头并翻转表头各层。现有 `dir: *-reverse` 的行为继续归 `dir`。

4. **容量和推进保留原名。** `window: {size: N}` 仍是容量轴（缺席时全部条目；N 个按条目 key 的连续块；`N = 1` 是单块/轮播情况，`N > 1` 是多块窗口）。`step: {timer: ms} | {slot: name}` 仍是推进轴，必须有 window；它说谁移动窗口，不说窗口多大。已经分开的词不花这次线上改名。

5. **跟随尾部变成明确的自动策略。** `TilesAttr.follow: Option<bool>`（缺席表示 `true`，不上线）控制原先在 `window` 缺席时自动运行的尾部跟随。`follow: false` 关闭它。它只在没有窗口、且元素确实是滚动视口时生效；不绑在溢出几何上。`step.timer` 仍是自动轮播推进（窗口 + 推进），`rot` 仍是一维列表 `window = 1` 的呈现词，不是独立的溢出入枚举值。

   **修订（2027-01-01）：** 新挂载的跟随视口从尾部开始（`atTail = true`），页面重绘替换列表时（例如聊天侧栏切换会话）直接落到底部，而不是从 `scrollTop = 0` 初始化后把新列表当成「读者离开了尾部」。已挂载视口内的更新（追加、增长、单行替换）仍保留读者的滚动位置。

6. **状态显示本轮留在线上格式之外。** `tiles` 不新增滚动条或指示器/箭头字段：滚动条归 CSS 与页面/宿主 UI，当前 tiles 也没有画分页指示器的功能。ADR 0110 修订：`tiles` 按自身流向自动拥有滚动视口，不需要额外的 `.scrolly` / `.scrollx` 类；`overflow` 仍只表示几何溢出。

   **修订（2026-12-24，ADR 0100）：** 带窗口的 `tiles` 现在增加可选的 `indicator:
   top|bottom|left|right` 字段并画内置分页圆点；滚动视口仍用原生滚动条，对外状态发布仍在线上格式之外。

7. **线上与迁移。** `TilesAttr` 增加 `overflow`、`follow` 和 `Header.side`（都是可选；默认缺席）；删除 `wrap`。`content::PROTOCOL_VERSION` 14 → 15。DevTools 解码 wasm、schema、SDK 和下游 schema 拷贝同轮重建。示例迁移：`22.directions.yaml` 的 `wrap: nowrap` → `overflow: grow`、`wrap: wrap-reverse` → `overflow: wrap-reverse`；`32.tiles-wall.yaml` 在 `min_column` 旁显式写 `overflow: wrap`。文档和 `llms` 使用新名字。

8. **分派表：矛盾组合在加载时直接报错。** 允许的组合写死如下（绕过 stage 的直接帧仍由渲染器警告并回退）：

   | 字段 / 条件 | 允许 | 加载时拒绝 |
   | --- | --- | --- |
   | `fields` + 数据形状 | 二维网格（`entry` 行、字段轨道） | `fields: []` 视为缺席 |
   | d1 的 `overflow` | `wrap`、`wrap-reverse`、`grow`、`stack`（缺席 = `grow`） | `stack` 但 `dir` 不是 `row` / `row-reverse` |
   | d2 的 `overflow` | 缺席或 `grow` | `wrap`、`wrap-reverse`、`stack` |
   | `min_column` | d1 + `overflow: wrap` + `dir` 缺席/`row` | `fields`、非 `row` 的 `dir`、其他或缺席的 `overflow`、空串 |
   | `header` / `rules` | d2 且有非空 `fields` | d1（无字段）、有 header 无 fields、有 rules 无 fields |
   | `header.side` | `start` / `end` 且有 header | 其他值（解码拒绝）、无 header 却写 side |
   | `window` | 缺席，或 `{size: N}`，N ≥ 1 | `size: 0` 解码拒绝 |
   | `step` | `{timer}` 或 `{slot}` 且带 `window` | 没有 `window` 的 `step` |
   | `follow` | 只能在没有 `window` 时写；缺席 = `true` | 有 `window` 却显式写 `follow` |
   | `overflow` + `window` | 独立：几何与容量可以组合 | — |
   | `indicator` | 缺席/bottom/top/left/right，且带 `window` | 无 `window` 的任何值、未知词 |
   | `rot` token | 派生：d1 上 `window: {size: 1}` | 不是线上字段 |

### 否决的方案

- **保留 `wrap` 同时加 `overflow`。** 同一条几何轴出现两种说法；旧键还继续背着二维表头侧翻的含义。
- **单独加一个 `wall` 溢出值。** 卡片墙就是带等宽列参数的 `wrap` 交叉轴排布；`min_column` 保持为那个参数，不是第四种溢出模式。
- **让 `step` 按页/块移动而不是按 key。** 那是另一种推进单位；当前槽式已经直接给首 key，定时器每 tick 移一个 key，这里不发明额外的步长。
- **现在就加 `indicator` / `scrollbar` 字段。** 背后没有 tiles 渲染行为；状态显示继续归 CSS/宿主表面。
- **继续让跟随尾部隐式生效。** 它把自动策略绑在 `window` 缺席上，而且无法关掉一个滚动列表的跟随。

## 后果

- `attrs.wrap` 不再解码；项目迁移 `wrap: wrap` → `overflow: wrap`（一维可省），`wrap: nowrap` → `overflow: grow`，`wrap: wrap-reverse` → `overflow: wrap-reverse`（二维被移到另一侧时用 `header.side: end`）。
- 协议 15 改变 `TilesAttr` schema 与 accrete 线上形状；内置示例和下游 schema/SDK 拷贝一起迁移。
- stack 的 CSS 断点本轮固定为 `24rem`；页面可以在自己的样式表覆盖规则。若以后把阈值变成参数，仍以分类模型为准。
- 没有 window 的 `tiles` 现在可以通过 `follow: false` 关闭尾部跟随；现有帧默认继续跟随。
