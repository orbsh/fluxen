# 0082 — 输入框的 children 画在自己的字段盒内

状态：**已接受**（2026-12-21；2026-12-23 修订：`children` 是带洞的布局模板）。

## 问题

`input` 的盒子里面没有内容位置：盒子就是 `<input>`/`<textarea>` 元素本身，值从 `source`/`tag` 来，
没有地方画标签行或前缀图标。两种常见形状表达不了：自动补全选中的值作为可删除的标签落进盒里
（chips 在可编辑文本前面），以及文字前的搜索图标。

两条捷径都被否决，理由与 ADR 0077 记录过的一样：把 `source`/`placeholder` 放宽成能收节点树，就是往
值通道里塞结构（ADR 0066/0067 的边界）；内置一个 "tags" kind，则是把应用模式放进闭合词汇，而 chips
本身不过是普通节点。

`Picker` 上还留着退役 `select` 时代的 `children: Option<Vec<Accrete>>`。ADR 0050 之后选项行来自
`options`/`candidates`，没有任何代码读这个字段——调用方给 picker 写了 children，渲染器什么都不画，
读起来像缺功能，而不是一项遗留。

## 决定

1. **`children` 是输入框的盒内布局模板。** `Input` 增加 `children: Option<Vec<Accrete>>`（缺席不序列化，
   旧帧字节不变）。节点走普通的 `render_accrete` 路径，**画在字段盒内**，是布局不是值：
   `source`/`tag`/外层 loom 仍拥有值，children 不参与打包、`emit`、`reset`、`sends`。这个通道加入
   ADR 0077 定下的两种角色（容器的区域默认内容、带标签控件的标签）：字段的盒内布局模板。
2. **嵌套的 `input` 节点就是洞。** 在 `children` 里，`{type: input}` 节点标出真实可编辑控件的位置；
   它只是位置占位符，不是第二个字段，自己的 `source`、`tag`、`kind`、`multiline`、`emit`、`placeholder`
   一律忽略。洞可以嵌在任意静态模板容器里（`frame` 的 row/col 等），也可以带 `attrs.class`；这些类叠到
   填进洞的控件根元素上（输入框/多行文本框，或数字字段的 stepper 外壳）。没有洞时保持旧行为：
   children 画在可编辑元素之前（等价于隐式的末尾洞）。多于一个洞是声明错误：渲染器记错误日志并
   不画这个字段，不做猜测。模板是静态布局——不要把洞放进会用 `source` 替换内容的 `frame`。
3. **有 children 时盒子是包在外面的元素。** 普通模式下裸字段的盒子由 `<input>` 元素自己画
   （`input[type=…]` 规则），`.rough-host` 是 `display: contents`；`data-sketch` 下 host 变成盒子。
   有 children 时 widget 把模板与可编辑控件包进一个 `.input-box` div，由它携带节点自己的类
   （`input`、`is-shadow`、`flex`、页面的 `attrs.class`）——一个控件一条边框。里面的可编辑元素是
   `.input-inner`，在 `trait.css` 里去掉自己的边（匹配 `.input-box` 内任意深度，所以嵌套的模板 frame
   也能用）；`:focus-within` 接上裸输入框自己的聚焦边框；sketch 规则把 `.input-box` 当作要 flex、
   要清边框的字段子元素。控件只渲染一次（藏在隐藏的 host span 里），挂载后移进洞的标记位置，
   事件监听、node ref 和响应式都保留。开关（`bool`）没有可共享的字段盒：它的 children 坐在 host 里
   checkbox 之前，或在模板有洞时填在洞里。
4. **动态标签与删除走现有机制。** 运行时的标签列表是 `children` 里绑定槽的 `tiles`（列表平面，一行
   一个 chip）或 `frame`（数据平面，节点树）——没有新通道。chip 的 × 是一个小 `loom`（`id` + `sink`、
   `submit: [button]`）里面放 `button`：无字段 loom 打包 `{}`，Outflow 的 `id` 就是 loom 的 id
   （ADR 0032、ADR 0005），生产者据此知道删的是哪个标签再回写槽；`scope: local` 的 sink 在页内完成。
   input 仍然 dumb（ADR 0008）。字段节点会终止外层 loom 的字段遍历（`collect_scope`），所以
   `children` 里的 loom 是自己的发送者，永远不会被外层 loom 打包。
5. **删掉 `Picker.children` 死字段。** 现在声明了 `children` 的节点都会真正渲染它。仍带 `children` 的
   picker 帧在解码时被拒（`deny_unknown_fields`），而不是被接受后什么也不画。
6. **线与版本。** 两处改动都改变了 variant 的位置布局；按 ADR 0080 的版本规则，搭 wire v8 这一刀
   （acc v0.6.0，`acc::VERSION = 8`）一起落——这里不铸新的版本字节。2026-12-23 的模板修订不加字段、
   不加节点类型、不改线形状：洞就是 `children` 里已有的 `input` 节点，无洞的帧字节不变。
7. **收窄 ADR 0077 的范围。** 它后果段里「`input` 仍只能是字符串」这句改写：input 的 `children` 是
   盒内布局内容（本 ADR），不是标签；它的字符串通道（`placeholder`）保持原角色。`picker kind: bool`
   的 labels 仍是两个字符串。

## 后果

- `examples/yaml/28.input-tags.yaml`——输入框盒内的 chips 加一个锚定 `panel`，写 `shown` 槽打开菜单；
  popup body 自己画表面（`--surface`、圆角、阴影），菜单盖住后面的页面文字。`30.input-template.yaml`
  展示模板洞：放大镜、`input` 洞、按钮在一个盒里。`24.compose.yaml` 与 `00.main.yaml` 的锚定 body
  去掉现在重复的 box/border/shadow 类。
- `crates/accrete/tests/serialize.rs` 钉住 `Input.children` 上线、`None` 时省略、以及带 `children`
  的 picker 被拒。运行时探针：带洞模板把真实输入框放在图标与按钮之间、只有一个边框，输入可用；
  数字字段整个 stepper 移进洞里并接受洞的 class；两个洞的模板什么都不画；无洞的 28 示例保持原样。
- `docs/data-areas.md` 写出 `children` 的第三种角色（容器区域、标签、字段布局模板）；`docs/forms.md`
  收入输入框模板的组合；`llms.txt` / `llms.zh-CN.md` 同步。
- popup body 表面作为 `docs/PLAN.md` 的 Fixed 条目一起落：浮层的 body 现在自己画表面、圆角和阴影，
  以前要由页面在外面套一层（而且常常漏掉，菜单就透明了）。
