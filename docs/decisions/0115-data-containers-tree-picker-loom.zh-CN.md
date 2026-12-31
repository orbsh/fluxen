# 0115 — 数据容器、树并入 tiles、picker 选项与 loom 盒

- 状态：已记录（设计决定；只有 ADR 0114 的行下钻已实现）
- 日期：2026-12-30

## 背景

设计对话讨论了 `frame`、`tiles`、`tree`、`picker`、`loom`、chips、列表槽之间的关系。结论并
没有全部实现。这里集中记下来，避免下一轮重新推导或再次混淆两类容器。

## 决策

1. **两类容器分开。** `frame` 是布局容器：`children` 是内容，单值。`tiles` 是数据容器：`source`
   是列表槽，`children` 是默认行（一槽一主，ADR 0067），`items` 是行模板（按 `selector` + 默认），
   `attrs.fields` 把它切成二维网格，行是 `entry`。`picker` 是值字段，不是布局容器；它的 `options`
   是第二值的列表槽，也就是数据容器语义，而且它支持多选。`loom` 是第三种形态：**有形容器**（盒）——
   可选边框、均匀内边距、stack 布局、头/中/尾三区，内部正常绑定字段/source；`input` 不应再单独
   拥有边框/stack（「有形的 loom」）。已落地：`LoomAttr.box`/`stack`（线上键 `box`/`stack`）、直接子节点 `role: tail`、直接子节点或分组容器下一层内的 `role: removable`（悬停 `×` 壳；有 `dest.remove` 时点击发索引事件），以及 `dest.add`（末尾 `+`，发 `Outflow {dest, id, data: {}}`）。
2. **列表槽是森林，没有单一根。** 列表槽装 `Vec<Accrete>`；每行是普通节点，可以带自己的 `children`
   块（acc v0.12）或 entry 子节点（二维网格）。树就是森林，不需要合成根节点。content store 不需要新表：
   `set`/`append`/`remove`/`move` 照旧寻址顶层行；子树随行一起走，子树内部的修改走 JSON Pointer 的
   `patch`（或下面的路径 id 约定）。删除/移动任意深度子节点要新增规则，不是新增存储。
3. **`tree` 并入 `tiles`。** 列表数据容器只留一个，不是两个。`tree` 节点类型（及线上变体）退役；
   它的属性（`indent`、`guides`、`draggable`、`deletable`、`check`、`collapsed`）折进 `TilesAttr`，
   树形态变成 `tiles` 在层级行上的一种模式。两种层级编码按数据形态分开：(a) 扁平行、`id` 是路径
   （`a/b`），结构由前缀和列表顺序推导——现有的 tree 模式；(b) 二维网格的 `entry` 层级（字段的直接子节点
   是 entry），子行不画在表内——行保留自己的字段并显示 `▸` 有子级 glyph，点击把子级作为表格下钻
   （ADR 0114）。勾选状态是行值投影（JSON Pointer），展开是浏览器状态，结构手势走 `sink`。
4. **`picker` 的 options 用 tiles 数据容器形状（已落地，协议 28；`children` 默认行 + `options` 槽 + `roles` 模板；`kind.candidates` 与显式 `children` 冲突）。** 候选行来自 `children`（默认选项）或 `options`
   列表槽（写入后以槽为准）；行模板用同一套模板机制，`items` 在 `tiles`、`picker` 和退役的 `tree`
   里统一改名为 `roles`。树形候选数据画成多级菜单，层级规则同前（路径前缀；数据容器带嵌套 children
   时按 children）。picker 的选中值仍是 `source`（`multiple` 时为列表）；options 是第二条数据通道。
5. **命名清扫（待办）。**
   - 行模板列表 `items` 改名 `roles`——已落 `tiles`（协议 25）；`picker` 的 `items` 等 picker 那轮再说。模板的 `selector` 已改名 `role`——全节点属性覆盖落地（`attrs.selector` → `attrs.role`，模板、字段、表头/entry 钩子、宏、trait 方法 `get_role` 统一；协议 26）。`Field.selectors`（格子的额外 class token，不是角色）保留不改。
   - 显示值 **`chips`**：`slot.value` 是字符串数组（单个字符串在内部包装成单元素数组，没有单独的单值路径），显示成分段按钮组，每个数组元素一段，绝不对字符串按 `/` 切分。`attrs.part` 选最后一段（`-1`）、全部（`0`）或第一段（`1`），默认 `0`。`chips` 只显示——没有 `dest`、没有状态、没有悬停控件。删除/添加壳归有形的 `loom` 暂存区，走和任何其它子节点（图片、frame、chips）相同的 role 机制：子级（直接或分组内一层）的 `role: removable` 得到悬停 `×`，点击发 loom 的 `dest.remove`、载荷 `{index}`；loom 的 `dest.add` 画末尾 `+`，发 `Outflow {dest, id, data: {}}`。不在暂存 role 里的组件没有删除语义（商品卡片里的图片没有 `×`）。
   - `entry` 仍是 `tiles` 字段项的名字；格子里纯二维网格嵌套不是下钻对象。
6. **协议影响。** 把本记录落成实现项时，退役 `tree` 变体、`items`/`selector` 改名 `roles`/`role`
   会改线上形状，需要抬 `content::PROTOCOL_VERSION` 并刷新解码器 wasm。`picker` options 改为
   `children` + 槽形状、tree chrome 并入 `tiles` 都要先有自己的 plan 项再动代码。

## 后果

- ADR 0114 只实现了决策 3(b)（二维网格的行下钻）；本记录其余部分仍是待实现设计，不是已落地代码的声明。
- 后续列表/树/picker 工作先对照本记录确认，不要重新决定容器语义。
