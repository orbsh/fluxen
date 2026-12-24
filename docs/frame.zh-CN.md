# Frame：内容、head/body、open 状态与 place

`frame` 是唯一的内容/区域节点（ADR 0089）。它吸收了 `panel`：边框带标签的字段壳、折叠时只显示一行摘要的 disclosure、popup、drawer 和模态，都是同一个节点配上不同的可选部件。

## 节点

- **body** —— `children` 是默认 body；`source` 是数据树槽，槽里有节点时替换 body（ADR 0067）。head 不会被 `source` 替换。
- **head** —— 可选，一个始终可见的节点。可以是一行摘要、触发器或字段标签；`open` 隐藏 body 时它仍显示。
- **open** —— 可选，显式的 body 显隐状态，绝不由 body 槽是否为空推导。三种形态：
  - `open: true` / `open: false` —— 固定显示 / 固定隐藏，没有开关；`open` 缺席表示始终显示（普通 frame）。
  - `open: {toggle: false|true}` —— 本地开关及初始状态；点击 head 翻转。
  - `open: {slot: "name", scope?, path?}` —— 布尔读通道；`true` 显示 body，`false`、空或不存在隐藏。打开由生产者写槽，关闭由 Esc、点击外部、dismiss 或适用时的 head 按下清空槽。
- **place** —— `attrs.place: inline | anchor | viewport`，默认 `inline`。
  - `inline`：body 在流内位于 head 下；`open` 控制显隐。`open` 为 toggle 时就是折叠组件；为槽绑定时是流内条件区域。有 head 时，`attrs.head_pos: {h, v}` 把 head 贴在 body 边框的该点上（`{h: left, v: top}` = 左上角）而不是留在正常流里（ADR 0097）。
  - `anchor`：head 在流内，body 锚定在其旁的顶层浮层。需要 head 和有状态的 `open`。`attrs.direction` 是两轴 `Spot`，摆 body 相对 head 的位置；默认 `{h: left, v: bottom}`（下方、起始对齐）。
  - `viewport`：body 覆盖视口。配 `{toggle: …}` 是抽屉（head 为触发器，`direction` 选边）；配 `{slot: …}` 是模态（head 可选，存在时留在流内但不交互，`dismiss` 清空槽，`pos`/`width` 生效）。
- frame attrs 同时携带 `direction`、`head_pos`、`dismiss`、`width` 以及展平的 `pos`（原 panel attrs）。`direction` 是两轴 `Spot`（`h: left|center|right`、`v: top|center|bottom`），用于锚定 body 或视口抽屉边；没有 `U|D|L|R` 拼写（ADR 0097）。

没有 `panel` 节点，也没有 `shown` 通道。`source`（内容）和 `open`（状态）是同一个 frame 上两个有名字的读通道；ADR 0065 约束的是每个通道名一个地址（`input`/`upload`/`picker`/`addon` 已经有同样的双通道形态）。

## 显隐不是内容

body 槽为空是完全合法的内容（零行列表、空文本）；隐藏区域是状态，不是“body 为空”的技巧：

- `source` 槽为空时，只要 `open: true`（或缺席），body 仍然显示；
- body 非空时，`open` 为 false 仍然隐藏。

## 示例

字段壳（边框上带标签，始终显示）：

```yaml
type: frame
attrs:
  class: [field-float]
head:
  type: text
  attrs: {format: plain, class: [field-float-label]}
  source: {default: "邮箱"}
children:
  - type: input
    tag: email
    kind: text
  - type: text
    attrs: {format: plain, class: [field-hint, error]}
    source: {slot: error_email}
```

折叠组件（折叠时只显示 head 一行；展开时显示 head 和全部 body）：

```yaml
type: frame
head:
  type: text
  source: {default: "高级设置"}
open: {toggle: false}
children:
  - {...}
```

绑定布尔槽的 popup（自动补全）：

```yaml
type: frame
attrs: {place: anchor, direction: {h: left, v: bottom}, dismiss: true}
open: {slot: compose.menu, scope: remote}
head:
  type: input
  tag: q
  emit: {debounce: 250}
children:
  - type: frame
    attrs: {class: [pad-x-sm, pad-y-sm]}
    children: [...]
```

模态：

```yaml
type: frame
id: login_layer
attrs: {place: viewport, dismiss: true}
open: {slot: login_modal, scope: local}
children:
  - type: loom
    sink: {dest: login}
    children: [...]
```

## 关闭时 body 的生命周期

body 关闭时保持挂载，只是隐藏（`display: none` / 离开顶层）；不卸载。折叠再展开保留草稿、滚动位置、焦点和局部状态；隐藏期间槽写入继续更新 body，展开时看到最新值。

## 普通 frame 付出的代价

最常用的 frame（无 `head`、无 `open`、`place` 为 `inline`）仍走 `frame.rs` 的未改动路径：DOM（`div.frame …`）、类、source/children 和拖放/sink 都相同。新模型只增加可选字段（`head`、`open`，以及搬进 `FrameAttr` 的原 panel attrs）；只有出现 `head`、`open` 或 `place != inline` 时才进入 `area.rs`。普通 frame 的声明复杂度不变；运行时多一次选项判断，而折叠/浮层把一个 `panel` 加内部 `frame` 合并成一个节点。

## 相关

- [forms](forms.md) —— 字段 kind 与字段壳组合
- [data areas](data-areas.md) —— 各种容器画什么
- [loom](loom.md) —— 字段和发送出口
- ADR 0089 —— 本模型；ADR 0030 —— 退役的 panel 模型
