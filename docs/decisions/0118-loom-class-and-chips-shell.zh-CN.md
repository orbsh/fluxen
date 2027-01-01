# 0118 — loom 的基础类名是 `loom`；`chips` 壳统一管理内部组件的框

状态：**Accepted**（2027-01-01，已实现）。

## 背景

`loom` 的组件词区仍发旧基础类 `case`（ADR 0091 保留了 wire marker `--loom--`，旧的 base noun 也一直留着；ADR 0093 的词表写作 `loom` 基础名 `case`）。这个名称是 frame 节点改叫 `frame` 之前的遗留：`component.css` 用 `.case` 选 loom 根，而 loom 的辅助类早已统一叫 `loom-*`（`loom-tail`、`loom-add`、`loom-remove`）。页面想写最自然的 `.loom` 选择器选不到 loom，角色列表要的胶囊/chip 壳也只能绕开旧名。

另外，有形的 loom（`attrs.box: true`）只画自己的边框和 0.75rem 内边距；内部 `chips`/`button`/`tag` 仍各自带边框，看起来是框里套框。需要的是一个紧贴内层组件的单层边框，外加可选的胶囊形态。

## 决定

1. **loom 根的组件基础类改为 `loom`**（DOM class 列表里的 `.loom`），取代旧的 `case` 组件词。`component.css` 选择器和 `trait.css` 的 `grow` 注释都用 `.loom`；`loom.rs` 发 `loom` 而不是 `case`；当前文档/llms 和测试同步。不改 wire、schema 或协议。
2. **`.loom.chips` 是 `component.css` 里的紧凑外壳。** 外层 loom 独占边框、背景、圆角、内边距和间距（`--chips-pad: 2px`、`--chips-gap: 2px`、`--chips-radius: var(--round, 7px)`）；直接子节点 `.chips`、`.button`、`.tag`（包括包在 `.loom-removable` 里的）去掉自己的边框/背景/阴影，继承内层圆角，紧贴排列；`.loom.chips .chip + .chip` 去掉分隔线。`overflow: visible` 让可删的 `×` 能伸到边缘外；包在 `.loom-removable` 里的可删项用 `--chips-item-bg`（`var(--bg)`）画内层胶囊。picker 的子菜单指示 `.picker-caret` 同样按扁平 chrome 处理，只在 hover/focus 时给 wash。
3. **`.loom.chips.round`** 把 `--chips-radius` 和 `--chips-item-radius` 都设为 `999px`，并略收紧横向内边距：外壳和内部项合成一个大圆角胶囊。
4. 外壳放 `component.css`，不放 `trait.css`（那里不能出现组件选择器）；`core.css` 已经不存在（ADR 0095 改名）。选择器限定在 `.loom` 下，避免和已有的 `.chips` 显示节点类冲突。

## 为什么不

- **保留 `.case`，只给 `.loom.chips` 增加兼容**：继续留一个不再指任何东西的旧名词，与 `loom-*` 辅助类名不一致，也留下两种选 loom 的方式。
- **把外壳放 `trait.css`**：trait 选择器不能命名组件；`.loom.chips` 依赖 loom 根和内部组件。
- **直接写裸 `.chips` / `.chips.round`**：会和 `chips` 节点自己的类冲突；带外部 `chips` 类的 loom 也会命中基础 `.chips` 规则，所以覆盖规则限定为 `.loom.chips`。

## 结果

- loom 的 DOM class 变成 `--loom-- loom _ flex ... __ ...`；下游样式里的 `.case` 应改为 `.loom`（当前仓除 fluxen 自己的样式表外没有这种选择器）。
- 页面可以在 loom 上写 `classes=["chips"]` 或 `["chips","round"]`；内部 chips/按钮/tag 变成外壳里的裸项。
