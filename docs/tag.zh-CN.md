# Tag 组件（`tag`）

状态：按 ADR 0111 实现（2026-12-29）。这是 `tag` 节点及其后端协议的独立说明文件；设计记录见
`docs/decisions/0111-tag-component.zh-CN.md`。

## 是什么

`tag` 是一棵标签树对应的路径值控件。值是由 `(id, name)` 对组成的数组；菜单是由生产方提供选项的级联菜单。它是原生 DOM 组件——没有模块 URL，也没有资产目录。

```yaml
- type: tag
  id: "task:t1:tag:tree1"        # 上行 id：生产方用它找到行/标签树
  attrs:
    placeholder: "＋"             # 自绘加号的 aria-label/title（不渲染为文字）
    leaf_only: false             # true：胶囊只显示末级名字
    clearable: true              # 有路径时显示 × 清除控件
  source: { slot: tag.value, default: [[1, "团队"], [2, "设计"]] }
  options: { slot: tag.options }  # 生产方写 ["option", level, [[id, name], ...]]
  sink: { dest: jobs.ops }        # add/delete 手势从这里发出
```

- `slot.value` 是当前路径：`[[id, name], ...]`。没有槽时 `default` 就是字面值。
- `slot.options` 是菜单通道。每次写入替换一级：
  `["option", <level>, [[id, name], ...]]`；`level` 从 1 开始（第 1 级 = 根节点，第 2 级 = 已选第 1 级节点的子节点……）。空选项列表关闭菜单。
- `dest.value` 承载手势：每个手势一个 JSON 数组，放在 `Outflow.data`；组件的 `id` 是 `Outflow.id`。

## 手势与协议

| 手势 | `Outflow.data` | 生产方回复 |
|:--|:--|:--|
| 点胶囊 / 点 `＋` | `["add", []]` | 向 `options` 槽写第 1 级选项 |
| 点选项 `b` | `["add", [b]]` | 把关联更新为 `b`（生产方也可把新路径写入 `slot.value`）；写第 2 级选项，叶子写 `[]` |
| 点选项 `[b, d]` | `["add", [b, d]]` | 更新为 `b/d`；写第 3 级选项或 `[]` |
| 清除 `×` 或删除 | `["delete", [b, d]]` | 从行上删除该路径/前缀；写新的 `slot.value` 路径并关闭菜单 |

生产方按上行 `id`（例如 `task:<job_id>:tag:<tree_id>`）找到行和标签树，校验权限和 scope，更新存储，然后回写 value/options 槽。Fluxen 的数据槽承载一个节点，其 `slot.value.default` 是值，所以生产方发送：

```json
[{"action": "set", "slot": "tag.options",
  "data": {"type": "text",
           "slot": {"value": {"default": ["option", 1, [[1, "团队"], [2, "个人"]]]}}}},
 {"action": "set", "slot": "tag.value",
  "data": {"type": "text",
           "slot": {"value": {"default": [[1, "团队"]]}}}}]
```

`level` 从 1 开始。点击中间节点会选中它并请求其子节点；叶子回复 `["option", level, []]` 关闭菜单。组件从不写 `slot.value`；胶囊始终跟随生产方的值槽。

## 后端对接示例

见 `examples/tag_backend.py`：一个零依赖 Python handler，带内存标签树，实现
`handle(outflow) -> frame`，覆盖 `add []`、`add [b]`、更深的 `add [b, d]` 和 `delete`。运行：

```
python3 examples/tag_backend.py
```

它会打印后端在一次示例点击序列中应发送的帧。随仓可视化示例是 `examples/yaml/44.tag.yaml`（在 stage shell 中先发 `00.forcegraph.yaml`）。

## 样式

`assets/component.css` 拥有 `.tag`、`.tag-trigger`、`.tag-seg`、`.tag-seg.is-leaf`、`.tag-add`、`.tag-clear`、`.tag-mark`、`.tag-pop`、`.tag-scrim`、`.tag-menu`、`.tag-menu-level`、`.tag-option`、`.tag-option.is-selected`、`.tag-empty`。外层 `.tag` 是一个带边框的胶囊（默认 18px 高），里面是无边框、相连的路径分段（内高 14px、10.5px 字、段间 1px 分隔线、末级有底色）和自绘 `+`；自绘 `×` 浮在左边缘，只在悬停或 focus-within 时显示。尺寸可用 `--tag-height`、`--tag-inner`、`--tag-font`、`--tag-mark` 调整。菜单和透明点击遮罩是 top-layer popover（`popover="manual"` + CSS anchor positioning，与 `.picker-pop` 同机制），因此放在带 transform 或被裁剪祖先里的 tag 不会被裁掉，也不会被后面的行盖住；Escape 或点遮罩关闭菜单。根类名是 `--tag-- tag [<id>] _ __ <external>`。
