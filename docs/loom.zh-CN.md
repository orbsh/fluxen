# Loom：收集字段，一个出口

Loom 是一组字段的行为单元。它收集自己认领的字段，按 `tag` 命名，把值打成一个对象，并拥有出口——什么时候离开、去哪里、发送之后字段变成什么、还能发几次（ADR 0032）。字段自己没有出口：没有 sink、没有回车即发、没有自己清空。正因为发送归 loom，一个带多种行为的控件才是若干 loom 的组合，而不是一个挂了模式开关的组件。

字段的 kind 与控件形态在 [forms](forms.zh-CN.md) 里。本文讲 loom 机制本身：字段收集、触发的归属、打包、reset、次数、预填、嵌套，以及按钮和输入框模板在 loom 树里的位置。

## 1. 节点

```yaml
- type: loom
  id: subscribe
  tag: group              # 只有嵌在另一个 loom 里时才读
  sink: {dest: account.subscribe}
  source: {slot: draft}   # 值面的对象槽，可选
  attrs:
    submit: [enter, button]
    reset: clear
    sends: 3
    flatten: true
  children: [...]
```

- `sink` 是打包对象要去的地方。`sink.dest` 指定远端上行；`scope: local` 写入页面的 `vals` 表（可带 `path`）。没有 `sink` 的 loom 只是一个分组，从不发送。
- `attrs.submit` 是触发集合：`enter`、`button`、`change`。缺席即 `[enter]`；只有一种模式时可以写裸字符串；多种模式可以并用。
- `attrs.reset` 是一次发送之后字段变成什么：`keep`（缺席）、`clear`、`default`。
- `attrs.sends` 是次数，不是速率限制：缺席或 `-1` 不限，`0` 一开始就锁死；每次真正发出的提交扣掉一次。
- `attrs.flatten` 把直接子 loom 的键拉进本 loom 自己的作用域（ADR 0072）。
- `id` 是这次提交的身份——上行帧带的 `id`，生产者据此对上回答。它永远不是字段键。
- `tag` 是这个 loom 嵌套时向外层贡献的键；顶层 loom 的 `tag` 不会被读取。
- `source` 从值面的对象槽填充字段；它只带值，不带结构。

## 2. 字段用 `tag` 加入 loom

字段是 `input`、`picker`、`upload`。字段带着 `tag` 就加入外层 loom：tag 就是它打包时的键。没有 tag 的字段只是显示节点（或没有上行的本地可编辑状态）：不进打包对象，在它上面按 Enter 也没有出口。字段本身没有 `sink`。

字段只管值本身的事：`source`（显示什么）、`kind`（元素与解析，以及这种形状的空值）、`emit`（一次击键多久通知到 loom）、`placeholder`，以及 `input` 的 `children`（盒内布局模板，ADR 0082）。布局与值是两件事；`children` 永不进入打包或 `reset`。

`clear` 写入的空值跟随字段的 kind：number → `null`，bool → `false`，upload → `null`（`multiple` 时 `[]`），多选 picker → `[]`，其余 → `""`。

## 3. Loom 收集什么：字段遍历

`collect_scope` 按顺序遍历 loom 的子节点。它的规则属于线上契约，不是某个控件的实现细节：

- 带非空 `tag` 的字段节点贡献一个字段，键就是 `tag`。
- 字段节点会让遍历**停下**。`collect_scope` 不进入 `input` 的 `children`。输入框模板是布局，不是作用域：模板里带 tag 的字段不会被收集，模板里的嵌套 loom 也不会向外层 loom 的打包对象贡献键；那个嵌套 loom 仍然会渲染，有 sink 时仍然是自己的发送者。
- 未设置 `flatten` 时，直接子 loom 按自己的 `tag` 贡献一个字段，值是它自己打包的对象。没有 `tag` 的子 loom 什么都不贡献：它会渲染，但父级既不打包它，也不进入它的内部。
- `attrs.flatten: true` 时，父 loom 改为进入直接子 loom，把它们的字段键拉进自己的作用域。只有一层：更深的 loom 仍是子作用域里的一个键，除非那一层自己也有 `flatten: true`。被拉入的子 loom 沿用父 loom 的字段条目——同一组信号持有值——所以输入、`reset` 和 `source` 分发走同一条路。自己声明了 `source` 的被拉入子 loom 仍读自己的地址，父 loom 的分发跳过它的键。
- 一个展平的作用域只有一套键空间：重复键（两个被拉入的字段、被拉入字段撞上自有字段、被拉入的键撞上嵌套 loom 的 tag）在加载时拒绝；若帧绕过了加载检查，渲染器会记 `loom flatten: duplicate key …` 并保留先出现的键。
- 其他容器（`frame`、`panel`、`case` 等）继续向子节点递归。`id` 和 `dest` 永远不是键；只有 `tag` 命名字段或嵌套分组。

因此 `loom(submit: [enter, button]) > loom(submit: [change], tag: mention) > input(tag: q) + picker(tag: pick)` 打包为 `{mention: {q: "…", pick: …}}`；外层 loom 加 `flatten: true` 后打包为 `{q: "…", pick: …}`，内层仍保留自己的 `change` 出口。

## 4. 触发：最近的声明者胜出

一次触发沿 `Ctx.loom` 的父链——从字段或按钮所在的 loom 经 `parent` 往上——寻找**最近的、声明了该模式的 enclosing loom** 并停下。所以一次交互只发一次：嵌套 loom 不会让父 loom 再发一次，父级的模式也抢不走内层的出口。查找走的是 loom 树，不是 Accrete 子节点树，尽管节点渲染子节点时会继续传递 `ctx.loom`。

**Enter（`enter`）**是缺省模式。在带 tag 的 `input`/`textarea` 上按 Enter，会从字段自己的 loom 往上解析 `enter`。多行字段 Enter 提交、Shift+Enter 换行；单行字段没有换行行为。不带 tag 的字段没有出口，按 Enter 什么都不发生。

**按钮（`button`）**在渲染时寻找最近的、`submit` 集合包含 `button` 的 enclosing loom。不在这样的 loom 里时，`button` 节点什么都不画——按了也没有地方发。按下后调用那个 loom 的提交：打包对象归该 loom，上行 `id` 也是该 loom 的 `id`；按钮自己的 `id` 存在时只是节点身份，不是请求身份。

按钮放在 `input.children` 里**不改变它属于哪个 loom**。模板 children 用同一个 `Ctx` 渲染，所以按钮看到的 `ctx.loom` 链和盒外兄弟节点完全相同：把按钮挪进盒内只是布局变化，不是作用域变化。推论是，同一个盒里要放第二个动作按钮，必须给它自己的出口——把它的 `button` 包进一个自带 `sink` 和 `submit: [button]` 的嵌套 `loom`，并且不要给这个嵌套 loom 写 `tag`，让它读起来是一个动作而不是字段。它不贡献打包键的原因是输入框已经让外层字段遍历停下（tag 在那里也不会被读）。按钮于是命中更近的 loom，外层发送 loom 不受影响。如果停止按钮没有被这样一个嵌套 loom 包住，它会命中外层发送 loom 并触发发送。

**Change（`change`）**由字段驱动。每次编辑先立刻写入字段自己的值（屏幕不等），然后由字段的 `emit` 决定 loom 多久听到：缺席即 `{debounce: 250}`；`{debounce: 0}` 每次击键都发；`{throttle: ms}` 第一次立即发，之后每个窗口最多一次，窗口关闭时带上最后一个值。change 同样解析最近的声明了 `change` 的 loom。任何模式的 submit 都会在打包前取消待定的 debounce/throttle 定时器，所以 Enter 或按钮不会带上旧值；reset 也取消定时器，晚到的击键不能让已清空的值复活。

## 5. 打包与上行帧

提交时 loom 先取消待定定时器，刷新嵌套 loom 的镜像，再按遍历顺序打包自己拥有的全部字段；有 sink 时发出一帧。打包对象是 `{tag: value, ...}`：自有字段取当前信号值；嵌套 loom 按自己的 `tag` 填入它打包的对象（父 loom 展平时则直接填入被拉入的字段）。没有 tag 的字段不出现；`id` 与 `dest` 永不成为键。

上行 Outflow 是 `{dest, id?, data}`：`dest` 来自 loom 的 `sink.dest`，`id` 是 loom 的 `id`（有时才出现），`data` 是打包对象。local sink 把打包对象写进页面的值面，而不上发。没有 sink 的 loom 什么都不发；其中的字段仍属于它自己的作用域。

## 6. 发送之后：reset、sends、busy

**Reset** 会询问 loom 打包过的每个字段——包含嵌套 loom——发送后变成什么：

- `keep`（缺席）：保持原值。
- `clear`：每个字段按自己的形状写空值（`""`、`null`、`false`、`[]`、`{}` 按 kind）。
- `default`：回到开始时字段的值（字段自己 `source.default` 的类型化值）。

一次提交是一个对象，所以善后也是一个决定：父 loom 清空时，它嵌套 loom 拥有的输入框也要清空。自己发送的嵌套 loom 只对自己的子树施加自己的 reset，绝不向上。reset 按后序执行，子级清空后的打包先落进父级的槽，再刷新父级。`clear` 只在 `enter`/`button` 下讲得通；`change` 模式的 loom 若清空，每次击键都会把字段清空——这一点只写在文档里，不做强制。

**Sends** 是页面本地计数。每次真正离开的发送（存在 sink）扣一次；归零后该 loom 的字段被禁用、提交被拒绝、由它驱动的按钮渲染为 disabled。自己带 sink 的嵌套 loom 是自己的所有者：它自己的 `sends`（或无限）管它，祖先用光次数不会让它闭嘴。没有 sink 的嵌套 loom 打包进父 loom、从不自己发送，所以计数归最近的、有 sink（或声明了 `sends`）的祖先。次数是本地状态，不是权限：刷新后重新开始，服务端仍是最终权威。

**Busy** 是上传的情况：一个 `upload` 字段有事务在途中时，会把每个 enclosing loom 标记为 busy；提交被拒绝、按钮渲染为 disabled，直到这批上传完成或失败。`submit` 先检查 locked 与 busy，然后取消待定定时器、refresh、发送与扣次数，最后 reset 字段。

## 7. 来源：从对象槽填充字段

`loom.source` 指定值面（`vals`）上的槽，由页面的 `scope: local` sink 写入。分发按 tag 逐层下降：loom 取对象本身，字段取 `object[它的 tag]` 后停止，嵌套 loom 取 `object[它的 tag]` 再重复。缺席的键让字段保持原样——不完整的记录是部分预填，不是重置。自己声明了 `source` 的嵌套 loom 读自己的地址，被父级遍历跳过。分发设置字段信号，所以表单在屏上时写入的记录和亲手输入效果一样。它从不回写：字段值活在 loom 的字段信号里，经 `sink` 离开。没有声明 `source` 就没有 effect、没有订阅、挂载时也不打包。`refresh` 在挂载时和每次分发之后公布打包对象，让外层 loom 在内层还没被输入任何东西时也能打包它。

## 8. 组合多种行为

因为一个 loom 只有一个 sink、一个 id、一个出口，一个带多种行为的控件就是围着同一批字段的多个 loom。最典型的形状是边打字边补全、Enter 或按钮发送的搜索框：

```yaml
- type: loom
  attrs: {submit: [enter, button], flatten: true}
  sink: {dest: compose.send}
  children:
  - type: loom
    tag: value
    attrs: {submit: [change]}
    sink: {dest: compose.suggest}
    children:
    - type: panel
      attrs: {place: anchor, direction: D}
      shown: {slot: compose.menu, scope: remote}
      children:
      - type: input
        tag: q
        emit: {debounce: 250}
        children:
        - type: frame
          attrs: {horizontal: true, class: [flex, ac, gap-sm]}
          children:
          - type: input            # 洞：真实控件填在这里
          - type: button           # 命中外层 [enter, button] loom
            source: {default: 发送}
      - type: picker
        tag: pick
        options: {slot: compose.rows, scope: remote}
```

打字只到达内层 loom 的 `change` 出口，把 `{q, pick}` 上行到 `compose.suggest`。Enter 和模板里的按钮解析到外层 loom，上行同样的形状到 `compose.send`。`flatten` 让外层对象保持扁平，同时内层仍拥有 `change`。picker 画生产者写进 `compose.rows` 的内容；panel 因为生产者写了 `compose.menu` 而打开。删掉 picker，它就是搜索框；删掉内层 loom，它就是回车提交的表单。

同样的组合把**停止**按钮放在同一个输入框里、发送按钮旁边：停止按钮是自己的嵌套 loom，带 `sink` 和 `submit: [button]`、不写 `tag`，所以外层对象不增加键，按压命中更近的停止 loom。输入模板里 chip 的 × 也是同样的小嵌套 loom（`id` + `sink`，`submit: [button]`），上行 `Outflow {dest, id, data: {}}`，让生产者重写槽。可运行示例是 `24.compose.yaml`、`28.input-tags.yaml` 和 `30.input-template.yaml`。

## 9. Loom 不做什么

- **没有 form 元素，也没有原生提交。** loom 画的是 `div`；`sink.dest` 是上行地址，`tag` 是字段名。没有 URL、method 或浏览器表单提交。
- **结构不由数据驱动。** loom 填值；只有 `frame` 换内容。槽里的树不能向表单「析出」一个新字段。
- **没有客户端校验语言。** 区间活在控件的 `kind` 里，控件执行它做得到的部分；任意文本是对象到达后生产者的判断。
- **没有逐字段发送。** 能离开的最小单位是 loom。这正是提交有身份、`sends` 与 `reset` 能表达的原因。
- **没有第二份状态。** 字段信号之外没有影子副本：`source` 填它，人输入它，`sink` 读它，`reset` 重写它，别的什么都不持有副本。
- **错误和完成不是节点状态。** 拒绝、busy 提示、完成都是应用自己画的东西，不是 loom 的状态。

## 参考

- ADR：[0032 — loom 收集字段](decisions/0032-a-loom-gathers-fields.zh-CN.md)、[0072 — 展平的 loom 拉取子 loom 的键](decisions/0072-a-flattening-loom-pulls-its-child-looms-keys.zh-CN.md)、[0082 — 输入框盒内的 children](decisions/0082-children-inside-the-input-box.zh-CN.md)、[0030 — 面板是两个轴](decisions/0030-a-panel-is-two-axes.zh-CN.md)（锚定菜单）。
- 相关文档：[forms](forms.zh-CN.md) 记录字段 kind 与控件；[interaction patterns](interaction-patterns.zh-CN.md) §4 展示一个字段套多层 loom 的组合；`llms.txt` / `llms.zh-CN.md` 是简短作者指南。
- 代码：`crates/ui_core/src/components/loom.rs`（`collect_scope`、打包）、`crates/ui_core/src/hooks.rs`（`nearest`、`submit`、`enter_pressed`、`field_changed`、reset）、`crates/ui_core/src/widgets/input.rs`（字段 + 模板 + Enter/change）、`crates/ui_core/src/widgets/button.rs`（button → 最近的 `[button]` loom）、`crates/ui_core/src/components/panel.rs`（锚定 shown 面板）。
