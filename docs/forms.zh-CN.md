# 表单：一个值，几种控件，一个出口

这里的表单是一个 `loom` 围着若干字段。字段是带 `tag` 的 `input`、`picker` 或 `upload`；tag 就是它在 loom 里的名字，也是它打包后的键。字段**自己没有出口**——没有 sink、没有回车即发、没有自己清空——因为发送、清空和计数都是 loom 的事（ADR 0032）。本文是这一对节点的地图：一个字段能是什么、它的值从哪来、什么会离开。loom 的完整机制——字段遍历、触发归属、打包、嵌套与展平、reset、次数、busy 与预填——在独立文档里：[loom](loom.zh-CN.md)。

## 一个字段，几种形态

这一节讲的是单个节点的 `kind`——外观与定义域。而「一个控件由几种行为拼出来」的组合故事是下一节。

两个节点都有 `kind`，而两个 `kind` 回答的是不同的问题（ADR 0050）。这个区分就是整个设计：

    input     一种行为（「往格子里放一个值」）的几种形态 —— 省的是记忆：一种行为，六种样子
    picker    三个共用同一个名字的组件（菜单、滑杆、开关）—— 省的是词汇：一个名字，三样东西

**`input` 的 `kind` 是外观。** `text` / `number` / `password` / `bool` / `button` / `submit`。区间不在这里：区间不是一种形态，它是「沿轨道拖动」那个组件才有的东西。两条值得记住的后果：

- 空的数字框打包 **`null`**，不是 `0`。「没写」和「写了 0」对一个人是两件事，而 `0` 是一个值——第一次画出来时，字段不该替人做决定。
- 框里显示的是人的**草稿**，不是解析结果的拼写。把 `18` 打进一个直连解析值的框：打完 `1`，框里回写 `1.0`，光标跳到末尾，接着打的 `8` 就成了 `1.08`。草稿是一个本地信号，只有当解析值与草稿不一致时才被外部写入替换。
- 数字框左右各一个 `−` / `+`：一次点击是离散动作，立刻落地。空框按一下就得到 `0 ± 1`——空是「没写」，按按钮是写一个数。
- 方向不是 `input` 的变量：写只有一个方向。它属于 `picker`，因为 picker 的动作是枚举。

**`picker` 的 `kind` 是一个组件，定义域随之而来。**

    （缺席）                                           菜单
    kind: text                                        菜单；行来自 `options` 槽
    kind: {type: text, candidates: [solid, dashed]}    把词表写进帧的菜单
    kind: bool                                        开关，不说话
    kind: {type: bool, labels: [关, 开]}                开关说出它的两个词（下标 0 = false）
    kind: {type: number, min: 0, max: 64, step: 1}     滑杆；`step` 缺席 = 连续
    kind: {type: number, min: 1, max: 5, step: 1, unit: star}   梯子：五格，一格一步
    kind: {type: color}                               颜色字段（ADR 0052）
    kind: {type: datetime, lang: zh|en, range?, precision?}   日期时间字段（ADR 0085；RFC 3339 文本）

`min` / `max` 不是可选项：滑杆必须说明它接受哪些数，于是「没有区间的滑杆」写不出来。`step: 0` 读回来是连续，因为 HTML 拒绝 `step="0"`。`candidates` 非空时它就是那些行；只有空的时候才落到 `options` 槽——两个来源、一种形状，从不合并。`labels` 本身就是配对：下标 0 是 `false`、下标 1 是 `true`，所以「说不全」不是一种存在的形状。

**菜单的形状在 `attrs` 里（ADR 0049、ADR 0075）。** `expand` 把行折到当前选择后面，`dir` 选一列行还是一排按钮，`multiple` 允许选多个键，`pill: true` 把菜单画成一条带滑动滑块的横向胶囊（分段控制——同一个菜单的形状，同样的 candidates / options / 单键，不是第二个 kind）。胶囊单选、常显：`pill` 配 `multiple`、`expand` 或纵向 `dir` 在加载期拒绝（`pill_conflict`），配非菜单 kind 同样拒绝。宿主类可用 `--pill-duration`（`var(--motion-duration)`，缺省 180ms）与 `--pill-easing`（`var(--motion-easing)`，缺省 ease）调整滑动；reduced motion 下缩短。


**折叠菜单的弹出位置是两轴 `direction` spot（ADR 0097）。** `attrs.direction: {h, v}` 把打开的菜单摆在触发器相对位置（`h: left|center|right`、`v: top|center|bottom`；默认 `{h: left, v: bottom}`）。`{h: left, v: top}` 向上弹出并翻转触发箭头；`dir` 仍是选项流向。自定义弹层内容（不只是选项行）用 `frame(place: anchor)` 和同一个 spot；独立 picker 不需要 frame 包装。

**菜单可以带 `items` 行模板（ADR 0090）。** `items` 是和 `tiles` 一样的按 `selector` 索引的模板列表：嵌套的 `{type: picker}` 是洞，选项行放进去（洞的 `attrs.class` 叠到行根上）；没有洞时选项行追加在模板自己的 children 之后。它作用于菜单行（平铺菜单和折叠菜单打开后的行），不作用于折叠读数行和 `pill` 分段；行的 `id` 仍是选中 key。固定外框（比如操作列）写在洞外的模板里；用固定尺寸 / `visibility: hidden`（不是 `display: none`）预留空间，这样 hover 或 `:focus-within` 显示时不会让行跳动。从模板里 `button`/`a`/`input`/`select`/`textarea` 内部开始的点击作用于那个控件，不选中行。需要当前行 key 的按行动作留在行内容里；共享模板没有行上下文。多于一个洞或叶子模板根会告警并把行按无模板画出。

**菜单 picker 可键盘导航，Tab 留在字段里（ADR 0107）。** 菜单 picker 的根可聚焦：Tab / Shift+Tab 在选项间移动 `.active` 行（首尾循环；折叠 picker 首次 Tab 打开），Enter 打开关闭的折叠 picker 或选择活动行，Escape 仍关闭折叠 picker。文本类输入框同样消费 Tab：没有候选时多行字段插入字面量 tab，单行字段吞掉该键。放进输入框 `children` 模板里的菜单 picker 就是该输入框的**候选列表（自动补全）**：它没有 loom 字段，Tab / Shift+Tab 移动活动行而 DOM 焦点留在可编辑控件里；Enter（只在有活动行时）或点击会接受该行，把它的可见标签经普通变更路径写进输入框的值。行点击用 `mousedown` 阻止失焦；接受后和键入时清掉活动行。兄弟浮层里的 picker 是独立 picker，不与输入框绑定。
数字型 picker 还有三个可选项，每一个都改变控件而不改变节点：

    unit    一步所用的记号——给了它，区间画成一格格（五颗星）而不是一条轨道；梯子必须落在整数上，
            所以除非另行声明，它的步长是 1
    tint    控件与它点亮那一段的颜色——一个颜色，因为 chip 与刻度是同一个控件；写的是普通 CSS
            颜色，于是它能跟随页面已有的令牌
    quick   让头部成为开关：点一下把值拿掉并记住，再点放回来；记住的值是这个控件自己的手势记忆，
            从不发往任何地方

`type: color` 还是同一个节点：它挑的是一个 `L C H` 三元组，打包成一个字符串，于是 picker 和值仍是一件事，下游也不必知道经过了一个取色器。`slot.placeholder` 可以携带默认三元组：`slot.value` 为空时色块正面把默认值画成幽灵态（字面量 muted、半透明虚线方片），根节点带 `data-state="unset"`、face 带 `is-unset`；显式值按显示精度归约后等于 placeholder 时为 `is-default`（实色 + 灰色圆点）；其它显式值为 `is-custom`（实色 + 主色圆点）。没有 placeholder 时空格子保持原来的 `—` 外观。

菜单 picker 的 `slot.placeholder` 命名默认选项 key（例如 `solid`）。折叠 picker 没有值时，trigger 把该选项行画成 muted 幽灵（`data-state="unset"`、trigger `is-unset`），而不是 `—`；显式值等于默认 key 时是 `data-state="default"` + 灰色圆点，其它显式 key 是 `data-state="custom"` + 主色圆点。没有 placeholder 时空中 trigger 保留 `—`。

`type: datetime` 是日期时间字段（ADR 0085）。`lang` 选日历文字（缺省 `zh` / `en`），`precision` 选从日到秒的精度（`date` / `hour` / `minute` / `second`，缺省 `second`），`range: true` 并列画两块面板（起点与终点）。值是 RFC 3339 文本——点是单条字符串，区间是 `[start, end]`。`kind` 就是"这是日期时间"的声明；由严格 RFC 3339 解析器检查文本（完整日期 `YYYY-MM-DD`，或带 `Z`/`±HH:MM` 的完整时间戳），解析不了就当作空，绝不猜日期。点击打开 top-layer 日历（头部用内联 SVG chevron 按钮切年/月：年为双箭头、月为单箭头，形状不受字体影响；一行显示已选或今天的日期与星期、星期行、六周网格）；精度高于日时，点日期还会弹出可滚动单选滚轮（时/分/秒）的时间面板。选中即写字段并立即发送；`date` 精度的点在点日期后关闭面板。区间的空值是 `[]`，点的空值是 `""`。

打包时的空值只有一条规则——**字段的 kind 决定空值长什么样，别的都不决定**：

    数字（两种节点都一样）   一个数；什么都没写时是 null
    布尔（两种节点都一样）   false
    其余                     ""

## 一个控件，几种行为

一个边打字边弹候选、按回车或按钮才提交的文本框，在多数框架里是一个组件：一个把部分功能禁用掉的 `Combobox`，或者一个按五种可能形态分模式的巨型组件。零件之所以拆不开，是因为框架的行为单位是组件。

这里的行为单位是 loom，而 loom 刻意很小：收集它认领的字段、打包、发送，拥有 `submit` / `sends` / `reset`。全部就这些——于是「有几种行为的控件」就是几个 loom，行为之间是可拆的：

    loom  tag: q   submit: [enter, button]  sink: chat.send   ← 出口：人想表达什么
      loom  tag: value  submit: [change]  sink: chat.suggest   ← 活读：人正在打什么
        input  tag: q  kind: text  emit: {debounce: 250}       ← 击键怎么到达 loom
        picker tag: pick  options: {slot: chat.rows}           ← 行从一个槽里来
      button                                                   ← 只在 [button] loom 里才画

每一件各自负责什么，以及为什么不需要新东西：

- **打字在停顿之后离开。** loom 说 `submit: [change]`，而**字段**说一次击键怎么到达它——`emit: {debounce: 250}` 就是 `emit` 缺席时的意思，`{throttle: ms}` 是另一臂（边打边保持节奏）。击键本身从不被延迟：它写的是字段自己的信号，所以显示是即时的，等的只有帧。
- **候选从槽里回来。** 生产者写页面的两个槽作为回答：行（`picker` 的 `options`）和列表在不在。候选没有任何特殊协议——它就是一次写，picker 画它拿到的东西。
- **回车往上爬，找到拥有它的 loom。** 处理 `submit` 时，从字段自己的 loom 往上走到最近一个声明了该模式的 loom，所以内层（只声明了 `change`）让外层去接回车。同一个走法也是 button 不参与任何事的原因：它找到最近的 `[button]` loom、请它提交，没有就什么都不画。
- **模式可以并用。** 一个 loom 可以声明 `[enter, button]`；不存在「一个 loom 一种触发」的规则。什么都不说就是 `[enter]`。

**`upload` 是第三种字段节点。** 它选择文件、显示每个文件的进度和错误，并把一个引用打包——从不打包字节。值是单条记录 `{name, size?, type?, value?}`（空为 `null`），`multiple` 时是记录数组（空为 `[]`）；`value` 是宿主 `hooks.upload` 函数返回的值。字节归宿主：`mount(el, { hooks: { upload: (file, { id, signal, onProgress }) => Promise } })` 负责搬运（FormData POST、原始 PUT、预签名对象存储都行），渲染器看不到 endpoint。上传进行中，外层 loom 拒绝提交；重新选择会 abort 上一批；失败保留旧值并显示错误消息。`reset: clear` 写节点自己的空值（`null` / `[]`），不是 `{}`。

**带标签的控件用节点组合标签（ADR 0077）。** `upload`、`button`、`link` 接受 `children`；存在且非空时节点渲染进可点击元素——`upload-choose` 按钮、`<button>`、`<a>`。字符串通道（`upload` 的 `placeholder`，`button`/`link` 的 `source`）在 `children` 缺席或为空时作为回退。图标加文字就是一次小组合，不是新属性：`children: [{type: text, source: {default: "↑"}}, {type: text, source: {default: "上传"}}]`，也可以放在带 `flex ac gap` 的 `frame` 里。需要动态标签时，在 `children` 里放一个带 `source` 的 `frame`；`upload.source` 仍是文件记录值，永远不是树。标签是控件的一个片段，不是内容区域（ADR 0077；`docs/data-areas.md`）。

**输入框在自己的盒内携带布局模板（ADR 0082）。** `input` 接受 `children`；节点作为布局画在字段盒内，不是值——`source`/`tag` 仍持有键入的值，children 永不进入打包或 `reset`。模板里嵌套的 `{type: input}` 节点就是洞，标出真实可编辑控件的位置：位置占位符，不是第二个字段（它自己的 `source`/`tag`/`kind`/`multiline`/`emit`/`placeholder` 忽略）；可选的 `attrs.class` 叠到控件根元素上；模板可以嵌套 `frame` 的行/列——例如一个盒里 `[图标, 洞, 按钮]`。没有洞时保持旧布局（children 在可编辑元素之前 = 隐式末尾洞）；多于一个洞是声明错误（记日志、不画字段）。模板是静态布局——不要把洞放进会用 `source` 替换内容的 `frame`。运行时的标签列表是绑定槽的 `tiles`/`frame` 子节点；删除一个标签是页面的组合——chip 的 × 是 `button` 外面套一个小 `loom`（`id` + `sink`、`submit: [button]`），发出 `Outflow {dest, id, data: {}}`，生产者据此回写槽。`30.input-template.yaml` 演示带洞布局和输入模板的 `stack` trait（ADR 0101）：模板根标 `.stack`，尾部控件放进一个嵌套的 `.stack-actions` frame；字段盒宽度不小于 `24rem` 时它们同处一行（内容伸缩，操作组保持不换行的横排并贴在右下角），低于 `24rem` 时由 inline-size 容器查询（`.input-box` 是名为 `input-box` 的容器）把模板内容堆在操作组上方。任何输入模板都可以用同一对 class；有形的 loom 带直接 `.stack` 子节点时也用同一 trait（loom 本身就是盒；ADR 0119）；不用的模板保留自己的布局。页面只写这两个 class——容器查询和操作组规则在 `component.css` 里，不在应用的样式表里。`24.compose.yaml` 与 `28.input-tags.yaml` 演示菜单与旧的 chips-在输入框前布局。多行 `input` 画的是 `<textarea rows="1">` 加 `field-sizing: content`：初始只有一行高，随内容长高，不预留浏览器的两行；有模板时，textarea 只有一行时 `stack` 让尾部控件固定在右下角，换行超过一行后组件给它标 `data-multiline="true"`，操作组在任意宽度下落到内容下方（文字回到一行时重新排回一行）；盒四边使用统一的 `0.35em` 内距，textarea 不额外加自己的垂直内边距，模板行的控件到边框距离相等，页面不需要额外 padding。Enter 有两个互相独立的和弦旋钮：多行 `input` 可以写 `newline: ctrl | alt | shift`，指定原地插入换行的和弦（这个和弦不会到达 loom；两个旋钮写了同一和弦时字段换行优先）；loom 的 `enter` 触发器默认匹配普通 Enter，写了 `attrs.enter_modifier` 则匹配该修饰键 + Enter。其余情况都交给浏览器默认，所以多行 textarea 保留原生换行，不需要额外兜底规则。Tab 不离开文本类字段（ADR 0107）：没有候选行时多行字段插入字面量 tab，单行字段吞掉这个键；模板里的菜单 picker 就是该输入框的候选列表（见上文 picker 节）。

有两件事 loom 做不到，而且两件都是明摆着的、不是藏起来的：

**一个 loom 一个出口。** 一个 loom 一个 `sink`、一个 `id`，而帧里是 `{id, data}`，没有「为什么」。所以「实时送到候选端点、提交送到发送端点」就是两个 loom——不是一个 loom 挂两个目的地。当两次发送无法区分时，组合等于替远端的生产者去猜。

**嵌套 loom 是一个键。** 外层的对象把内层打包后的对象放在内层的 `tag` 下面（ADR 0032 §4），这正是嵌套有价值的原因。所以上面那个草图提交时的负载是 `{q: {q: "…", pick: …}}`：给内层 loom 起名时按整个组合体起，别按字段起，那层包装读起来就是「是谁提交的」。没有 `tag` 的嵌套 loom 什么都不贡献——它会画，但父级既不打包它、也不往它里面走。

闭环用的三个节点都是现成的——`input`、`picker`、`frame`——而且没有一个知道别人的职责：input 不知道候选，picker 不知道自己是搜索菜单，外层 loom 不知道那个按钮是干什么的。删掉任何一个，其余照常工作。这是框架的 `Combobox` 做不到的，也是「一个控件，几种行为」在这里买到的东西。

候选列表就贴着输入框浮出来：`frame` 用 `head`（输入框）、`place: anchor` 加布尔 `open` 槽，这一格跟随槽、同时留在 head 旁边（ADR 0089）。打开是一次写入——生产者的，或页面里某个 sink 的——而每一条退出都清空那个槽：Esc、点外面、按触发器。隐藏时 body 仍然挂着，所以两次打开之间行和滚动位置都还在。浮层关着时按触发器什么都不做，这是故意的：页面没法从空槽里凭空造出一个值，而一个本地「无论如何打开」的位，正是这一格存在要避免的第二个状态。

## 值从哪来

两条路进去，一条是字面量，一条是活的：

    source.default     字段上的字面量，按它的 kind 命名出的形状打包
    loom.source        一个对象槽，按 `tag` 逐级分发（ADR 0064）

`loom.source` 是活的那条，而且这两件事刻意共用同一个通道：

- 在表单被使用**之前**写入，槽就是预填——打开一条记录来编辑。
- 在表单**还在屏上**时写入，同一个槽就是实时更新：`distribute` 写字段信号，声明了该 tag 的 `input`/`picker` 重新渲染，人看到新值，效果和亲手打字完全一样。

让它可以预期的几条细节：

- 分发按 tag 往下走：loom 取 `object[它的 tag]` 再重复，字段取 `object[它的 tag]` 就停。槽值压过 `source.default`；缺席的键让字段保持原样，所以一条不完整的记录是一次不完整的预填，而不是一次重置。
- 自己声明了 `source` 的嵌套 loom 读的是它自己的地址，不是父对象——遍历跳过它。于是同一张表单的两块区域可以各读一条记录。
- 从不回写：人输入的值活在 loom 的字段信号里，经 `sink` 离开。渲染器不会预载那个槽，所以生产者下一次写入不会和渲染器自造的副本打架。
- 没声明 `source` → 没有 effect、没有订阅、挂载时也不打包。静态表单成本为零。
- 这个槽在值面（`vals`），由页面写入（`scope: local` 的 sink）。服务端来的记录是节点写入，不是这条（ADR 0066 §6）。

`refresh` 在挂载时和每次分发之后公布打包后的对象，于是外层 loom 能在内层还没被输入任何东西时就把它打包进去。

## 一个出口

上行归 loom 所有（ADR 0032）：

    sink      打包后的对象去哪
    submit    什么时候离开：enter / button / change —— 几种模式可以并用
    sends     这个 loom 还允许发几次：缺席或 -1 = 不限，0 = 一开始就锁死
              （次数额度，不是速率限制）
    reset     一次发送之后字段变成什么：keep（缺席）/ clear / default

触发时，loom 把内部所有带 `tag` 的字段打包成一个对象，连同自己的 `id`——这次提交的实例——作为一帧发出。嵌套决定了对象的形状与表单一致：`outer > inner(tag: mention) > input(tag: q)` 打包出 `mention`，不是 `q`。没有 tag 的字段根本不在对象里：没有 tag，就没有上行。

**外层展平时例外。** 外层 loom 写 `attrs.flatten: true`，就把直接子 loom 的键拉进自己的作用域，而不是留在子 loom 的 `tag` 下面（ADR 0072）：上面那个组合改打包 `{q: "…", pick: …}`，内层 loom 保留自己的 `change` 出口。只有一层——更深的 loom 仍是子作用域里的一个键，除非子 loom 自己也设置 `flatten`。被拉入的键与父 loom 共用一个键空间：碰撞（两个被拉入的字段，或落到的键撞上自有字段、撞上嵌套 loom 的 tag）在加载时拒绝。

## 表单不做什么

- **结构不由数据驱动。** loom 填值，只有 `frame` 换内容。没有办法让一个槽里的树「析出」一个新字段到表单里。
- **没有客户端校验语言。** 区间活在控件的 `kind` 里，控件执行它做得到的部分（滑杆出不了自己的区间）；任意文本不在渲染端校验——那是对象到达之后生产者的判断。
- **没有逐字段发送。** 字段不能自己离开；能离开的最小单位是 loom。这正是提交有身份的原因，也是 `sends` 与 `reset` 能表达出来的原因。
- **没有第二份状态。** 字段值在字段信号之外没有影子副本：`source` 填它，人往里打字，`sink` 读它，`reset` 重写它，别的什么都不持有副本。