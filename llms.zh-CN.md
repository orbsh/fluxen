# Fluxen 组件使用说明（给 AI 编写者）

本文件面向为 Fluxen **编写帧**的人（不管你是人还是模型）——即产生 UI 状态变化的 agent。它是 Accrete 节点词表、承载节点的动作，以及让一帧正确渲染的规则的实用参考。设计理由在 `docs/decisions/`；可运行示例在 `examples/yaml/`；精确的 JSON Schema 用 `cargo run -p stage -- schema` 获取。

## 1. 什么是帧

一帧下行数据是一个有序动作列表（JSON 数组，或承载同一列表的 `acc` 二进制帧），没有外层信封：

```json
[{"action": "set", "slot": "intro", "data": {"type": "text", "slot": {"value": {"default": "hello"}}}}]
```

所有动作：

| action | fields | 含义 |
|:--|:--|:--|
| `create` | `slot: ""`、`data: <node>` | 替换布局根（整个页面骨架） |
| `set` | `slot`、`data` | 写入整个槽；载荷形状决定表：`{type: ...}` = 一个节点（数据表），`[{type: ...}]` = 列表行，`[]` = 空列表（占位），`null`/缺省 = 从所有表中删掉该名字（容器重新显示其 `children`） |
| `append` | `slot`、`data`（一行或行数组）、`position?`、`path?` | 向列表槽添加行；`data.id` 是行的身份标识；重复 id 会被拒绝；`position` 0 = 末尾（默认），`+n` 从尾部数，`-n` 从头部数；可选 `path` 指向父前缀（ADR 0116） |
| `remove` | `slot`、`id`、`path?` | 按 `id` 删掉一行；可选 `path` 父前缀 |
| `move` | `slot`、`id`、`position`、`path?` | 在不重建该行的前提下调整它在列表中的位置；`position` 在把该行抽走后计算；可选 `path` 父前缀 |
| `fill` | `slot`、`path?`、`data`、`token?` | 原子替换 `path + "/"` 严格之下的行（路径 id）；`path` 所在行和兄弟行保留；外来/重复 id 在切换前拒绝；带 `token` 时只有匹配最新 ask 才生效（ADR 0116） |
| `patch` | `slot`、`id?`、`path`、`op`、`value` | 用 JSON Pointer（RFC 6901）修改一个值；`op`：`replace`（默认）或 `append`（字符串拼接 / 数组追加）；`slot: ""` 指向布局根，`id` 指向该列表行，否则指向命名数据槽；`path` 使用 serde 的 wire 字段名 |
| `tmpl` | `name`、`params?`、`data` | 注册模板；body 带 `type` 是节点树（由 `stamp` 节点实例化），带 `action` 是 op 模板（由 `stamp` 动作实例化）；`data` 里的 `"$name"` 值整体替换。页面也可以在首帧前用 `mountFluxen(el, {templates: URL | URL[]})` 预加载同一份定义（ADR 0102；JSON 单项、数组或 `{templates: [...]}`；裸 `mount` 接收已经加载好的定义） |
| `stamp` | `name`、`data`（一份参数 map 或 map 数组） | 在动作列表的当前位置实例化注册的 op 模板：一份 map → 一条动作，数组 → 一批，按线上顺序 splice |
| `empty` | — | 空操作 |

经验规则：

- `create` 只替换布局根；数据槽/列表槽保留。
- Patch 只能修改节点 wire 形状里已经存在的键；它可以替换整个节点（variant 可以改变），但不能创建缺失的键或越界的数组下标。
- 向已有节点流式写入文本：`patch`，`slot` = 数据槽名，`path` 例如 `/slot/value/default`，`op: "append"`。流式写入行：对列表槽用 `append`。
- 一个数据槽是单值的：同一批里两次 `set` 同一槽只有最后一次可见。
- 页面上行的形态是 `{dest, id?, data}`，`dest` 是发出节点 `dest` map 某项的 `name`（例如 `dest.value.name`，有形 loom 的 × 是 `dest.remove.name`），`id` 是发出节点的 `id`。

## 2. 节点形状

每个节点是一个带 `"type"` 的对象，并且只带该类型声明的字段：

```yaml
type: text
id: greeting            # 可选，在可寻址的列表里唯一；"" = 无身份
attrs: {...}            # 类型专属属性（见下文）
slot: {value: {...}}    # 按名字的读通道（值从哪里来）
dest: {value: {...}}    # 按事件名的写通道（交互往哪里去）
children: [{...}, ...]  # 内容树 / 默认项 / 标签节点（按类型而定）
```

### 读通道 —— `slot` map（ADR 0117）

```yaml
slot:
  value: {name: intro}             # 具名槽读取；槽被写入时重渲染
  options: {name: rows}            # 其它按名字的通道：options/data/updates/view/open/placeholder
  placeholder: {default: "type here"}  # 字面量回退（不读槽）
  local: {name: chan, scope: local, path: "$.data"}  # local 读 vals 表；scope: remote（默认）|local|both
```

一个节点可以同时绑定多个通道；`slot` 里每个 key 是独立通道
（`input` = `value` + `placeholder`，`picker` = `value` + `options`，`chart`/`addon` = `data` +
`updates`，`frame` = `value` + `open`）。

每个 `SlotBind` 接受 `name`（槽名）、`scope`（默认 `remote` / `local` / `both`）、`path`（数据路径/模板）和 `default`（槽为空时的字面量；容器上不允许）。通道键按节点类型固定：承载值的节点用 `value`，picker/tag 用 `options`，input/upload 用 `placeholder`，chart/addon 用 `data`/`updates`，tiles 用 `view`，frame 用 `open`，loom 的 `slot.value` 是它的本地对象填充。带具名通道的节点会在该槽被写入时自行重渲染。容器用 `children` 作为默认内容。

### 写通道 —— `dest` map（ADR 0117）

```yaml
dest:
  value: {name: chat.send}         # 事件发往的路由（真正发送时必填）
  value: {name: local.only, scope: local, merge: true}  # local 写 vals；both/remote 按声明
  remove: {name: form.remove}      # 有形 loom 的 × 事件；键是事件名，载荷只有参数
```

字段（`input`、`picker`、`upload`）自己没有 `dest`。出口归外层 `loom` 所有：字段带 `tag`（打包对象里的名字），由 loom 打包并发送它们。其它节点用 `dest` 键作事件名：`value`（旧的 sink）、tree 模式 tiles 的 `move`/`delete`/`check`、动态 picker 的 `query`/`load`/`pick`、有形 loom 暂存区的 `remove`/`add`。载荷数据只带参数，不再包一层 `op`。

## 3. 不是 HTML：用节点、槽和动作，不用标签和属性

fluxen 的帧不是 DOM 树。渲染器画的是带 CSS class 的普通盒子；它从不生成 `table`/`thead`/`tr`/`td`/`th`、`form`、`select`，也不生成带 `name` 的浏览器表单 `input`。不要把 HTML 结构一个标签一个标签地翻译成节点——把**行为**翻译成槽、字段和 loom。如果你熟悉 HTML，下面是映射关系（每一行都是真实的概念差异，不只是换个标签名）：

| HTML 直觉 | 在 fluxen 里 | 关键差异 |
|:--|:--|:--|
| `<table>`、`<thead>`、`<tbody>`、`<tr>`、`<td>`、`<th>` | `tiles` 配 `attrs.fields`（二维网格），数据来自 `entry` 行的列表槽；表头单元格带 `attrs.header.role` | 完全没有 table 标签：单元格是块，字段是 `entry` 里按 `attrs.role` 命名的子节点的投影，表头层由 `fields[].key` 生成；没有 `colspan`/`rowspan`——层级行用嵌套的 `entry` 子节点表达，两层表头用 `group/leaf` 键表示分组。样式靠 class/selector，不靠 UA 的 table 规则。 |
| `<form action="/x" method="post">` | `loom` 配 `dest: {value: {name: 路由}}`，内部字段各自带 `tag` | 没有 form 元素、URL、method 或原生 submit 事件。`dest.value.name` 是上行地址；`tag` 是字段在打包对象里的键；loom 拥有何时发送（`attrs.submit`）、发送后是否 reset、能发几次（`sends`）。 |
| `<input name>` / `<textarea>` / `<select>` / `<input type=file>` | `input` / `picker` / `upload` 字段 | 字段没有 `dest`，没有自己的上行；它有 `tag`（选择加入某个 loom）、`slot.value`（显示什么）和 `attrs.kind`（是什么控制件）。没有 `name`——loom 的打包对象用 `tag` 作为键。 |
| `<button type="submit">` | `button` 节点 | 它提交最近的外层 `loom`，前提是该 loom 的 `attrs.submit` 包含 `button`；不在这种 loom 里它什么都不画。`input` 的 `kind: button/submit` 只是原始 input 元素类型，不是表单提交机制。 |
| `<ul><li>` / 卡片墙 | 不带 `attrs.fields` 的 `tiles`（节点的一维列表） | 项来自列表槽，用行的 `id` 作键（否则回退 `#index`）；没有 `li` 元素，用 `roles` 模板按 `role` 复用。 |
| AJAX 表单 + JSON POST | 一次 `loom` 提交 → 一个 Outflow `{dest, id?, data}` | 数据是一个打包 JSON 对象 `{tag: value, ...}`；带 `tag` 的嵌套 loom 贡献一个键，值为它自己的对象；`flatten: true` 把直属子 loom 的键拉进同一个作用域（一层）。 |

两个容易犯的思维错误：(1) 动态值是槽（`slot.value`），不是你去改写的 DOM 节点——把内容放进槽并 patch/append 槽，而不是改元素；(2) 交互出口属于容器（字段归 `loom`，一次性事件归 frame/button/tree 的 `dest`），从不属于单个输入控件。

## 4. 组件

### 容器

**`frame`** —— 通用盒子；也是数据区域。

```yaml
type: frame
attrs:
  class: [box, is-card, pad-x-md, pad-y-md, gap, flex, col]
  grid: {grid-template-columns: "repeat(3, minmax(0, 1fr))"}   # 切换为 display:grid
  style: {"width": "100%"}                                     # 内联样式，非必要避免
  horizontal: true                                             # 去掉自动加的 .col
  draggable: {tag: card}                                       # 拖动源
  accept: {tag: card}                                          # 投放目标（需要 dest）
slot: {value: {name: main}}                                    # 非空时画该节点而非 children
dest: {value: {name: moved}}                                   # 投放落点的上行
children: [...]                                                # 默认内容
```

**`frame` 的 head、open 与 place（ADR 0089）** —— 同一个 frame 也组成折叠、popup、drawer、模态和字段壳；没有 `panel` 节点：

```yaml
type: frame
attrs:
  place: viewport        # inline（默认） | anchor | viewport
  direction: {h: left, v: bottom}  # 两轴 Spot（h: left|center|right，v: top|center|bottom）；锚定 body 或抽屉边；默认：anchor {h: left, v: bottom}，drawer {h: left, v: center}
  head_pos: {h: left, v: top}      # 仅 inline：把 head 贴在 body 边框该点上；缺席 = 正常流
  dismiss: true          # 点击外部 / 遮罩 / Esc 关闭浮层
  resize: {edge: top, min: 120, max: 360}  # 可选：浏览器本地边缘调整尺寸（ADR 0113）；默认 top，最小 24
  width: 24rem           # 抽屉 body 宽度
  left: 1rem             # 视口角落位置（展平 PositionAttr）
head: {...}              # 可选，始终可见的 head：摘要行、触发器或字段标签
slot: {open: {name: login_modal, scope: local}}   # 绑定 open 状态；静态 attrs.open: true/false 固定或 {toggle: false|true}
children: [...]          # body 默认内容；slot.value 非空时替换 body，绝不替换 head
```

- `open` 是显式的，绝不由 `slot.value` 是否为空推导。`attrs.open: true` 显示 body，`false`/空隐藏；`attrs.open: {toggle: false|true}` 是本地开关，绑定的 `slot.open` 由生产方写入控制开合；空 body 仍是合法内容。
- `inline` + `attrs.open: {toggle: …}` 是折叠组件：折叠只显示 head 一行，展开显示 head + 全部 body；`inline` + `slot.open` 是流内条件区域，不需要 head。
- `anchor` 需要 head 和有状态的 `open`（`slot.open` 或 `attrs.open: {toggle}`）：body 在顶层浮在 head 旁；槽绑定由生产者写入打开，Esc/外部/按 head 清空槽关闭。
- `viewport` + `attrs.open: {toggle: …}` 是抽屉（head 为触发器，`direction` 为边）；`viewport` + `slot.open` 是模态（head 可选，`dismiss` 清空槽）。
- `direction` 是两轴 `Spot`：`{h: left|center|right, v: top|center|bottom}`（九种位置：四角、四边中点、中心）。没有 `U|D|L|R` 拼写；一维消费者只读自己那根轴。`head_pos` 用同一个 spot 把 inline head 贴在 body 边框上（`{h: left, v: top}` = 左上角）；缺席时 head 留在正常流。anchor body 角位和 viewport 抽屉边都用 `direction`（ADR 0097）。
- 关闭时 body 保持挂载，只隐藏不卸载：草稿、滚动和焦点在折叠/重开后保留。
- `slot.value` 和 `slot.open` 是同一个 frame 上的两个具名读通道（ADR 0065/0117）；普通 frame（无 head、无 open、place inline）声明和 DOM 与原来相同。

**`tiles`** —— 列表槽项的容器，由 `attrs.fields` 决定两种形态：节点的**一维列表**，或**二维网格**（这就是以前所有页面用 `<table>` 搭的表，现在由数据搭出来）。

```yaml
type: tiles
attrs:
  class: [box, gap, ac-stretch, scrolly]   # class 负责布局（flex/grid、滚动）；见第 5 节
  role: my-list                  # 可选的 role 钩子
  dir: col               # 项的轴向：row | row-reverse | col（默认） | col-reverse
  overflow: grow         # 缺席 = grow | wrap | wrap-reverse | stack（仅一维 row*）
  min_column: 14rem      # overflow: wrap 的参数（ADR 0099）：等宽 auto-fill 列，仅一维
  follow: true           # 无窗口滚动列表的自动尾部跟随（缺席 = true）
  window: {size: 1}      # 可选：同时上台的连续 N 项（缺省 = 全部铺开）
  step: {timer: 4000}    # 推进窗口：{timer: ms} 或 {slot: "page"}；只能与 window 同用
  indicator: bottom      # 带窗口列表的内置分页细长条：top|bottom|left|right（ADR 0100）
  fields:                # 存在 = 二维网格；每个 item 必须是 `entry`
    - {key: area, title: 地区, width: 6rem, align: start, valign: center, selectors: [area-cell]}
    - {key: sale, title: 销量, width: 4rem}
  header: {role: hd, layers: 1, side: start}  # 可选的表头钩子；side 为 start|end（ADR 0099）
  rules: [inner-horizontal]  # 仅二维：outer-horizontal | outer-vertical | inner-horizontal | inner-vertical 的任意子集；缺省 = 不画
slot:
  value: {name: rows}        # 列表读通道；每行一个 item（节点，存在 fields 时是 entry）
  view: {name: page}         # 可选窗口视图通道（ADR 0117；旧 attrs.view）
children: [...]          # 默认项，在 slot.value 槽从未被写过时显示
roles:                   # 行模板（ADR 0020/0090）：每个 attrs.role 一个，外加一个默认模板
  - {type: frame, attrs: {role: ask, class: [as-end, box]}}
  - type: frame          # 嵌套的 {type: tiles} 是洞；洞上的 attrs.class 叠到行根
    attrs: {class: [as-stretch, box]}
    children:
      - {type: tiles}    # 洞：行挂在这里（没有洞则行追加在模板自己的 children 之后）
```

- **一维列表（无 `fields`）**：每个 item 就是一个节点，原样画成一个块。`dir` 安排块，`overflow`（ADR 0099）决定几何：缺席/`grow` 保持一条线、区域沿主轴变大；`wrap` / `wrap-reverse` 增加交叉轴行；`stack`（仅 `dir: row` / `row-reverse`，低于 `24rem` CSS 断点）把直接子项堆叠。`children` 是默认项，`roles` 是行模板（`attrs.role` 选中模板，未带 role 的模板兜底其余行）。模板是带可选洞的节点树（嵌套 `{type: tiles}` 是洞，洞的 `attrs.class` 叠到行根）；没有洞就是隐式尾洞——模板自己的 children 保留，行追加在后面。模板根必须是容器；多于一个洞或叶子根会告警并直接画行。tiles 的树模式用同样规则，洞是 `{type: tiles}`。`attrs.min_column`（ADR 0096，ADR 0099 修订）是 `overflow: wrap` 的参数：等宽卡片墙的 CSS 长度（`repeat(auto-fill, minmax(min(<value>, 100%), 1fr))`，不完整的最后一行空位留在末尾）；只在 `overflow: wrap` 且 `dir` 缺席/`row` 时有效，与 `fields` 或其他组合同现会被拒。没有 `min_column` 的 flex `d1` 仍用于按内容定宽。
- **二维网格（有 `fields`）**：每个 item 是一个 `entry`；每个 `fields[].key` 把 `entry` 中 `attrs.role` 等于该 key 的子节点投影成一个单元格（按名字投影，不按位置）。`fields` 的顺序定义字段轴。每个字段有 `title`（表头文字，缺省用 key 的叶子段）、`width`（任意 CSS track 尺寸，例如 `12rem`、`minmax(0, 2fr)`；默认 `minmax(0, 1fr)`）、`align: start（默认）| center | end`（水平）、`valign: start | center（默认）| end`（垂直）和 `selectors`（该字段单元格上的额外 CSS class token）。单元格盒始终填满轨道；两种对齐都在盒子内部摆放内容，表头叶子单元格跟随字段的对齐。
- **轴向**：`dir` 是 **item** 的流向。`dir: col`（默认）时 item 从上到下排，每个 entry 的字段横向排开，像表格的一行；`dir: row` 时 item 从左到右排，字段在每个 item 里纵向排开，所以表头变成侧边的一列。`row-reverse` / `col-reverse` 反转 item 到达顺序。几何溢出是独立的 `overflow` 轴（ADR 0099）；表头侧是 `header.side: start（默认）| end`（仅二维；`wrap-reverse` 不再移动表头）。
- **规则线（ADR 0094）**：`attrs.rules` 写 `outer-horizontal`（顶/底边）、`outer-vertical`（左/右边）、`inner-horizontal`（相邻行之间）、`inner-vertical`（相邻字段之间）的任意子集——方向按屏幕所见，所以 `dir: row*` 下横线分隔字段行、竖线分隔 entry 列。缺省或 `[]` 不画线。所有规则共用一个颜色（`--tile-rule-color: var(--fg)`）；表头界线和外框用普通表体线宽的两倍（`--tile-rule-strong`），表头界线属于 entry 轴的内侧规则（col* 为 `inner-horizontal`，row* 为 `inner-vertical`）。跨字段的 group 表头单元格没有内部边界，字段规则线不穿过它。
- **表头**：`header: {role, layers, side}` 启用生成的表头单元格，它们带 `role`（不是特殊标签，没有 `<thead>`/`<th>`）；`side: start`（默认）或 `end` 放在字段轴两侧（ADR 0099）。`header` 和 `rules` 都要求非空 `fields`。`layers: 1` 是一行；`layers: 2` 在叶子层上再铺一层分组，按 key 里的 `/` 拆分（`price/retail` 位于分组 `price` 下）。没有 `header` 就不画表头单元格。
- **用层级代替合并单元格**：模型里没有 `colspan`/`rowspan`。如果一个 entry 子节点的直接子节点本身也是 entry，网格会把它们画成该行下面的子行——数据本身已经说明了归属关系；嵌套 `entry` = 缩进的子行。
- **树行下钻（ADR 0114）**：带子 entry 的行保留自己的字段，行尾显示 `▸` glyph（`.tiles-row-drill`）；子行不再缩进画在表内。点击 glyph 把子 entry 画成同形状的表格（同样的 fields、表头、规则、行模板），在该 tiles 的盒子里放大展开（缩放过渡动画）；更深层级递归，Esc 或返回箭头回上一级。栈是纯浏览器状态（没有线上字段、没有槽），隐藏的层级仍留在 DOM 里，返回时状态不丢。单元格里嵌二维网格不是下钻对象。
- **身份**：行通过 `data.id` 寻址（空字符串 = 位置键 `#n`，在插入时读取一次）；`append`/`remove`/`move` 按 `id` 寻址行。需要在删除/重排后保持身份的数据行要自带 `id`。
- **树模式（ADR 0115）**：tiles 节点上写 `attrs: {tree: true, indent?, guides?, draggable?, deletable?, check?, collapsed?}` 加 `dest: {move: {name: …}, delete: {name: …}, check: {name: …}}` 就把同一个列表画成树（行 id 按路径 `a/b` 成层级、展开、三态勾选）；原来的 `tree` 节点类型已退役（线上拒绝 `type: tree`）。事件载荷只有参数，没有 `op` 键。
- **Window/step**：没有 `window` 时铺开所有 item；`window: {size: N}` 最多把 N 个连续 item 放在台上，`step: {timer: ms}`（渲染器时钟）或 `{slot: "page"}`（外部槽）决定是哪些 item。这个上台选择是本地视图状态，从不是上行或删除；`step` 不带 `window` 是帧错误。`attrs.follow`（缺席 = true，显式 false 关闭）是无窗口滚动列表的自动尾部跟随策略；`follow` 与 `window` 同现在加载时拒绝。带窗口的 `tiles` 会在 `attrs.indicator`（`top`/`bottom` 默认/`left`/`right`）画内置分页细长条（每个条目/位置一条，高亮窗口第一个条目；只显示；样式由 CSS 变量 `--tiles-indicator-inset/gap/length/width/color/dim/offset` 调）；没有 `window` 的 `indicator` 加载时拒绝，目前也没有对外状态发布（控制仍走 `step`）。
- 只装世界（world）行的容器应该不声明 `children`（或只用 `set [...]` 填一次）。

**`chips`** —— 显示值（ADR 0115 §5）：`slot.value` 是字符串数组（单个字符串在内部包装成单元素数组，没有单独的单值路径），画成分段按钮组，每个数组元素一个 `.chip` 段，绝不对字符串按 `/` 切分。`attrs.part` 选最后一段（`-1`）、全部（`0`）或第一段（`1`），默认 `0`。只显示：没有 `dest`、没有状态、没有悬停控件。把任何节点放进有形 loom 暂存区并挂 `role: removable`，由 loom 的 `dest.remove`（`{index}`）提供悬停 `×`；有形 loom 的 `dest.add` 画末尾 `+`（`Outflow {dest, id, data: {}}`）。商品卡片里的图片没进暂存区就没有删除语义。

**`tag`** —— 带生产方级联菜单的路径值标签（ADR 0111；`docs/tag.zh-CN.md`）。
`{type: tag, id, attrs: {class, role, placeholder, leaf_only, clearable}, slot: {value, options}, dest: {value}}`。
`slot.value` 是当前路径 `[[id, name], ...]`；`slot.options` 是生产方菜单通道，承载
`["option", level, [[id, name], ...]]`（level 从 1 开始；空列表关闭）；`dest.value` 接收
`["add", []]`、`["add", [id, ...]]`、`["delete", [id, ...]]`，上行 id 是节点 id。
生产方按 id 找到行并回写 value/options 槽；组件从不写 `slot.value`。`examples/yaml/44.tag.yaml`
和 `examples/tag_backend.py` 是可视化与后端示例。
**`entry`** —— 带 `fields` 的 `tiles` 的一个 item：它的子节点就是字段，由各自的 `attrs.role` 命名。

**`addon`** —— 原地挂载外部 ES 模块。`url` **必填**。`element` 选占位元素（默认 `div`；canvas 用 `canvas`）。`attrs` 是原样应用的自由属性表（`class`、`style`）；`options` 是挂载时一次性的对象，核心从不解释它。`slot.data` 读一个数据槽，里面是 `{type: payload, value: ...}` 节点（或它的 `default`）；`slot.updates` 是列表槽，追加的行是增量 delta；`dest.value` 接收模块的上行。不画 children。

**`payload`** —— `{type: payload, value: <any>}`；给 addon 的数据专用信封，不渲染 DOM。

**`stamp`** —— `{type: stamp, name, data}`，实例化由 `tmpl` 动作注册的节点树定义（帧级 `stamp` 动作对 op 模板做同一件事）。

### 表单

有形的 loom（ADR 0115）加 `attrs.box: true`（卡片边 + 均匀内边距）、`attrs.stack: true`（子项竖向排），以及通过 `classes: [chips]` / `[chips, round]` 使用的紧凑 chip 壳（ADR 0118：只保留一层紧贴内层的边，内部 `chips`/`button`/`tag` 自己的框去掉，`round` 给出胶囊圆角）；直接子节点 `attrs.role: "tail"` 靠尾部对齐，`attrs.role: "removable"` 的子节点（或分组容器里下探一层找到的）画出悬停 `×` 壳；有 `dest.remove` 绑定时点击发 `{dest, id, data: {index}}`（没有则只是壳，不发帧）。有形的 loom 带直接 `.stack` 子节点时也是 stack 容器（ADR 0119）：同一套 `.stack`/`.stack-actions` 响应式横纵排和 `textarea[data-multiline="true"]` 规则生效，loom 根作为 `input-box` 容器。
行为单位是 `loom`：它包住字段，把带 tag 的值打包成一个对象，并拥有出口、时机和预算。字段是 `input`、`picker` 或 `upload`；它带 `tag`（打包对象里的键）、`slot.value`（显示什么），没有自己的出口。

```yaml
type: loom
id: login-42                 # 请求身份；回包按它匹配
tag: form                    # 这个 loom 贡献给外层 loom 的键
attrs:
  submit: [enter, button]    # enter（默认）| button | change；单个或列表
  reset: keep                # keep（默认）| clear | default（回到 slot.value.default）
  sends: 1                   # -1/缺省不限；0 锁定；每次发送减一
  flatten: true              # 把直属子 loom 的键拉进本 loom 作用域
dest: {value: {name: login}}
slot: {value: {name: draft}} # 可选：用本地对象槽填充字段值（一层）
children:
  - {type: input, tag: user, slot: {value: {default: ""}}}
  - {type: input, tag: pass, attrs: {kind: password}, slot: {value: {default: ""}}}
  - {type: button, slot: {value: {default: 登录}}}
```

**Loom 的机制：**

- 字段通过携带非空 `tag` 成为 loom 的一部分；没有 tag 的字段没有上行。编辑会立刻写入字段自己的值（屏幕始终即时），并通过镜像更新外层 loom 的打包副本。字段没有出口；只有 loom 负责发送、reset 和计数。
- `attrs.submit` 是一个集合，不是模式开关：`enter`（默认，输入框/textarea 上按 Enter；loom 默认匹配普通 Enter，写了 `attrs.enter_modifier: ctrl|alt|shift` 则匹配该修饰键 + Enter，普通 Enter 不再到达它、多行 textarea 保留原生换行）、`button`（`button` 节点提交最近的外层、声明了 `button` 的 loom）、`change`（字段变化经过其 `emit` 窗口后）。每种触发都解析到**最近的、匹配该模式（enter 还要匹配和弦）的外层 loom**，所以一次交互只发一次；嵌套让内层 loom 按 `change` 发送、外层 loom 按 `enter`/`button` 发送。Enter 有两个独立的和弦旋钮：多行 `input` 可以用 `newline` 指定换行和弦（字段原地插入换行、该和弦不到达 loom；两边写同一和弦时字段优先），其余未被消费的 Enter 走浏览器默认（textarea 里换行），所以不带 tag 的字段和没有匹配 `enter` 和弦的 loom 不需要任何兜底规则。
- `emit` 挂在字段上，只影响 `change`：缺省 = `{debounce: 250}` ms（等安静下来，然后把最后一个值送到 loom），`{debounce: 0}` = 每次按键立刻发送，`{throttle: ms}` = 第一次变化立即发送，之后每个窗口最多一次，窗口结束时最后一个值落地。`enter`/`button` 绕过 debounce：直接打包当下屏幕上的内容。
- 打包（`pack`）是按遍历顺序生成 `{tag: 当前值, ...}`。嵌套 loom 向父级贡献**一个键**——它自己的 `tag`，值是子 loom 的打包对象。没有 `tag` 的嵌套 loom 不向父级打包任何东西（它的字段归它自己，有 `dest` 就自己发送）。`id` 是 Outflow 上的请求身份，从不是键；`dest` 某项的 `name` 是路由地址，也从不是键。`attrs.flatten: true` 把**直属**子 loom 的键拉进本 loom 自己的作用域（只有一层；每个子 loom 自己决定是否继续展开）；重复键报告错误并保留先出现的键。
- `sends` 是预算：缺省或 `-1` = 不限，`0` = 一开始就锁定，`n` = 每次发送消耗一个，归零后 loom 的字段被禁用且拒绝发送。loom 的 `id` 变成 Outflow 的 `id?`；loom 的 `dest.value.name` 变成 `dest`。字段没有自己的 dest。
- 发送后由 `reset` 决定被打包字段变成什么：`keep`（默认，保持不动）、`clear`（各字段自己的空值：文本 `""`、数字 `null`、布尔 `false`、单文件 upload `null`、多文件 upload `[]`、多选 picker `[]`）、`default`（回到 `slot.value.default` 在构建时给的值）。Reset 作用到该 loom 打包的整个子树（包括嵌套 loom），并取消未决的 debounce/throttle 定时器，避免迟到的按键把清掉的值复活。嵌套 loom 自己发送时，只对自己子树应用自己的 reset。
- loom 上的 `slot: {value: {name: draft}}` 用值平面的对象槽填字段（由 `scope: local` dest 或 `vals` 写入），每次一层：字段读自己 `tag` 下的条目，嵌套 loom 读自己 `tag` 下的子对象。它只填值，不填结构（`children` 保持帧里的静态形状）；缺失的条目保留字段默认值；不回写任何槽。服务端记录以节点形式从列表/数据平面到达，不走这个槽。
- `upload` 字段上传期间会把每个外层 loom 标为 busy：提交被拒绝，按钮渲染为禁用，直到这一批结束或失败。

**`input`** —— 一个字段（`id`、`tag`、`slot: {value, placeholder}`、`attrs: {class, role, kind, multiline, newline, emit}`、`children`）；未知键被拒绝。`attrs.kind` 默认 `text`：`text` / `password` 保持字符串，`number` 解析成数字（空或非数字打包 `null`，绝不为 `0`；渲染 `−`/`+` 步进器，点击立即写入，空框从零开始），`bool` 是复选框打包 `true`/`false`，`multiline: true` 渲染 textarea（`newline: ctrl|alt|shift` 指定原地插入换行、不到达 loom 的和弦；缺席时走原生 Enter 换行，除非被匹配的 loom `enter` 触发器消费——默认普通 Enter，或 `enter_modifier` + Enter）。`button`/`submit` 只作为原始 input 元素类型存在——提交 loom 请用 `button` 节点。空值打包：number → `null`，bool → `false`，text/password → `""`。显示跟随 `slot.value` 和 loom reset；`change` 提交的 `attrs.emit` 默认 `{debounce: 250}`。`children` 是字段的盒内布局模板（ADR 0082）：它是布局不是值（`slot.value`/`tag` 持有值，打包与 `reset` 不碰 children）。模板里嵌套的 `{type: input}` 节点就是洞，标出真实可编辑控件的位置——位置占位符，不是第二个字段；它自己的 `slot`/`tag`/`attrs` 忽略，可选的 `attrs.class` 叠到控件根元素上（输入框/多行文本框，或数字字段的 stepper 外壳）。没有洞时保持旧布局（children 在可编辑元素之前 = 隐式末尾洞）；多于一个洞是声明错误，什么都不画。模板是静态布局，可以嵌套 `frame`（例如一行里图标 + 洞 + 按钮）；不要把洞放进会用 `slot.value` 替换内容的 `frame`。动态标签列表是绑定槽的 `tiles`/`frame` 子节点；chip 的 × 是 `button` 外面套一个小 `loom`（`id` + `dest`、`submit: [button]`），上行 `Outflow {dest, id, data: {}}`，生产者据此回写槽。`30.input-template.yaml` 演示带洞布局和输入模板的 `stack` trait（ADR 0101）：模板根写 `.stack`，再加一个子级 `.stack-actions` 操作组；字段盒不低于 `24rem` 时内容与操作同处一行，低于 `24rem` 时内容堆在操作组上方；多行 textarea 换行超过一行时会被标 `data-multiline="true"`，在任意宽度下把操作组堆到内容下方，回到一行时重新排回一行；`.input-box` 是名为 `input-box` 的容器，规则在 `component.css` 里，应用只写这两个 class。`28.input-tags.yaml` 演示旧的末尾布局。

**`picker`** —— 一个节点，多种控件，由 `kind` 选择：

```
(缺省)                                 行菜单
kind: text                             菜单；选项行来自 children 默认或 options 槽
kind: {type: text, candidates: [...]}  菜单，候选词列表写在帧里
kind: bool                             无标签开关
kind: {type: bool, labels: [off, on]}  带标签开关（下标 0 = false）
kind: {type: number, min, max, step?, unit?, tint?, quick?}
                                       滑条（给 `unit` 时是刻度阶梯）
kind: {type: color}                    颜色字段（打包 "L C H"）
kind: {type: datetime, lang: zh|en, range?, precision?}
                                       日期时间字段（RFC 3339 文本；precision 为 date|hour|minute|second，缺省 second）
```

Attrs：`class`、`role`、`expand`（折叠在当前选择后面；展开/收起是渲染器本地状态，从不上线；菜单和遮罩在浏览器 top layer 打开，所以表格行盖不住它们；Esc/点外部关闭）、`direction: {h, v}`（折叠菜单弹层的两轴 spot；默认 `{h: left, v: bottom}`；`{h: left, v: top}` 向上弹出并翻转箭头）、`dir: row | col`（默认 col；决定常驻行和折叠菜单行的排版）、`multiple`（值变成键列表而不是单个键）、`pill: true`（带滑动 thumb 的水平胶囊，单选、始终展开；与 `multiple`、`expand`、列方向 `dir` 冲突——加载时拒绝）。`children` 是默认选项行，`slot.options` 是存放选项行的列表通道——和 `tiles.children`/`tiles.slot.value` 一样的一槽一主形状（槽未写入用 `children`，写入后以槽为准；ADR 0115）；`slot.value` 是选中值；`kind: {type: text, candidates: [...]}` 提供帧内封闭词表，与显式 `children` 同现会被拒；空 candidates 表示用槽/children 的选项。`roles` 携带行模板，洞/匹配规则同 `tiles.roles`（嵌套 `{type: picker}` 是洞，洞的 `attrs.class` 叠到行根）：只作用于菜单行——平铺菜单和折叠菜单打开后的行，不作用于折叠读数行或 `pill` 分段——行的 `id` 仍是选中 key。洞外的外框可用 `visibility: hidden`（不是 `display: none`）预留固定空间，并在 `:hover`/`:focus-within` 显示；从模板内 `button`/`a`/`input`/`select`/`textarea` 开始的点击不选中行。按行出口留在行内容里；共享模板没有行上下文。`attrs.emit` 作用于连续控件（数字滑条/阶梯、颜色字段），默认值和 `input` 一样是 `{debounce: 250}` / `{throttle: ms}`；菜单行点击或开关切换在 loom 声明 `change` 时立即发送。数字 picker 必填 `min`/`max`；`step` 缺省或为 0 是连续拖动，正数 step 给出档位；给 `unit`（内联 SVG 标记或图片 URL）把区间画成刻度阶梯而不是滑条（整数，除非另行声明 step 默认为 1；13px 图标 + 8px 粗体数值，数值用 `--bg` 并带 `--tint` 光晕，ADR 0113），`tint` 是控件的 CSS 颜色（`#...`、`oklch(...)`、`var(--token)`），`quick: true` 让点击头部在本地清空并恢复值。颜色 picker 把三个通道打包成一个 `"L C H"` 字符串；`slot.placeholder` 可携带默认三元组，`slot.value` 为空时 face 把它画成 muted 虚线幽灵（根 `data-state="unset"`、face `is-unset`），显式值按显示精度归约后等于 placeholder 时为 `is-default`（实色 + 灰色圆点），其它显式值为 `is-custom`（实色 + 主色圆点）。 菜单 picker 把 `slot.placeholder` 当作默认选项 key：没有值时折叠 trigger 把该选项行画成 muted 幽灵（`data-state="unset"`、trigger `is-unset`），显式默认 key 为 `data-state="default"`（灰点），其它 key 为 `data-state="custom"`（主色点）。日期时间 picker（`kind: {type: datetime, lang, range, precision}`）打包 RFC 3339 文本——点是单条字符串，区间（`range: true`）是 `[start, end]`；`lang`（缺省 `zh` / `en`）选日历文字，`precision`（`date` / `hour` / `minute` / `second`，缺省 `second`）决定写回多细（`date` 写 `YYYY-MM-DD`，更细写完整 RFC 3339 并保留原值的偏移）。`kind` 就是"这是日期时间"的声明；字段内由严格 RFC 3339 解析器校验文本（完整日期，或带 `Z`/`±HH:MM` 的完整时间戳），解析不了一律当作没有值，绝不猜日期。点击打开 top-layer 日历：头部内联 SVG chevron 按钮（外侧一对双箭头年、内侧一对单箭头月，同一钝角描边形状，不受字体影响）、一行显示已选或今天的日期与星期、星期行与六周网格；精度高于日时点日期还会弹出可滚动单选滚轮（时/分/秒）的时间面板；区间是两块并排面板；选中即写字段并立即发送。picker 没有 `dest.value` 出口：动态选项请求走 `dest.query` / `dest.load` / `dest.pick`（普通 Outflow 事件，`data: {path, token}` 加查询的 `text` 或加载的 `levels`，`pick` 带 `value`），`attrs.prefetch` 缺省 2、`0` 表示树只展开不预取，服务端用带匹配 `token` 的列表槽 `fill` 回答（过期 token 忽略，带 path 的 fill 只替换该前缀下的行）。没有这些键时保持静态 `children`/options 槽行为；没有 tag 时只显示 `slot.value`。

**触屏** —— picker 滑杆、数字步进器和颜色字段（ADR 0120）：手指按住 250 ms 在触点上方 12 px 打开顶层 `touch-surface`，随触点移动跟随并夹在视口边缘内；水平移动为预览（滑杆按整行宽度映射 `min..max`，步进器每 10 px 一个单位），松手写一次字段并立即发送，取消恢复原值。颜色字段在手指上方打开与指针面板相同的 `.color-panel is-card`；每段位移按 45° 对角线扇区分类（`|dx| >= |dy|` 为水平改当前滑块，更陡为垂直，以 40 px 循环高亮/选择 L/C/H），当前行带 `.touch-active`。鼠标和笔完全不变（`pointerType` 逐事件判断，ADR 0079）；快速点击仍走普通点击，例如打开颜色面板。这些根节点带 `.touch-edit` 特质。

**`upload`** —— 一个字段（`id`、`tag`、`slot: {value, placeholder}`、`attrs: {accept, multiple}`、`children` 标签节点）；没有 `dest`。值是记录信封：单文件 `{name, size?, type?, value?}`，空为 `null`；`multiple` 时是记录数组（空为 `[]`）。`name`/`size`/`type` 来自浏览器的 `File`；`value` 是宿主上传钩子 resolve 出的 JSON（对渲染器不透明，例如 `{key}` 或 `{id, url}`）——字节永远不上线。服务端可以把同一条记录作为 `slot.value.default` 发回来预填；渲染器只存记录，从不存一次性 URL。`attrs.accept` 是浏览器选择器提示（实际约束属于宿主/服务端），`slot.placeholder` 是字符串标签回退，`children` 组合选择按钮的标签节点。**上传逻辑**：每次选择是一个事务，并把每个外层 loom 标为 busy——提交被拒绝、按钮渲染为禁用，直到结束；字节走每次 mount 提供的 `hooks.upload(file, {id, signal, onProgress})` 回调（resolve 值成为 `record.value`，reject 显示错误并保留旧值）；只有批次里每个文件都成功才更新字段值，逐文件显示进度，重新选择会 abort 上一批并忽略迟到的回调，移除已有记录立即生效。没有 upload 钩子时控件禁用并警告一次。`sends: 0` 和其它字段一样禁用它；`reset: clear` 得到 `null` / `[]`。

**`button`** —— 提交最近的外层、`attrs.submit` 包含 `button` 的 loom；不在这样的 loom 里什么都不画。`slot.value` 是标签回退（缺省 `"Ok"`），`children` 渲染组合标签节点代替；`attrs.oneshot` 接受但无效果（按一次 = 提交一次）。

**`link`** —— `{type: link, attrs: {href: "/chat"}}`；`slot.value` 是标签回退，`children` 是组合标签节点。路径 href 由宿主运行时当作翻页跟随。

**`image`** —— `slot.value` 给 URL；`attrs: {desc, thumb, width, height}`（`attrs` 对象必须存在，图片才会画）。

**`text`** —— `slot.value` 给文本（非字符串值转字符串）；默认按 GitHub 风格 markdown 渲染，纯文本需要声明 `attrs.format: plain`。markdown 通过 `brookmd-core` 增量渲染：前缀增长只把追加片段喂给解析器，顶层块是键控的 `.text-block` 元素，已提交块保留 DOM/HTML，只有活动尾块更新（ADR 0103）；非前缀替换会重置解析器。`attrs.tail` 是闭集枚举——`dot`、`bar`、`sparkle`、`ring`、`block`、`dots`（ADR 0109；旧 `gear`、`::after` mask 和未知字符串回退都删除）——在文本变化时于末尾画打字光标：节点注入携带该预置标记的 `.text-tail` span（markdown 注入最后一个块内，纯文本紧跟文字后），每次更新从第一帧重新开始，安静 1 秒后淡出。`attrs.live: true` 只暴露同样的 `live beat-a|beat-b` 变化状态而不画尾标（供旁边的 glyph 控制动效）。

**`glyph`** —— 预置动画内联 SVG 图标（ADR 0109）。`attrs: {preset, size（CSS 长度，缺省 1em）}`。
`preset` 是闭集 51 个名字：`tool`、`workflow`、`search`、`thinking`（默认）、`streaming`、`document`、
`code`、`database`、`voice`、`browser`、`image`、`inference`、`memory`、`done`、`retry`、`retry_warn`、
`rate_limit`、`upload`、`download`、`cloud_sync`、`save`、`verify`、`send`、`export`、`reconnect`、`live`、
`record_mic`、`record_video`、`notify`、`locate`、`delete`、`connect`、`boost`、`pairing`、`pay`、`bill`、
`analytics`、`metrics`、`write`、`sort`、`archive`、`approve`、`delivery`、`deploy`、`security`、
`alert`、`merge`、`container`、`key`、`swipe`、`maintenance`。每个预置是固定内联
SVG，自带 CSS 动效类与关键帧（`glyph-spin`、`glyph-search`、`glyph-pulse`、`glyph-bounce`、
`glyph-scan`、`glyph-blink`、`glyph-db`、`glyph-wave`、`glyph-radar`、`glyph-float`、`glyph-node`、
`glyph-pop`、`glyph-shake`、`glyph-flip`、`glyph-up`、`glyph-down`、`glyph-lock`、`glyph-fly`、
`glyph-squash`、`glyph-wf`、`glyph-ripple-live`、`glyph-mic`、`glyph-rec`、`glyph-bell`、`glyph-pin`、
`glyph-lid`、`glyph-bolt`、`glyph-plug-l`）；画笔用 `currentColor`，运行时不再生成几何，也没有渐变 defs id。reduced motion 去掉
动画但保留图标；宿主可用 `--glyph-play-state: paused` 暂停 glyph。

**`svg` / `path`** —— `svg`：`attrs: {class, role, width, height}`、`slot.value`、`children`（通常是 `path` 节点）。`path`：`slot.value`（或它的 `default`）携带 SVG 的 `d` 属性。

## 5. 样式词表（`attrs.class`）

class 可组合；布局默认 flex/grid。组件加 padding，从不开 margin（没有 `m-*` 工具类）。

- 结构：`flex`、`grid`、`col`、`row`、`rev`、`wrap`、`wrap-reverse`、`inline`、`box`、`maximize`、`scrolly`、`scrollx`、`nogrow`、`grow`、`shrink`、`span-all`、`span-col-2|3|4`、`span-row-2|3|4`、`hide`、`absolute`
- 对齐：`ac-*` / `ai-*` / `as-*` / `jc-*` / `ji-*` / `js-*` 加 `start|end|center|between|around|evenly|stretch|baseline`（例如 `ac-stretch`、`jc-between`、`as-end`）
- 间距：`gap` 是容器 trait（flex 为 `1em`，grid 为更紧的 `0.5em`），flex/grid 通用固定步长 `gap-sm|md|lg|xl|xxl`；`pad-x-sm|md|lg`、`pad-y-sm|md|lg`
- 文字：`text`、`text-sm|md|lg|xl|xxl`、`bold`、`muted`、`heading-1|2|3`、`danger`、`truncate`
- 色调（颜色角色）：`accent`、`primary`、`secondary`、`warn`、`error`、`is-disabled`、`tone-clear`、`inverse`；搭配 `text` / `is-border` / `fill` / `is-shadow` / `is-highlight`
- 表面与效果：`is-card`、`is-squircle`、`is-border`（+ `round`）、`is-borderless`、`is-shadow`、`is-glass`、`is-highlight`、`is-pointer`、`is-ease`、`is-hover-wash`、`is-hover-line`、`is-hover-fade`、`is-hover-lift`、`is-press`、`is-pulse`、`is-shimmer`、`is-filter-gray`、`is-fade-in-and-out`
- `is-fade-in-and-out` 是容器直接子节点的一次性变化提示（槽绑定 frame 自动加）：闪动颜色按 `--bg` 亮度算中性灰（浅底→浅灰，深底→稍亮的深灰），不带强调色色偏。
- `.is-*` 是状态/效果，从不是结构。`.round` 是 `.is-border`（或 `.is-card`）旁边的修饰词。
- **tiles 滚动**：`tiles` 按自身流向自动成为滚动视口（ADR 0110）：col/wall → `overflow-y: auto`，row → `overflow-x: auto`；不需要 `.scrolly` 类。普通 frame 仍用 `scrolly` / `scrollx`。
- **组件类三段区域（ADR 0091、ADR 0093）：** 每个组件根的 class 串是 `--<wire 名>-- <组件词> _ <trait> __ <外部类>`。标记（`--frame--`、`--tiles--`、`--tree--`、`--entry--`、`--loom--`、`--text--`、`--glyph--`、`--button--`、`--link--`、`--image--`、`--input--`、`--upload--`、`--picker--`、`--svg--`、`--path--`、`--addon--`；picker 各 kind 仍是 `--picker--`）命名组件。`_` 左边是组件自己的词：基础名词、节点 id 和语义状态 token（`tiles d1|d2`、一维 `min_column` 墙的 `wall`、`stack`（一维换轴溢出）、`head-end`（d2 表头侧 end）、`d2` 时的 `dir-*`、`window`、`rot`；`picker menu|pill|slider|interval|switch|color|datetime`、`folded`、`multiple`；`text markdown tail-dot|tail-bar|tail-sparkle|tail-ring|tail-block|tail-dots live beat-a|beat-b`；`glyph preset-tool|preset-workflow|preset-search|preset-thinking|preset-streaming|preset-document|preset-code|preset-database|preset-voice|preset-browser|preset-image|preset-inference|preset-memory|preset-done|preset-retry|preset-retry_warn|preset-rate_limit|preset-upload|preset-download|preset-cloud_sync|preset-save|preset-verify|preset-send|preset-export|preset-reconnect|preset-live|preset-record_mic|preset-record_video|preset-notify|preset-locate|preset-delete|preset-connect|preset-boost|preset-pairing|preset-pay|preset-bill|preset-analytics|preset-metrics|preset-write|preset-sort|preset-archive|preset-approve|preset-delivery|preset-deploy|preset-security|preset-alert|preset-merge|preset-container|preset-key|preset-swipe|preset-maintenance`；`frame open|popup|layer|panel`；`input boxed|checkbox|multiline`、`rough-host`、`stepper`、`input-box`；`loom` 基础名 `loom`；`upload`、`entry`、`svg`、`path`、`addon`、`image`）。`_` 与 `__` 之间是页面自己也能写的公共 trait 词（`flex`、`grid`、`col`、`rev`、`wrap`、`gap-*`、`round`、`is-*`）——`trait.css` 那层脱离框架的词表。`__` 之后是消费方类（`attrs.class`、addon attrs 里的 class、行/input 洞类）。`_` 与 `__` 在区域为空时也总是发出；接受外部类的内部元素用 `组件词 _ trait __ 外部类`，没有标记。样式归属：`trait.css` 只放 trait（选择器不出现组件词），`component.css` 放组件专属规则（在 `trait.css` 之后、`overlay.css` 之前加载）；语义 token 要么钩住一条 `component.css` 规则，要么在 trait 已经说全时做纯占位（`tiles` 的 `d1` 就是 `flex` 加方向 trait `col`/`rev`，`wall` 排布例外：它是 `grid` 加 `wall`）。

## 6. 模式

聊天行流：

```yaml
# 布局声明槽和行模板
- {type: tiles, attrs: {class: [box, gap], dir: col}, slot: {value: {name: chat}},
   roles: [{type: frame, attrs: {role: ask, class: [as-end, box, is-card]}},
           {type: frame, attrs: {class: [as-stretch, box, is-card]}}]}
# 生产方追加行
- {action: append, slot: chat, data: {type: text, id: m1, slot: {value: {default: hello}}}}
# 稍后向该行的节点流式写入文本
- {action: patch, slot: chat, id: m1, path: /slot/value/default, op: append, value: " world"}
```

绑定到槽的 Modal（打开 = 槽非空，关闭 = 清槽）：

```yaml
- type: frame
  attrs: {place: viewport, dismiss: true}
  slot: {open: {name: login_modal, scope: local}}
  children:
    - {type: loom, dest: {value: {name: login}}, attrs: {submit: [enter, button]}, children: [...]}
```

自动补全（浮层跟随槽，输入框在 loom 里，选项行在列表槽）：

```yaml
- type: loom
  attrs: {submit: change}
  dest: {value: {name: suggest}}
  children:
    - type: frame
      attrs: {place: anchor, direction: {h: left, v: bottom}, dismiss: true}
      slot: {open: {name: suggest.menu}}
      head: {type: input, tag: q, attrs: {emit: {debounce: 250}}}
      children:
        - {type: picker, tag: pick, slot: {options: {name: suggest.rows}}}
```

拖放：带 `attrs.draggable: {tag}` 的 `frame` 是源；带 `attrs.accept: {tag}` 和 `dest: {value: {name: …}}` 的 `frame` 是目标；松手上行货物的 `{id?, tag?}`。

## 7. 陷阱

- 不要在字段上放 `dest`：放到外层的 `loom` 上。
- 不在声明了 `submit: ...button` 的 loom 里的 `button` 什么都不渲染。
- 空字符串 id 是位置身份（无身份）：要 patch/remove/move 的行必须带非空 `id`。
- `slot`、`dest`、`input`、`picker`、`upload` 里的未知键会被拒绝；其它 attrs 里可能被静默忽略，所以用 `stage tojson` 或 schema 校验生成的帧。
- 同一批里不要对同一个数据槽重复 `set`——只有最后一个值可见；每个状态一批，或用 `append` 写列表。
- patch 路径必须在当前节点里存在；省略的可选字段没有键可 patch。整行替换用 `remove` + `append`。
- modal 的关闭是清掉它的 `shown` 槽；`dismiss` 需要槽绑定（内联 default 会警告）。
- `frame` 浮层留在浏览器 top layer：其几何不受祖先 overflow/stacking 影响，页面 CSS 可以用 `position-area` 给 `.popup > .body` 重新定位。
- 每个节点都是纯 JSON 数据：没有处理函数代码、没有带循环的模板、没有表达式。重复用 `tiles` + 槽；组合用 `tmpl`/`stamp`；本地状态用 `scope: local` dest + 读者槽。

## 8. 工具

- `cargo run -p stage -- schema` —— 完整的 `Accrete` JSON Schema（draft 2020-12）。
- `cargo run -p stage -- tojson examples/yaml/00.main.yaml` —— 校验一个 YAML 帧载体。
- `cargo run -p stage -- serve` —— 开发镜像/服务器；把帧列表 POST 到 `/send`。
- `examples/yaml/` —— 每个特性一个可运行示例（主壳、tiles、forms、frame、compose、addon、……）。

原生 `chart`（ADR 0112/0117）：载荷来自 `slot.data` 槽（`{spec, data?, state?, style?}`）；`slot.updates` 列表行是 FoF 增量；交互事件发到 `dest.value`。fluxen 直接依赖 `fof` core + `fof-web`；FoF Addon 与 g2chart 模块已移除；协议为 22。
