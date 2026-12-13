# 数据区：容器画什么，从哪里来

一个节点放内容有四个位置：`children`（这张图自己的内容——容器的默认值）、`items`（行模板）、`source`（一个地址，值从外部到达）、`source.default`（带值节点的字面初值）。各容器的区别在于它接受其中哪几个，以及 source 接管这块区域时怎么处理。这份文档是那张地图；权威是 `crates/ui_core/src/components/` 里的文档注释、ADR 0020 与 ADR 0067。

## 四个输入

    children          书写处直接给出的节点：默认内容，或者默认的 item
    items             行模板（`Layout`）：按 `selector` 一壳一份，外加一个默认（ADR 0020）
    source            {slot: "a.b"}——一个地址，世界往那里写值
    source.default    字面初值，用于 source 是「数据」而非「树」的节点

`items` 只出现在 `tiles` 与 `tree` 上——只有这两个容器画行列表。`source.default` 对 `addon`、`loom` 的字段、以及带值的节点（`text`、`image`）有意义；它是节点自己 kind 的值，不是一棵子树——容器上写在**布局里**会被拒，因为容器的默认值是它的 `children`。

## 一个所有者（ADR 0067）

三个内容容器同一条规则：

    slot 有值 → 画它——这块区域归世界
    slot 没有 → 画 children——这张图的默认内容

没有 `attrs.mode`，也没有合并策略。容器要么**静态**用（写 children、不绑 source、什么都不推），要么**动态**用（空容器，每一行都以动作到达）。混着用是写得出来的，而且是一笔交易：生产者有两份写入代码（往布局里插、往槽里推），也有两份读取——对整份数据集的分析要把两个来源合起来。数据大体静态、只是偶尔更新时，这笔钱值得付。渲染器仍然一块区域一个所有者，所以世界的第一次写入接管这块区域，之后的更新是整张列表——聊天那种形状属于载荷而不属于合并：历史一次 `append` 成批（或一次 `set`），之后每条新消息再追加。

默认值在渲染期读，绝不写进 slot：slot 是数据平面，把行预载进去的渲染器在下一次写入或重放时分不清哪些行是自己放的（ADR 0020 §9）。空也只有一种——空槽与没人写过的槽是同一个状态，因为默认值填满两者。

## 写一个槽

`set` 是整槽写，载荷形状决定它的意思（ADR 0067）：

    data: {type: …}      一个节点 → data 表
    data: [{type: …}]    一个 list 槽的行，整表写；`[]` 就是清空
    data: null / 缺省     名字离开所有表，默认值重新画出来

行一级的写是各动作自己的事：

    append    一行或一批（`data: {…}` / `data: [{…}]`）；`position` 是整批的一个落点，行从它起按线上顺序排列
    remove    一行，按 id
    move      一行，按 id，换到另一个位置——节点不重建
    patch     行内（或任意节点内）的一个值，按 JSON Pointer；`id` 锚定该行

对所有动作用成不变的细节：

- 每一行都是 Accrete 节点；行的身份是它自己的 `id`（`""` = 按位置的行）。`set` 拒绝 data 内 id 重复的帧，`append` 拒绝列表里已有的 id，`remove`/`move` 拒绝不存在的 id——错误停在边界上，不流到 keyed diff。
- `position` 从锚定端数起：`0` = 末尾（即追加），正数从尾部往里数，负数从头部数；越界拒绝，绝不夹取（ADR 0005）。
- 空列表会把默认 items 重新画出来：这就是「世界在这里没有数据」的意思。只想装世界的行的容器，在布局里就写成空的，而不是事后再清空。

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
    items             行模板：按 `selector` 索引的壳，另有一个默认给匹配不上的行
    source            列表 slot；世界一旦写它，槽里的行就是列表

没有 source 时——以及在世界第一次写入之前——默认 items 就是列表，所以一次写好的表格有行：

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
- `--tile-fields` 承载轨道表（`fields[].width`，`align` 决定格子在轨道里的位置），表头与表体因此不会漂开。
- 模板必须是容器：它的 `children` 会被行整段替换。叶子类型当模板会画出空壳且不警告（ADR 0020 §7）。

之后再加 source 不会改变节点的形状：模板留在 `items`，默认 items 留着当兜底。动态表格是另一种形状——不写 `children`，第一帧起就由 `rows`/`append` 填。需要带 selector 格子的行是活行；静态表格写素格子即可。

## tree——同样的形状

`tree` 接受同样的三个输入：`children` 是默认根（行的 `id` 就是它的路径 `a/b`，嵌套就是前缀），`items` 是行模板，`source` 是行来自的那个 list 槽（写过之后）。所有结构操作都以一条 uplink 离开（`sink` 上的 `{op: "move" | "delete" | "check", ...}`）。

## addon——另一种接口，不是另一种数据区

`addon` 在原地挂载一个外部 ES 模块。source 是模块的 payload，以 CBOR 推送：

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

children 不参与绘制——模块拥有自己的渲染循环与输入事件。宿主只提供容器、payload 变更通知与尺寸。图表、3D 场景、编辑器：凡是有自己循环的东西都属于这里，它和 `frame`/`tiles`/`tree` 不构成竞争。

## loom——字段聚合器，不是内容容器

`loom` 没有 `items`。它的 children 静态写死，挂载时被 `collect` 走一遍；`source` 只填这些字段的**值**，从不改它们的关系（ADR 0064）。

- 字段由自己的 `tag` 命名；字段是带 `tag` 的 `input` 或 `picker`。loom 自己的 `tag` 命名的是"这个 loom 在父级里的名字"，所以嵌套打包成一个 key 而不是摊平的对象（`outer > inner(tag: mention) > input(tag: q)` 打包出 `mention`，不是 `q`）。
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
