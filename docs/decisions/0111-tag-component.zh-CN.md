# 0111 — `tag` 节点：路径值 + 由生产方驱动的选项菜单

[English](0111-tag-component.md) | 简体中文

- 状态：Accepted（2026-12-29）；2026-12-29 已实现
- 修订：协议 20 → 21（新增 Accrete 节点类型）

## 背景

产品需要一个标签控件：值是 `(id, name)` 对的**路径**（每个组件实例对应一棵标签树），菜单由生产方按需加载——点击胶囊请求第 1 级，点击第 1 级选项即选中该路径并请求第 2 级，依此类推。标签不是扁平标量 picker：它有多级、生产方拥有的值槽、生产方喂的选项槽，以及带行/组件 id 的 `add`/`delete` 操作。

ADR 0063 已经把 `tree` 定为原生 DOM 组件（路径 C，无 JS 模块、无 URL）。`tag` 走同一条路线：它是 `ui_core` 里的原生 DOM 组件，不是外部模块。

## 决策

1. **新增根节点 `tag`（不是 `picker` 的 kind）。** `Tag` 有 `id`、`attrs: TagAttr`、`source`（当前路径值）、`options`（生产方喂的菜单通道）和 `sink`（上行）。`TagAttr` 为 `{class, selector, placeholder, leaf_only, clearable}`，未知键拒绝。`picker` 保持标量/扁平列表语义；共享弹层样式只是 CSS 细节，不合并节点。
2. **值形状是对数组。** `source` 携带 `[[id, name], ...]`（id 是 JSON 值，name 是字符串），可来自 `source.default` 或槽。控件是一个外层胶囊，路径画成相连的无边框分段（段间 1px 分隔线，不用 `/` 文字），`leaf_only: true` 只显示末级；空值显示自绘 `+`（不是文字字符；`placeholder` 是它的 aria-label/title）。
3. **每个组件实例一个 options 通道。** 生产方向 `options` 槽写 `["option", level, [[id, name], ...]]`（level 从 1 开始）。非空列表打开该级菜单；空列表关闭菜单。组件只保存浏览器本地菜单状态，从不自己写 `source`——生产方把新路径写进值槽，胶囊跟随。
4. **`sink` 上的内置操作词表。** 每个手势发一个 JSON 数组，上行信封的 `id` 是该节点 id：
   - `["add", []]` —— 打开根菜单；
   - `["add", [id, ...]]` —— 选中/下钻路径（同时选中点击的节点；生产方回复下一级或空列表）；
   - `["delete", [id, ...]]` —— 删除当前路径（或路径前缀）；
   - 清除 × 发 `delete`。
   生产方按上行 `id` 找到行/组件，写 options/value 槽来回复。id 保留其 JSON 类型（数字或字符串）。
5. **渲染与样式。** `ui_core::components::tag` 渲染一个带边框的外层胶囊（默认 18px 高，和 picker 胶囊的 18px 控件高度一致），内部是路径分段（14px 高、10.5px 字、段间分隔线、末级底色）、自绘 SVG `+`，以及浮在左边缘、只在 hover/focus-within 时显示的自绘 SVG `×`。尺寸可用 `--tag-height`、`--tag-inner`、`--tag-font`、`--tag-mark` 自定义属性调整。菜单和透明点击遮罩是 top-layer popover（`popover="manual"`，CSS anchor positioning 锚定胶囊，与 `.picker-pop` 同机制）；Escape 关闭菜单。`assets/component.css` 拥有 `.tag*` 规则（原生 DOM，无模块资产）。类标记：`--tag-- tag [<id>] _ __ <external>`。
6. **文档与示例。** 独立组件说明为 `docs/tag.md`（+ zh-CN），可运行生产方 handler 是 `examples/tag_backend.py`，随仓示例是 `examples/yaml/44.tag.yaml`。`llms.txt` / `llms.zh-CN.md` 列出该节点和线形。

## 否决方案

- **做成 `picker` kind（`kind: path`）。** `picker` 读一个列表槽，打包标量/key 列表；带惰性多级和 add/delete 上行的路径是不同角色，重载 picker 会让每个表单读取方都学两种值形状。
- **用 JS 模块组件。** 行为只是小 DOM 胶囊/菜单，不需要第三方库；原生组件符合 ADR 0063，避免资产/部署/版本链。
- **让组件拥有路径、只通知生产方。** 生产方是事实来源（权限检查、scope 校验、tag-forest 存储）；本地值会在拒绝操作或并发行更新时漂移。
- **把树写死在组件里。** 不同团队有不同标签树；树是生产方数据，只有协议（`option` 元组）是固定的。

## 后果

- `content::PROTOCOL_VERSION` 从 20 升到 21，DevTools 解码器产物重建。
- 生产方必须按 Fluxen 既有数据槽约定发送数据节点（`{"type":"text","slot":{"value":{"default": ...}}}`）写槽；`examples/tag_backend.py` 给出 helper。
- `tag` 依赖生产方校验路径和权限；组件接受任何格式正确的 `option` 元组，只负责渲染。
