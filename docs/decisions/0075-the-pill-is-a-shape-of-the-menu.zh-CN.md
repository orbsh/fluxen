# 0075 — 胶囊是菜单的一种形状，不是第二个菜单

状态：**Accepted**（2026-12-17）。

## 问题

表单有时想把"从 N 个词里选一个"画成一个带滑动滑块的胶囊（segmented control），而不是一列行或一排按钮：所有候选同时可见，恰有一个被标记，标记会移动。词汇里已有两个相关控件——`input kind: bool` 是复选框，`picker kind: bool` 是布尔开关，`picker` 菜单从 `candidates` 或 `options` 槽选一个字符串键。把胶囊做成第二个 picker kind 或新节点，会得到两个语义完全相同的名字：同样的候选来源、同样的单键值、同样的 `source` / reset / loom 出口。ADR 0050 的分界在领域——`input` 的 kind 是一种行为的几种外观，`picker` 的 kind 是各有领域（区间、布尔、颜色、词表）的组件——而带 N 个词选项的胶囊与菜单同属词表领域。

## 决定

`picker` 在菜单上增加一个可选属性：`attrs.pill: bool`（ADR 0075）。

- 它是**菜单的一种形状**，不是 kind：`kind` 仍为缺席或 `text` / `{type: text, candidates}`；行仍来自非空 `candidates`，否则 `options` 列表槽；选中值仍是一个键（同一套 `keys_of` / `pack`，打包一个字符串）。
- 胶囊单选、常显。矛盾声明在 `stage/src/proto.rs` 的 `pill_conflict` 里加载期拒绝：`pill: true` 配 `multiple: true`、配 `expand: true`、配纵向 `dir`（`col` / `col-reverse`），或配非菜单 kind（滑杆、开关、颜色）。绕过 proto 的帧仍按单选胶囊绘制；矛盾由加载器点名。
- 点击已选中的段是空操作（不发）。点击另一段替换选择，并像菜单行一样以 `Emit::IMMEDIATE` 经外层 loom 发出。
- 画法：一条 `.picker-pill` 轨道（等宽网格列），`.picker-pill-thumb` 用 `--pill-at` / `--pill-count` 自定义属性跟随 `chosen`，`.picker-pill-seg` 按钮的 `selected` 类与 `aria-checked` 跟随同一信号。段与滑块是稳定节点，所以滑块用 CSS `transform` 过渡移动，而不是每次点击重建轨道。没有行时胶囊不画（`.pill-empty`）。滑动与颜色过渡读 `--pill-duration`（`var(--motion-duration)`，180ms）与 `--pill-easing`（`var(--motion-easing)`，ease），与悬停特质同一套自定义属性模式，宿主类可以调整；`prefers-reduced-motion: reduce` 下时长降到 0.01ms。颜色只用语义令牌（`--primary`、`--on-primary`、`--wash`、`--line`、`--fg`）；手绘皮肤仍走通常的 `rough::drawn_border` 图层。
- 不新增 Accrete 变体，不新增 `PickerKind`，不改 `input`。

## 后果

- 文档和对话称它为菜单的胶囊/分段形状；菜单只有一个概念、四个属性（`expand`、`dir`、`multiple`、`pill`），`pill` 与前三者互斥。
- 消费者写 `attrs: {pill: true}` 加 `kind: {type: text, candidates: [...]}`（或绑定 `options`）；旧帧不变，线字段是增量。
- 各段等宽（网格列）；某个词特别长时是整个控件变宽而不是某一段变宽，这样滑块几何保持精确（`width: (100% − padding) / count`）。
- 未来若要多选胶囊或可折叠胶囊，需要各自的决定；本文不写它们，加载期拒绝保证帧不会静默拿到其中之一。

## 明确不采用

- **新增 `picker kind`（如 `segment` / `capsule`）**：重复菜单的候选、值和出口语义，把词表领域拆成两个 kind；被 ADR 0050 的判据否掉。
- **新 Accrete 节点或 `input kind`**：胶囊带有候选词表和朝向，`input` 明确不携带这些；新节点等于重写一遍 `picker`。
- **只靠皮肤/CSS 类**：类可以把它画成胶囊，但表达不了形状契约（单选、不折叠、常显）和加载期拒绝；属性是声明，皮肤负责画。
