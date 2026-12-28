# 0108 — tiles 查询操作与 FoF 表格交接

状态：**已接受**（2026-12-28，已实现）。wire/schema 变化：tiles `attrs.view`（默认本地 scope 的视图绑定）与查询值。

## 背景

`tiles` 是 fluxen 的数据列表容器：列表槽中的带键行、可选的 `fields` 投影、`window`/`step` 与行模板。`frame` 是单个数据区域的容器；行数据的排列归 `tiles`，所以行级视图操作属于这里，不属于使用它的应用。ADR 0031 §4 已经写过排序和分页跟在 `fields` 之后，但一直没有实现。

FoF 的 v2 `TableModel`/`TableViewState` 目前是唯一带 UI 的表格集成：FoF Addon 模块（`options.table`）用 `workspace_table_model` 自己创建 DOM `<table>`，带排序、本地过滤、分页、列显隐、选择/悬停/焦点和单元格编辑。它作为独立的 DOM 表和 FoF gallery 仍然有用，但把通用的数据视图问题复制进了一个外部模块，也违背 fluxen 的规则：表格是二维 `tiles`，不是 `<table>`。

用户裁决：

- FoF Addon/gallery 保留独立的 DOM 表；
- fluxen `tiles` 自己实现通用的数据操作（排序、过滤、分页），二维网格和一维卡片墙都要支持；
- fluxen 的表格显示改成 `tiles`；FoF 在 fluxen 中不再渲染表格；
- 查询语义与 FoF 对齐，避免 FoF 模型和 fluxen tiles 越走越远。

## 决定

1. **行查询操作归 `tiles`。** `tiles` 增加作用于有序列表槽行的通用视图查询：排序键、过滤 predicate、页/页大小（或在过滤结果上的等价 offset/window）。同样的操作在带 `fields`（二维表）和不带 `fields`（一维卡片墙）时都有效；卡片墙也要排序过滤，`frame` 不增加列表查询操作。
2. **行寻址是通用的，不限于表格。** 二维模式下查询键使用 `fields[].key`，即 entry 子节点的 selector。一维模式下查询键通过 selector/数据路径表达式（ADR 0106）指向行节点内部的值，这样卡片墙不用把每一行伪装成 entry 网格也能按字段排序。缺失或没有的值按 null 比较。排序和过滤不改变行的 id/key；过滤只是视图，不是删除，也不是上行。
3. **排序语义明确且共用。** 排序是稳定的多键 `{field, order}` 列表，order 为 `asc`/`desc`（与 FoF 表格的 wire 词表一致）；后续键打破平局；全序一致地处理数字、字符串、布尔、null 与混合类型。null/缺失值的顺序是契约的一部分，和 FoF 的 `Datum::cmp_total` 顺序一致，同批行在两处实现得到同一顺序。
4. **过滤语义是一套封闭词表。** predicate 语法就是 FoF 表格的集合：比较（`eq`/`ne`/`lt`/`le`/`gt`/`ge`）、`and`/`or`/`not`、`is_null`/`not_null`、`in`、`like`（通配符 `*` 与 `?`，可选 `ignore_case`，整串锚定）和 `between`（数值闭区间）。缺失字段使正向比较失败；`is_null` 匹配缺失或 null。词表与边界用共享测试向量钉住，不靠两处各写一套慢慢漂移。
5. **分页是视图状态，不是新容器。** 页大小和页索引在过滤与排序之后生效；页大小为 `0` 表示过滤后的全部行；越界页夹到最后一页。现有 `window`/`step` 仍是布局/开窗机制（窗口可以显示固定数量的行并按 key 步进）；查询的页投影先于布局窗口应用。除非宿主决定把查询发给远端数据源，否则它是本地展示状态。
6. **视图状态就是普通的槽值。** 排序、过滤、分页是通过现有 `Source` 规则读取的槽值（默认本地 scope，未写 scope 即本地），所以控件用普通 `input`/`picker`/`loom` 节点组合，远端也可以预置视图。没有藏在特殊控件节点里的每表状态。二维叶子表头单元格在存在 `view` 时可点击：点击按 `升序 → 降序 → 关闭` 切换该字段排序，并写同一份视图状态（local slot 走合并写，字面量视图走本地覆盖）；这是通用查询之上的便利，不是新节点类型。
7. **FoF 边界。** FoF 保留 `TableViewState`、`TableModel`、`TableSource`/`TableQuery` 和独立 DOM 表（`options.table`）作为模型与独立渲染器。fluxen 中 FoF Addon 只渲染图表；fluxen 页面用 `tiles` 显示表格。FoF 的 workspace 级能力——图表/表格共享的 `selection`/`hover`/`focus`、`shared_filter`、`table_page_scope`、远端分页和单元格编辑 action——不是通用列表布局，留在 FoF 的 workspace/宿主适配层，通过宿主单独交换。`tiles` 拥有本地视图查询；通过共享 workspace action 联动图表和表格是宿主的问题，不是 `tiles` 的属性。
8. **本 ADR 不做。** `tree` 的查询（层级需要同级作用域）、远端/服务端排序分页，以及 `tiles` 的完整表格编辑面。封闭的 predicate/排序词表与 FoF 通过规范和测试向量对齐，不通过两个仓库之间的运行时依赖。

## 后果

- fluxen `tiles` 示例和 `docs/data-areas.md` 增加 `d1`/`d2` 的排序过滤分页行为；没有视图查询的现有静态 `tiles` 不变。
- FoF Addon 表格模式留给 FoF gallery 和独立宿主；fluxen 示例（`37.fof.table.yaml`、`walkthrough_fof.py`）的表格面迁移到 fluxen `tiles`，FoF 在 fluxen 中不再渲染表格。
- FoF 和 fluxen 各自保留共享查询语义的实现；parity 测试必须覆盖排序顺序（含 null/缺失和混合类型）、所有 predicate 操作符、`like` 通配与大小写行为、页夹取以及 `page_size: 0`。
- 实现会在 accrete tiles schema/wire 上扩展视图查询表示与视图状态绑定；不引入新组件名。
