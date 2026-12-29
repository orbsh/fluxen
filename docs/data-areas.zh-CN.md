# 数据区：容器画什么，从哪里来

一个节点放内容有四个位置：`children`（这张图自己的内容——容器的默认值）、`items`（行模板）、`source`（一个地址，值从外部到达）、`source.default`（带值节点的字面初值）。各容器的区别在于它接受其中哪几个，以及 source 接管这块区域时怎么处理。这份文档是那张地图；权威是 `crates/ui_core/src/components/` 里的文档注释、ADR 0020、ADR 0067 与 ADR 0090。

## 四个输入

    children          书写处直接给出的节点：默认内容，或者默认的 item
    items             行模板（`RowLayout`）：按 `selector` 一份模板，外加一个默认（ADR 0020、ADR 0090）
    source            {slot: "a.b"}——一个地址，世界往那里写值
    source.default    字面初值，用于 source 是「数据」而非「树」的节点

`items` 出现在画行的容器 `tiles`、`tree` 与 `picker` 上（picker 用于菜单行，不作用于折叠后的读数行和 pill 分段）。`source.default` 对 `addon`、`loom` 的字段、以及带值的节点（`text`、`image`）有意义；它是节点自己 kind 的值，不是一棵子树——容器上写在**布局里**会被拒，因为容器的默认值是它的 `children`。

`children` 不只是容器的区域。**带标签的控件**（`upload`、`button`、`link`）也携带 `children`，但那里它是画在控件自己元素里的标签；`source` / `placeholder` 仍是字符串回退（ADR 0077）。`input` 携带的 `children` 是**字段盒内的布局模板**，不是值——嵌套的 `{type: input}` 节点就是洞，真实可编辑控件填在洞里（位置占位符，不是第二个字段；可选的 `attrs.class` 叠到控件根元素）；没有洞时 children 仍画在可编辑元素之前；`source` / `tag` 仍是值通道，children 不参与打包与 reset（ADR 0082）。它们都不是内容容器：没有区域、不铸列表、不接受 `items`。“容器”一词仍指内容区域节点（`frame`、`tiles`、`tree`）；不改名成“布局容器”，因为 `frame` 是数据区并可选携带 head/open/place（ADR 0089）、`tiles`/`tree` 是列表视图。`children` 的意思是“这个节点的内容”：容器上是区域的默认内容，带标签控件上是标签，字段上是盒内布局模板。

## 一个所有者（ADR 0067）

三个内容容器不再带合并策略：`attrs.mode` 没了，图里的默认值与世界的行之间的关系由动词承担，不由字段承担。默认值的语义随槽的种类而定（ADR 0067）：

    data 槽（frame）    槽里有节点 → 画它；槽里没有 → 读 source.default
                        默认值在渲染期读，绝不写进 slot——值没有增量语义，覆盖是唯一的关系（ADR 0020 §9）
    list 槽（tiles、    容器首次渲染时，children 铸成槽里的行；此后槽就是这张列表——
    tree）              append 接在后面，set 把它整张换掉

由此得出两种用法，而它们在首次渲染之后是同一种：**静态**（写 children、不绑 source、什么都不推）与**动态**（空容器，每一行都以动作到达）。混着的形态——默认值带着追加在它后面的行——成立，因为默认值被铸了一次，之后就是普通行，`remove`、`move`、带 id 的 `patch` 和别的行一样够得着。最终只应有世界那些行的容器，用一次 `set` 整表写，铸出来的行里没有图里那些——不需要手工搬运。

list 槽只带一个位：铸了没有。`None` = 未铸，下次渲染时图里的 `children` 说话；`Some(rows)` = 已铸，行可以为空。`set []` 把它写成空的——区域归世界，什么也不画；`set` 的空形态（无 `data`）删掉条目，区域回到未铸，下次渲染重新铸。

`children` 属于一张图：画**共享**或**动态**列表的容器不写它——同一张列表的两个视图差别在 `items`，不在起始行——第二个容器绑已铸的名字时画槽并告警（记在本来就记「谁写了哪个名字」的地方——`reflux dests`、`/status`）。而且它是**存在的行**，不是空态：已铸且零行的槽什么都不画，「还没有行」是它自己的节点，永远不是列表的一员。

画出来的行留住它的节点（ADR 0068）。身份是这张表给行的键——它的 `id`，或到达时铸一次的键（树行按路径）——所以一次 `patch` 只重画那一行，焦点、滚动和其余的行都停在原处；一次 `append` 只造一个节点，不是全部重造。

## 写一个槽

`set` 是整槽写，载荷形状决定它的意思（ADR 0067）：

    data: {type: …}      一个节点 → data 表
    data: [{type: …}]    一个 list 槽的行，整表写；`[]` 写成空的并接管这块区域（铸出的默认行不回来）
    data: null / 缺省     名字离开所有表，默认值重新画出来

行一级的写是各动作自己的事：

    append    一行或一批（`data: {…}` / `data: [{…}]`）；`position` 是整批的一个落点，行从它起按线上顺序排列
    remove    一行，按 id
    move      一行，按 id，换到另一个位置——节点不重建
    patch     行内（或任意节点内）的一个值，按 JSON Pointer；`id` 锚定该行

对所有动作用成不变的细节：

- 每一行都是 Accrete 节点；行的身份是它自己的 `id`（`""` = 按位置的行）。`set` 拒绝 data 内 id 重复的帧，`append` 拒绝列表里已有的 id——包括从图里铸进来的那些行，首次渲染之后它们就是这张列表自己的行——`remove`/`move` 拒绝不存在的 id：错误停在边界上，不流到 keyed diff。
- `position` 从锚定端数起：`0` = 末尾（即追加），正数从尾部往里数，负数从头部数；越界拒绝，绝不夹取（ADR 0005）。
- 已铸且为空的 list 槽什么也不画：默认 items 不回来，因为它们已被铸成行、并被一次整表 `set` 换掉。只有 `set` 的空形态（无 `data`）把区域交还给那张图，它在下次渲染时重新铸。

## frame——children 就是默认内容

`frame` 是参照物。它的头注释写明了规则：

    bind.value.slot   slot 有值 → 画 slot 里的树（带一次淡入淡出），
                      slot 没有 → 画 children（默认内容）
    没有 source        画 children

也写明了为什么只有一个这样的组件：

    Splitting them into two components amounts to asking the author to predict, while writing
    the layout, whether this block will later be filled with data — and static today, dynamic
    tomorrow, the type would have to change with it. A binding can be added later; a type cannot.

本地值不是树时会打一条 warning，然后落到远侧（`both`）或 children。

## tiles——children 是默认 items，items 是模板

`tiles` 是列表容器：`fields` 把每个 item 投影成单元格，`header` 给列命名，`window`/`step` 决定台上放几个 item、由谁推进。

一张列表，三个输入：

    children          默认 items——一个 child 一个 item
    items             行模板：按 `selector` 索引的模板，另有一个默认给匹配不上的行
    source            列表 slot；这张图在首次渲染时把默认 items 铸进去，此后槽里的行就是列表

没有 source 时默认 items 就是列表——一次写好的表格有行。有 source 时，同样这些行在首次渲染被铸进槽，所以那之后（甚至之前）到达的 `append` 是延长这张表，而不是替换它：

```python
h.tiles(
    h.entry(h.text("华东", selector="地区"), h.text("120", selector="销量")),
    h.entry(h.text("华南", selector="地区"), h.text("95", selector="销量")),
    fields=[{"key": "地区", "title": "地区", "width": "6rem"},
            {"key": "销量", "title": "销量", "width": "4rem"}],
    header={"selector": "hd"},
)
```

任何组合下都成立的细节：

- 每个 item 都有 key：item 自己的 `id`，或者按位置出生、之后跟着 item 身份的 `#n`（`tile_keys`）。选择、移除、步进都寻址 key，从不寻址位置。
- `fields[].key` 按单元格的 `selector` 匹配；某个单元格的孩子全是 `entry` 时，它变成更深一层的行（`entry_rows`，每嵌套一层深一行）。
- `window`/`step` 建在 key 上，所以对默认 items 同样有效：固定列表也能分页或轮播。
- `--tile-fields` 承载轨道表（`fields[].width`），表头与表体因此不会漂开。`fields[].align` / `valign` 在轨道内摆放单元格内容（单元格盒始终填满轨道）；`attrs.rules` 画 `outer-horizontal` / `outer-vertical` / `inner-horizontal` / `inner-vertical` 的任意子集（ADR 0094）——entry 轴规则画在行盒上，字段轴规则落在轨道间隙正中，缺省 = 不画线。
- `attrs.overflow`（ADR 0099）是几何溢出轴：`grow`（缺席默认；不换行，区域沿主轴变大）、`wrap` / `wrap-reverse`（交叉轴行，反向镜像）、`stack`（只用于一维 `dir: row*`：低于 `24rem` CSS 断点时直接子项各占一行）。二维网格只接受缺席/`grow`；`wrap`/`wrap-reverse`/`stack` 在加载时被拒。ADR 0110：`tiles` 本身按流向自动成为滚动视口（col/wall 为 `overflow-y: auto`，row 为 `overflow-x: auto`），有界列表不需要 `.scrolly`。
- `attrs.min_column`（ADR 0096，ADR 0099 修订）是 `overflow: wrap` 的 CSS 长度参数，用于一维卡片墙（`d1`）：等宽列铺满一行（`repeat(auto-fill, minmax(min(<value>, 100%), 1fr))`），不完整的最后一行空位留在末尾。它只在 `overflow: wrap` 且 `dir` 缺席/`row` 时有效；`fields`、非 `row` 的 `dir`、其他或缺席的 `overflow` 在加载时拒绝。没有 `min_column` 的 flex `d1` 仍用于按内容定宽和按行独立分布。
- `header.side: start | end`（ADR 0099；仅二维）把表头放在字段轴的起始/末端一侧；`wrap-reverse` 不再移动表头。`header` 与 `rules` 都要求非空 `fields`（否则加载时拒绝）。
- `attrs.follow`（ADR 0099；缺席 = `true`，显式 `false` 关闭）是无窗口滚动列表的显式尾部跟随自动策略；与 `window` 同现在加载时拒绝。
- `attrs.indicator: top | bottom | left | right`（ADR 0100；缺席 = `bottom`）是带窗口列表的内置分页细长条状态显示：每个条目/位置一条细长条，高亮窗口的第一个条目（激活全不透明，其余半透明；flex 按比例分长度；`--tiles-indicator-inset/gap/length/width/color/dim/offset` 调样式）；不接收输入、不写槽。无 `window` 时拒绝。`step: {slot}` 仍是入口控制；目前没有对外的 `key`/`index`/`total` 状态输出字段。
- 模板必须是容器：它的 `children` 会被行整段替换。叶子类型当模板会画出空壳且不警告（ADR 0020 §7）。

之后再加 source 不会改变节点的形状：模板留在 `items`，默认 items 在绑定后的首次渲染被铸进去——此后 `append` 延长这张列表，整表 `set` 换掉它。必须是世界那些行的表格，用一次 `set` 写，或者干脆不写 `children`（那就不铸任何行）。需要带 selector 格子的行是活行；静态表格写素格子即可。

## tree——同样的形状

`tree` 接受同样的三个输入：`children` 是默认根（行的 `id` 就是它的路径 `a/b`，嵌套就是前缀），`items` 是行模板（洞是 `{type: tree}`，规则同 `tiles`），`source` 是行来自的那个 list 槽——`children` 在首次渲染被铸进去，世界的行接在后面。所有结构操作都以一条 uplink 离开（`sink` 上的 `{op: "move" | "delete" | "check", ...}`）。

## addon——另一种接口，不是另一种数据区

`addon` 在原地挂载一个外部 ES 模块。source 是模块的 payload，以 `acc` 通用值层字节推送（ADR 0080）：

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

children 不参与绘制——模块拥有自己的渲染循环与输入事件。宿主只提供容器、payload 变更通知与尺寸。图表、3D 场景、编辑器：凡是有自己循环的东西都属于这里，它和 `frame`/`tiles`/`tree` 不构成竞争。

## loom——字段聚合器，不是内容容器

`loom` 没有 `items`。它的 children 静态写死，挂载时被 `collect` 走一遍；`source` 只填这些字段的**值**，从不改它们的关系（ADR 0064）。

- 字段由自己的 `tag` 命名；字段是带 `tag` 的 `input`、`picker` 或 `upload`（upload 的值是文件记录，字节由 `hooks.upload` 承载——ADR 0074）。loom 自己的 `tag` 命名的是"这个 loom 在父级里的名字"，所以嵌套打包成一个 key 而不是摊平的对象（`outer > inner(tag: mention) > input(tag: q)` 打包出 `mention`，不是 `q`）。`attrs.flatten: true` 改为把直接子 loom 的键拉进父级自己的作用域——只有一层，共用一个键空间，碰撞在加载时拒绝（ADR 0072）。
- 初值属于字段节点：字段自身的 `source.default`，按字段 `kind` 打包——数字字段打包数字或 `null`（未设置，不是零），开关打包 `false`，其余打包 `""`。loom 不覆盖它们，只收集。
- `loom.source` 是一个**对象槽**，按 `tag` 逐层分发：字段取 `object[field.tag]`，嵌套 loom 取 `object[loom.tag]` 再按同一规则分发子对象。槽里的值压过 `source.default`，所以同一个字段既承载预填（表单使用前写的槽）也承载活值（表单在屏幕上时写的槽）。没有声明 source 时不创建 effect、不订阅信号。
- `refresh` 在挂载时发布打包对象，所以外层 loom 在什么都没输入时也能打包内层——每次分发之后同样再发布一次。
- 它不能把 slot 的树分派进 children。这里结构不是数据驱动的：frame 替换内容，loom 填充值。上行是 `sink` + `attrs.submit`，source 只是下行。

字段那一侧——一个字段能是什么、值从哪来、什么会离开：`docs/forms.md`。

## 怎么选

    结构布局，之后可能绑子树        frame
    item 列表：静态、模板化或来自 slot   tiles
    行树：静态或来自 slot            tree
    自有渲染循环（图表、3D、编辑器）   addon
    要打包外发的字段                loom
