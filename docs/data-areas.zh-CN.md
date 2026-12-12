# 数据区：容器画什么，从哪里来

一个节点获得内容有两条路：`children`，写在节点书写处；`source`，一个地址，值从外部到达。五个容器对这两者的处理不同，而且这些差异不是任意的——每一个都在回答"数据到达之前画什么"。这份文档是那张地图；权威是 `crates/ui_core/src/components/` 里的文档注释。

## 两个输入

    children          书写处直接给出的节点
    source            {slot: "a.b"}——一个地址，世界往那里写值
    source.default    字面初值，用于 source 是"数据"而非"树"的节点

`source.default` 对 `addon`、`loom` 的字段、以及带值的节点（`text`、`image`）有意义。它不等于 children：default 是节点自己 kind 的值，children 是一棵子树。

## frame——children 就是默认内容

`frame` 是参照物。它的头注释写明了规则：

    bind.value.slot   slot 有值 → 画 slot 里的树（带一次淡入淡出），
                      slot 为空 → 画 children（默认内容）
    没有 source        画 children

也写明了为什么只有一个这样的组件：

    Splitting them into two components amounts to asking the author to predict, while writing
    the layout, whether this block will later be filled with data — and static today, dynamic
    tomorrow, the type would have to change with it. A binding can be added later; a type cannot.

本地值不是树时会打一条 warning，然后落到远侧（`both`）或 children。

## tiles——children 就是 items，或者它们的模板

`tiles` 是列表容器：`fields` 把每个 item 投影成单元格，`header` 给列命名，`window`/`step` 决定台上放几个 item、由谁推进。

一个列表，两个来源：

    有 source    slot 拥有 items；`children` 是 item 模板（`Layout`），按 `selector` 索引，
                 另有一个默认模板给匹配不上的 item
    无 source    children 就是 items——一个 child 一个 item

2026-12-12 之前第二行不存在：没有地址的 `tiles` 什么都不画（"a list channel without an address has no items, not one"）。这让静态表格必须借助 slot，而 `frame` 的注释恰好把这种"预判"判为错误。现在一次写好的表格有行：

```python
h.tiles(
    h.entry(h.text("华东", selector="地区"), h.text("120", selector="销量")),
    h.entry(h.text("华南", selector="地区"), h.text("95", selector="销量")),
    fields=[{"key": "地区", "title": "地区", "width": "6rem"},
            {"key": "销量", "title": "销量", "width": "4rem"}],
    header={"selector": "hd"},
)
```

两种模式下都成立的细节：

- 每个 item 都有 key：item 自己的 `id`，或者按位置出生、之后跟着 item 身份的 `#n`（`tile_keys`）。选择、移除、步进都寻址 key，从不寻址位置。
- `fields[].key` 按单元格的 `selector` 匹配；某个单元格的孩子全是 `entry` 时，它变成更深一层的行（`entry_rows`，每嵌套一层深一行）。
- `window`/`step` 建在 key 上，所以对静态 items 同样有效：固定列表也能分页或轮播。
- `--tile-fields` 承载轨道表（`fields[].width`，`align` 决定格子在轨道里的位置），表头与表体因此不会漂开。

之后再加 source，同一个节点就变成活列表；那一刻 children 转为模板——所以静态表格写素格子，活的表格写带 selector 的格子。

## tree——同样的形状，仍然只认 slot

`tree` 在没有 source 时也返回空 div（`use_source_id` → `None` → 空），它的 children 是行模板。这正是 `tiles` 刚刚取消的那个"没有地址就没有 item"的选择，理由也一样：静态树是合法的页面。这个改动还没做；这一段是记录——它是一个选择，不是定律。

## addon——另一种接口，不是另一种数据区

`addon` 在原地挂载一个外部 ES 模块。source 是模块的 payload，以 CBOR 推送：

    mount(host, data, api, options) / update(id, data) / resize(id, w, h) / unmount(id)

children 不参与绘制——模块拥有自己的渲染循环与输入事件。宿主只提供容器、payload 变更通知与尺寸。图表、3D 场景、编辑器：凡是有自己循环的东西都属于这里，它和 `frame`/`tiles`/`tree` 不构成竞争。

## loom——字段聚合器，不是内容容器

`loom` 没有 `source`。它的 children 静态写死，挂载时被 `collect` 走一遍。

- 字段由自己的 `tag` 命名；字段是带 `tag` 的 `input` 或 `picker`。loom 自己的 `tag` 命名的是"这个 loom 在父级里的名字"，所以嵌套打包成一个 key 而不是摊平的对象（`outer > inner(tag: mention) > input(tag: q)` 打包出 `mention`，不是 `q`）。
- 初值属于字段节点：字段自身的 `source.default`，按字段 `kind` 打包——数字字段打包数字或 `null`（未设置，不是零），开关打包 `false`，其余打包 `""`。loom 不覆盖它们，只收集。
- `refresh` 在挂载时发布打包对象，所以外层 loom 在什么都没输入时也能打包内层。
- 它不能把 slot 的树分派进 children。这里的内容不是数据驱动的：loom 是一组字段被打包外发的地方（`sink`、`attrs.submit`），不是显示内容的地方。

## 怎么选

    结构布局，之后可能绑子树    frame
    item 列表，静态或来自 slot   tiles
    item 树，来自 slot           tree（还没有静态模式）
    自有渲染循环（图表、3D、编辑器）  addon
    要打包外发的字段              loom