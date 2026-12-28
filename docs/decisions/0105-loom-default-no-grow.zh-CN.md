# 0105 — loom 默认按内容定宽；grow 需要显式声明

状态：**Accepted**（2026-12-25，已实现）。无 wire/schema 变化（协议 18）。

## 背景

loom 画一个 `display: flex` 的 `div`，让字段和按钮排成一行；但 loom 是交互作用域，不是布局容器。
它借用了 `.flex` 的 `flex: 1 0 auto`，于是作为父级横排的 flex item 时也会抢剩余空间——消息 footer
里的两个小动作 loom 就是这样吸走整行空余宽度、把 AI 说明推来推去。考虑过移除 wrapper 或把它合并到
子节点，但都否掉了：wrapper 是 CSS 标记（`--loom-- case`）、DOM 分组和调试把手；交互本来就在
`Ctx.loom` 和 button/input 的监听器上，去掉它只少一个元素、不减少响应式工作，没有明显性能收益。
合并到子节点也不通用：零个/多个子节点、组件根类语法（`--loom--` 与 `--button--`）、id 冲突和
布局语义都会打架。

## 决定

1. **loom 默认是 `flex: 0 0 auto`。** `component.css` 给 `:where(.case)` 设 `flex: 0 0 auto`；它
   在 trait.css 之后且零 specificity，只覆盖 loom 根节点对 `.flex` 简写的继承。其它 `.flex` 容器
   （frame、tiles）仍是 `1 0 auto`。
2. **`grow` 是显式开关。** `trait.css` 在 `nogrow` 之后加 `&.grow, & > ._grow { flex-grow: 1; }`；
   需要让 loom 在父级横排里占剩余宽度时，在 `attrs.class: [grow]` 里声明。布局盒子想保持不增长仍可
   使用 `nogrow`。
3. **内层增长不会向上传递。** flex 增长只作用于所属格式化上下文的剩余空间：子元素的 `flex-grow`
   只能在 loom 已经拿到宽度后分配 loom 内部的剩余空间。loom 自身 `flex-grow: 0` 时从父级拿不到
   空余宽度，内层子元素再 grow 也不能把 loom 撑大；开关必须加在 loom 自己身上。
4. **不移除 DOM，也不把属性合并到子节点。** wrapper 仍保留：它承载类标记、id、rough border 层和
   子节点挂载点；`Ctx.loom` 仍是唯一的交互查找通道。
5. **内部控件正确收缩。** `:where(.case)` 同时加 `min-width: 0`；loom 的直接字段子节点
   （`:where(.case) > .input > input/textarea`）加 `flex: 1 1 0; width: 0; min-width: 0`；直接
   `.button` 加 `flex: 0 0 auto`。缺少这些规则时，窄 grid/flex 单元里的 loom 会被字段固有宽度
   撑出单元，并把按钮挤成零宽。

## 结果

- 依赖 loom 吸收剩余宽度的现有布局要显式加 `grow`（例如横向 frame 里的单个输入框 loom）。
- reSKILL 的 footer 动作 loom 不再需要 `nogrow`；包住它们的 frame 继续保留 `nogrow`。
- 纯 CSS 改动：不改 `Accrete`、schema、SDK、协议版本或解码器。补 CSS 单测和浏览器检查（默认不增长 /
  `grow` 恢复增长），更新下游时审计依赖 loom 增长的布局。
