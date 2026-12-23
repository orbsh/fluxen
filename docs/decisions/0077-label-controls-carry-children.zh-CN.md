# 0077 — 带标签的控件携带 children，而不是把树塞进 source

状态：**Accepted**（2026-12-17）。

## 问题

`upload`、`button`、`link` 只能显示字符串标签：`upload` 读 `placeholder` Source，`button`/`link` 把
`source` 当标量标签读（非字符串会被转成文本）。上传按钮想放图标加文字、链接想在文字前放个符号，
没有办法表达。`picker` 早已用「选项行就是节点」回答过同类问题，但这三个可点击的带标签控件没有答案。

诱人的捷径是让 `upload.source`（或标签 Source）接受 Accrete 节点。这会把一棵树放进值通道，弄混值
与结构的边界（ADR 0066、ADR 0067）：`upload.source` 是字段的文件记录，节点放进去会被 `records_of`
当文件记录或被忽略。标签是**内容**，不是值。

## 决定

1. **`children` 是这三个控件的标签通道。** `upload`、`button`、`link` 都增加
   `children: Option<Vec<Accrete>>`。存在且非空时，节点用普通的 `render_accrete` 路径渲染进控件的
   可点击元素（`upload` 的 `.upload-choose` 按钮、`button` 的 `<button>`、`link` 的 `<a>`）；原有的
   字符串通道（`upload` 的 `placeholder`；`button`/`link` 的 `source`）在 `children` 缺席或为空时
   作为回退。children 胜过字符串，两者从不合并。
2. **一个共享辅助函数。** `widgets::label_view(ctx, children, fallback)` 对三者实现同一条规则。
   `children` 可以放 `text`、`svg`、`image`、frame 等任何可组合节点，所以图标加文字就是
   `[text("↑"), text("Upload")]` 或一个带 `flex ac gap` 的 `frame`；没有图标词表、没有 `icon` 属性、
   没有新的 CSS 特质。可点击元素本来就是 inline-flex；reset 的 button、`.link`、`.upload-choose`
   加上 `gap: 0.35em`，直接子节点之间自然留出空隙。
3. **动态标签走原有路径。** 生产端需要标签来自槽时，在 `children` 里放一个带 `source` 的 `frame`：
   `frame` 本来就把槽值解析成 Accrete 树（ADR 0031 §1）。没有 Source 变成双形态通道；
   `upload.source` 仍是文件记录，`button`/`link` 的 `source` 仍是字符串回退。
4. **命名角色，而不是把“容器”扩大。** 携带 `children` 的节点并不因此成为内容容器。**内容容器**
   仍是拥有可被世界接管区域的节点（`frame`、`tiles`、`tree`；`panel` 的 body 是它的区域）——它们有槽
   所有权规则（ADR 0067）、列表铸行或 data 区域优先级。`upload`、`button`、`link` 是**带标签的控件**：
   它们的 `children` 是画在控件自己元素里的标签片段，没有区域所有权，没有 `items`，没有槽铸行。
   原来那组不改成“布局容器”：`frame` 是数据区，`tiles`/`tree` 是列表视图，`panel` 是浮层，
   “布局”比它们做的窄。`children` 是通用的节点内容字段，其含义由节点决定：容器上是区域的默认内容，
   带标签控件上是标签。`docs/data-areas.md` 写明这条区分。
5. **无障碍与兼容。** 文本子节点提供可访问名称；纯图标标签由作者负责（加文本子节点或在宿主层给
   aria-label）。没有 `children` 的旧帧在线形状上一字不变；缺席时 `children` 不序列化；`upload`
   仍只是字段（打包/出口仍归 loom）。`input kind: button/submit` 仍是普通 `<input>` + 字符串值；
   富按钮就是 `[button]` loom 里的 `button` 节点。

## 后果

- `examples/yaml/27.label-children.yaml` 以图标符号加文字演示 link、button、upload 标签；
  `crates/accrete/tests/serialize.rs` 钉住线字段与缺席时的省略。
- 三个控件通过同一个辅助函数渲染 children；原有字符串行为不变（实测：children 文本
  `↗link with children`、`↑button with children`、`⇪upload with children`，20px 字号下 gap `7px`）。
- `picker` 不需要改：选项行本来就是节点（`row_views`/`pill_views` 画选中行与折叠面）。
  `picker kind: bool` 的 labels 仍是字符串；`input` 没有标签通道——它的 `children` 是字段盒内的
  内部布局内容（ADR 0082 修订），不是标签。
- 术语地图：内容容器（区域/所有权）对带标签控件（组合标签）。`docs/data-areas.md` 里渲染器的
  “容器”词表保持原范围；不改名 frame/tiles/tree。
