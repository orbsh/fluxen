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

- `sink` 是打包对象要去的地方。`sink.dest` 指定远端上行；`scope: local` 写入页面的 `vals` 表（`merge: true` 时把打包对象的成员合并进槽根，ADR 0106）。没有 `sink` 的 loom 只是一个分组，从不发送。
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

## 3. 常规流程：渲染，然后离开

帧是自顶向下渲染的，提交沿同一条路往回走。一个普通表单——`loom > input(tag q) + button`——走五步：

1. 外层 `loom` 先渲染。`loom_` 创建自己的 `LoomState`（`parent = ctx.loom`），并用 `collect_scope` 遍历子节点，在这个 state 里生成 `Field`：`input` 贡献 `q`，`button` 什么都不贡献。Field 是 loom 持有的信号；字段没有自己的 `LoomState`。
2. loom 用 `ctx.loom` 指向这个 state 来渲染子节点。input 把信号绑到 `fields["q"]` 并画出自己；按钮在此刻查找 `nearest(ctx.loom, button)` 并记住这个 loom。
3. 输入直接写字段信号。`emit` 稳定之后，`field_changed` 查找 `nearest(ctx.loom, change)`；没有 loom 声明 `change` 就什么也不发。
4. 在 input 上按 Enter 或按下按钮，查找 `nearest(ctx.loom, enter|button)`；最近的声明者调用 `submit`。
5. `submit` 取消待定定时器，刷新嵌套 mirror，检查 locked/busy，把字段信号打成一个对象，经 sink 发出（或写入 local 槽），扣 `sends`，并按后序 reset 已打包的字段。

其余都是这五步的变体：嵌套 loom 在向下的路上追加 state，并加入父级 `children` 列表，好让 reset 在提交后向下走；`flatten` 改变哪些 state 拥有哪些字段信号；`input.children` 改变 input 渲染什么，不改变字段遍历。没有 `children` 的 input 就是第 2 步没有模板——它仍是外层 loom 里的一个字段，从来没有自己的 state。

## 4. Loom 收集什么：字段遍历

`collect_scope` 按顺序遍历 loom 的子节点。它的规则属于线上契约，不是某个控件的实现细节：

- 带非空 `tag` 的字段节点贡献一个字段，键就是 `tag`。
- 字段节点会让遍历**停下**。`collect_scope` 不进入 `input` 的 `children`。输入框模板是布局，不是作用域：模板里带 tag 的字段不会被收集，模板里的嵌套 loom 也不会向外层 loom 的打包对象贡献键；那个嵌套 loom 仍然会渲染，有 sink 时仍然是自己的发送者。
- 未设置 `flatten` 时，直接子 loom 按自己的 `tag` 贡献一个字段，值是它自己打包的对象。没有 `tag` 的子 loom 什么都不贡献：它会渲染，但父级既不打包它，也不进入它的内部。
- `attrs.flatten: true` 时，父 loom 改为进入直接子 loom，把它们的字段键拉进自己的作用域。只有一层：更深的 loom 仍是子作用域里的一个键，除非那一层自己也有 `flatten: true`。被拉入的子 loom 沿用父 loom 的字段条目——同一组信号持有值——所以输入、`reset` 和 `source` 分发走同一条路。自己声明了 `source` 的被拉入子 loom 仍读自己的地址，父 loom 的分发跳过它的键。
- 一个展平的作用域只有一套键空间：重复键（两个被拉入的字段、被拉入字段撞上自有字段、被拉入的键撞上嵌套 loom 的 tag）在加载时拒绝；若帧绕过了加载检查，渲染器会记 `loom flatten: duplicate key …` 并保留先出现的键。
- 其他容器（`frame`、`tiles`、`tree` 等）继续向子节点递归；frame 的 `head` 在 `children` 之前遍历。`id` 和 `dest` 永远不是键；只有 `tag` 命名字段或嵌套分组。

因此 `loom(submit: [enter, button]) > loom(submit: [change], tag: mention) > input(tag: q) + picker(tag: pick)` 打包为 `{mention: {q: "…", pick: …}}`；外层 loom 加 `flatten: true` 后打包为 `{q: "…", pick: …}`，内层仍保留自己的 `change` 出口。

## 5. 触发：最近的声明者胜出

一次触发沿 `Ctx.loom` 的父链——从字段或按钮所在的 loom 经 `parent` 往上——寻找**最近的、声明了该模式的 enclosing loom** 并停下。所以一次交互只发一次：嵌套 loom 不会让父 loom 再发一次，父级的模式也抢不走内层的出口。查找走的是 loom 树，不是 Accrete 子节点树，尽管节点渲染子节点时会继续传递 `ctx.loom`。

**Enter（`enter`）**是缺省模式。同一个键上有两个独立的和弦旋钮：多行 `input` 可以设 `newline: ctrl`/`alt`/`shift`（该和弦原地插入换行，不到达 loom）；loom 的 `enter` 触发器默认匹配普通 Enter，写了 `attrs.enter_modifier` 则匹配该修饰键 + Enter。字段先消费自己的 `newline` 和弦；否则把和弦交给最近外层、匹配该和弦的 `enter` 触发器，只有被消费的 Enter 才阻止默认行为。没有匹配的 loom（或字段没有 tag）时走浏览器默认——多行 textarea 插入换行，单行字段没有换行行为。

**按钮（`button`）**在渲染时寻找最近的、`submit` 集合包含 `button` 的 enclosing loom。不在这样的 loom 里时，`button` 节点什么都不画——按了也没有地方发。按下后调用那个 loom 的提交：打包对象归该 loom，上行 `id` 也是该 loom 的 `id`；按钮自己的 `id` 存在时只是节点身份，不是请求身份。

按钮放在 `input.children` 里**不改变它属于哪个 loom**。模板 children 用同一个 `Ctx` 渲染，所以按钮看到的 `ctx.loom` 链和盒外兄弟节点完全相同：把按钮挪进盒内只是布局变化，不是作用域变化。推论是，同一个盒里要放第二个动作按钮，必须给它自己的出口——把它的 `button` 包进一个自带 `sink` 和 `submit: [button]` 的嵌套 `loom`，并且不要给这个嵌套 loom 写 `tag`，让它读起来是一个动作而不是字段。它不贡献打包键的原因是输入框已经让外层字段遍历停下（tag 在那里也不会被读）。按钮于是命中更近的 loom，外层发送 loom 不受影响。如果停止按钮没有被这样一个嵌套 loom 包住，它会命中外层发送 loom 并触发发送。

**Change（`change`）**由字段驱动。每次编辑先立刻写入字段自己的值（屏幕不等），然后由字段的 `emit` 决定 loom 多久听到：缺席即 `{debounce: 250}`；`{debounce: 0}` 每次击键都发；`{throttle: ms}` 第一次立即发，之后每个窗口最多一次，窗口关闭时带上最后一个值。change 同样解析最近的声明了 `change` 的 loom。任何模式的 submit 都会在打包前取消待定的 debounce/throttle 定时器，所以 Enter 或按钮不会带上旧值；reset 也取消定时器，晚到的击键不能让已清空的值复活。loom 卸载时也会清掉打开着的定时器：定时器运行在响应式 owner 之外，不能等字段信号已经释放后再触发。

## 6. 打包与上行帧

提交时 loom 先取消待定定时器，刷新嵌套 loom 的镜像，再按遍历顺序打包自己拥有的全部字段；有 sink 时发出一帧。打包对象是 `{tag: value, ...}`：自有字段取当前信号值；嵌套 loom 按自己的 `tag` 填入它打包的对象（父 loom 展平时则直接填入被拉入的字段）。没有 tag 的字段不出现；`id` 与 `dest` 永不成为键。

上行 Outflow 是 `{dest, id?, data}`：`dest` 来自 loom 的 `sink.dest`，`id` 是 loom 的 `id`（有时才出现），`data` 是打包对象。local sink 把打包对象写进页面的值面，而不上发。没有 sink 的 loom 什么都不发；其中的字段仍属于它自己的作用域。

## 7. 发送之后：reset、sends、busy

**Reset** 会询问 loom 打包过的每个字段——包含嵌套 loom——发送后变成什么：

- `keep`（缺席）：保持原值。
- `clear`：每个字段按自己的形状写空值（`""`、`null`、`false`、`[]`、`{}` 按 kind）。
- `default`：回到开始时字段的值（字段自己 `source.default` 的类型化值）。

一次提交是一个对象，所以善后也是一个决定：父 loom 清空时，它嵌套 loom 拥有的输入框也要清空。自己发送的嵌套 loom 只对自己的子树施加自己的 reset，绝不向上。reset 按后序执行，子级清空后的打包先落进父级的槽，再刷新父级。`clear` 只在 `enter`/`button` 下讲得通；`change` 模式的 loom 若清空，每次击键都会把字段清空——这一点只写在文档里，不做强制。

**Sends** 是页面本地计数。每次真正离开的发送（存在 sink）扣一次；归零后该 loom 的字段被禁用、提交被拒绝、由它驱动的按钮渲染为 disabled。自己带 sink 的嵌套 loom 是自己的所有者：它自己的 `sends`（或无限）管它，祖先用光次数不会让它闭嘴。没有 sink 的嵌套 loom 打包进父 loom、从不自己发送，所以计数归最近的、有 sink（或声明了 `sends`）的祖先。次数是本地状态，不是权限：刷新后重新开始，服务端仍是最终权威。

**Busy** 是上传的情况：一个 `upload` 字段有事务在途中时，会把每个 enclosing loom 标记为 busy；提交被拒绝、按钮渲染为 disabled，直到这批上传完成或失败。`submit` 先检查 locked 与 busy，然后取消待定定时器、refresh、发送与扣次数，最后 reset 字段。

## 8. 来源：从对象槽填充字段

`loom.source` 指定值面（`vals`）上的槽，由页面的 `scope: local` sink 写入。分发按 tag 逐层下降：loom 取对象本身，字段取 `object[它的 tag]` 后停止，嵌套 loom 取 `object[它的 tag]` 再重复。缺席的键让字段保持原样——不完整的记录是部分预填，不是重置。自己声明了 `source` 的嵌套 loom 读自己的地址，被父级遍历跳过。分发设置字段信号，所以表单在屏上时写入的记录和亲手输入效果一样。它从不回写：字段值活在 loom 的字段信号里，经 `sink` 离开。没有声明 `source` 就没有 effect、没有订阅、挂载时也不打包。`refresh` 在挂载时和每次分发之后公布打包对象，让外层 loom 在内层还没被输入任何东西时也能打包它。

## 9. 组合多种行为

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
    - type: frame
      attrs: {place: anchor, direction: {h: left, v: bottom}}
      open: {slot: compose.menu, scope: remote}
      head:
        type: input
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

打字只到达内层 loom 的 `change` 出口，把 `{q, pick}` 上行到 `compose.suggest`。Enter 和模板里的按钮解析到外层 loom，上行同样的形状到 `compose.send`。`flatten` 让外层对象保持扁平，同时内层仍拥有 `change`。picker 画生产者写进 `compose.rows` 的内容；frame 因为生产者把布尔槽 `compose.menu` 写成 true 而打开。删掉 picker，它就是搜索框；删掉内层 loom，它就是回车提交的表单。

同样的组合把**停止**按钮放在同一个输入框里、发送按钮旁边：停止按钮是自己的嵌套 loom，带 `sink` 和 `submit: [button]`、不写 `tag`，所以外层对象不增加键，按压命中更近的停止 loom。输入模板里 chip 的 × 也是同样的小嵌套 loom（`id` + `sink`，`submit: [button]`），上行 `Outflow {dest, id, data: {}}`，让生产者重写槽。可运行示例是 `24.compose.yaml`、`28.input-tags.yaml` 和 `30.input-template.yaml`。

## 10. Loom 不做什么

- **没有 form 元素，也没有原生提交。** loom 画的是 `div`；`sink.dest` 是上行地址，`tag` 是字段名。没有 URL、method 或浏览器表单提交。wrapper 是交互作用域而不是布局盒子：默认 `flex: 0 0 auto`（ADR 0105），只有在 `attrs.class` 里声明 `grow` 时才吃父级的剩余空间。
- **结构不由数据驱动。** loom 填值；只有 `frame` 换内容。槽里的树不能向表单「析出」一个新字段。
- **没有客户端校验语言。** 区间活在控件的 `kind` 里，控件执行它做得到的部分；任意文本是对象到达后生产者的判断。
- **没有逐字段发送。** 能离开的最小单位是 loom。这正是提交有身份、`sends` 与 `reset` 能表达的原因。
- **没有第二份状态。** 字段信号之外没有影子副本：`source` 填它，人输入它，`sink` 读它，`reset` 重写它，别的什么都不持有副本。
- **错误和完成不是节点状态。** 拒绝、busy 提示、完成都是应用自己画的东西，不是 loom 的状态。

## 11. 案例分析：frame + picker 的弹出菜单

菜单太常用，所以折叠 `picker` 保留自己的弹层；摆放词表仍与 `frame` 共用。`PickerAttr.direction` 是两轴 spot（`{h, v}`），默认 `{h: left, v: bottom}`；`{h: left, v: top}` 向上弹出并翻转触发箭头。picker 仍拥有选项行、选中和 `dir`（选项流向）；`direction` 是弹出位置，不是第二条流向设置。

body 不只是选项行时，用 `frame(place: anchor)`：head 是触发器，body 是它的 children；`FrameAttr.direction` 用同一个 spot 摆 body。`33.popup-menu.yaml` 同时演示两者：独立折叠 picker 向上弹出，以及 body 带标题和 picker 的 frame + picker。

```yaml
picker(expand: true, direction: {h: left, v: top})          # 常用菜单，picker 自己拥有弹层
frame(place: anchor, direction: {h: left, v: bottom})       # 自定义 body：仍是 frame + picker
  head: 触发器
  children: [... picker ...]
```

两个弹层都是顶层元素，用 CSS anchor positioning 贴住各自的触发器；`data-pos` 是 spot token（`tl`…`br`），由 `component.css` 映射为 `position-area`。默认（不写 `direction`）保持下方、起始对齐的菜单；独立 picker 不额外套壳。

## 12. 案例分析：输入框里带按钮的复合输入框

`24.compose.yaml` 把所有例外放在一起：外层提交 loom、内层 change loom、展平作用域、锚定 frame、带洞的输入框布局模板，以及活在模板里的动作按钮。按渲染顺序走一遍。

```yaml
loom(tag: q, sink: compose.send, submit: [enter, button], flatten: true)
  loom(tag: value, sink: compose.suggest, submit: [change])
    frame(place: anchor, head: input, open: {slot: compose.menu})
      input(tag: q, emit: debounce 250)
        children: frame[ input(hole), button(发送), loom(sink: chat.stop, submit: [button])(button(停止)) ]
      picker(tag: pick, options: compose.rows)
```

1. 外层渲染。创建外层 `LoomState`（`parent = none`）。带 `flatten: true` 的 `collect_scope` 走进子 loom，到达它的 input `q` 和 picker `pick`；input 会让遍历停下，所以模板里的 frame、发送按钮和停止 loom 在这次遍历里都看不见。外层 `fields` 是 `q` 和 `pick`。
2. 内层渲染。外层用 `ctx.loom = outer` 渲染子 loom。因为父级展平，`pulled` 为真：内层 state 沿用外层的 `q`、`pick` 条目（同一组信号），`parent = outer`，sink 是 `compose.suggest`，模式只有 `change`；它把自己加入 `outer.children`，然后渲染 frame。
3. 输入框渲染。frame 的 head 里的 input 不创建 `LoomState`。它绑定共享的 `q` 信号，并用 `ctx.loom = inner` 渲染模板 children。模板里嵌套的 `input` 是洞：外层 input 把它替换成唯一的真实控件；不存在第二个字段。
4. 按钮与 Enter。发送按钮由模板直接渲染，所以它捕获的 `ctx.loom = inner`。内层没有声明 `button`；沿父链最近的声明者是 `outer`，因此按下时提交外层，把 `{q, pick}` 发到 `compose.send`。在真实 input 上按 Enter 从同一条 `inner` 链开始，在 `outer` 解析到 `enter`。打字只到达内层的 `change` 出口（250 ms debounce 之后），把 `{q, pick}` 发到 `compose.suggest`。
5. 停止 loom。模板渲染到嵌套的停止 `loom` 时，这个节点创建 `LoomState`，`parent = inner`，把自己加入 `inner.children`，并在自己的 `ctx.loom` 下渲染它的按钮。按停止命中的是停止 loom，向 `chat.stop` 发 `{}`。因为外层字段遍历停在 input，停止 loom 不在外层也不在内层的 `fields` 里；不写 tag 是描述上的选择，不是挡住键的原因。
6. 没有模板。把 input 的 `children` 删掉，第 1 步与第 3 步只是不再出现那个 frame 和按钮：input 仍是共享作用域里的 `q` 字段，仍然没有任何 `LoomState` 挂在它身下。

这两次遍历从不合流：`collect_scope` 在 loom 节点处生成静态的 `Field` 列表；渲染执行模板、把 `ctx.loom` 穿过模板里实际存在的节点，只给 `loom` 节点创建 state。这就是为什么 `input.children` 里的按钮保留的是外层 loom 链，却不向打包对象贡献任何东西。

## 参考

- ADR：[0032 — loom 收集字段](decisions/0032-a-loom-gathers-fields.zh-CN.md)、[0072 — 展平的 loom 拉取子 loom 的键](decisions/0072-a-flattening-loom-pulls-its-child-looms-keys.zh-CN.md)、[0082 — 输入框盒内的 children](decisions/0082-children-inside-the-input-box.zh-CN.md)、[0089 — frame 就是区域](decisions/0089-a-frame-is-the-area.zh-CN.md)。
- 相关文档：[forms](forms.zh-CN.md) 记录字段 kind 与控件；[interaction patterns](interaction-patterns.zh-CN.md) §4 展示一个字段套多层 loom 的组合；`llms.txt` / `llms.zh-CN.md` 是简短作者指南。
- 代码：`crates/ui_core/src/components/loom.rs`（`collect_scope`、打包）、`crates/ui_core/src/hooks.rs`（`nearest`、`submit`、`enter_pressed`、`field_changed`、reset）、`crates/ui_core/src/widgets/input.rs`（字段 + 模板 + Enter/change）、`crates/ui_core/src/widgets/button.rs`（button → 最近的 `[button]` loom）、`crates/ui_core/src/components/area.rs`（head/open/place 区域）。