# 0089 — frame 就是区域：内容、head、显式 open 与 place

Status: **Accepted** (2026-12-23)
Date: 2026-12-23
Repo: fluxen

## 背景

`frame` 一直是始终存在的内容盒（children 或数据树 `source`），`panel` 是出现/消失的区域，有两条轴（`place: inline|anchor|viewport`，以及由 `shown` 槽或本地开关决定是否存在）。这留下两个都是“带 children 的区域”的节点，只按能否出现/消失来分。这个划分还缺一个真正的折叠组件：`panel inline` 没有 head/body 之分（折叠时只剩图标，全部 children 都是 body），所以“折叠只显示一行摘要、展开显示全部”无法表达。显隐又从槽是否非空推导（“空即不存在”），把内容值和区域存在性混在一起：空列表或空文本是合法内容，非空 body 也可以被隐藏。

表单问题从另一面暴露同一形状：带边框标签、控件和错误提示的字段壳，就是一个始终存在的 head/body 盒。如果盒子可以有 head/body 且可以始终存在，`frame` 和 `panel` 就是同一个区域的两种写法。

## 决定

1. **`frame` 是唯一的内容/区域节点，删除 `panel`**（不做兼容别名，不保留 `shown`）。`frame` 增加：
   - `head`：可选单节点，始终可见（摘要行、触发器或字段标签）。`source` 只替换 body，绝不替换 head。
   - `open`：可选，显式 body 显隐。缺席 = 始终显示。字面量 `true`/`false` = 固定。`{toggle: false|true}` = 本地开关及初始状态。`{slot: …}` = 布尔读通道。绝不由 body 是否为空推导。
   - `attrs.place: inline | anchor | viewport`，以及原 panel attrs（`direction`、`dismiss`、`width`、展平的 `pos`）移入 `FrameAttr`。
2. **Body** 默认是 `children`，`source` 槽有节点时是数据树。`source`（内容）与 `open`（状态）是同一节点上的两个有名字的通道；ADR 0065 的规则是每个通道名一个地址，不是每个节点一个（`addon`、`input`、`upload`、`picker` 早已如此）。
3. **Head/body 角色**：
   - `inline` 无 `open`：普通 frame（未变路径）；有 `head` 就是带头部的壳（字段标签）。
   - `inline` + `{toggle: …}`：折叠组件——折叠只显示 head 一行，展开显示 head 和全部 body。
   - `inline` + `{slot: …}`：流内条件区域；head 可选。
   - `anchor` + 有状态 `open`：popup；需要 `head`（触发/锚点）。
   - `viewport` + `{toggle: …}`：抽屉（head 为触发器，`direction` 为边）；`viewport` + `{slot: …}`：模态（head 可选且不交互，`dismiss` 清空槽）。
4. **关闭时 body 保持挂载**，只隐藏（`display: none` 或离开顶层）：草稿、滚动位置、焦点和局部状态在折叠/重开后保留；隐藏期间继续接收槽写入，展开看到最新值。
5. **Head 交互**：固定/惰性 head 是静态内容；本地开关 head 翻转本地状态；槽绑定 head 由生产者控制——浮层打开时按 head 可以清空槽（除非按键落在编辑中的字段），它绝不打开关闭的绑定区域。
6. **合法性**：`anchor` 需要 head 和有状态 open；`viewport` 需要有状态 open（本地需要 head，绑定可省略）；浮层不承载拖放/sink（保留在普通 inline frame 或 body 内的子 frame）；`dismiss`/Esc/点击外部只对浮层生效。

## 为什么不

- **保留 frame 和 panel 两个节点**：二者都是带 children 的区域，剩余差别只是可选的 head/open/place。两个节点重复 class/style/children/source 处理，而且“折叠显示摘要行”仍需要新节点。这个划分是历史形成的，不是正交轴。
- **合并到 panel 并删除 frame**：frame 是最常用的节点，拥有数据绑定/source、布局、拖拽和 sink；让每个 frame 都背上面板的名字和定位语义，是把例外当默认。保留常用名字，让常用路径不背新包装。
- **用 body 槽是否为空推导显隐**（`shown`）：本体论错误——空内容仍是内容；隐藏必须是独立于内容的显式状态，且读取可以来自槽。`open` 就是那个显式状态。
- **关闭时卸载 body**：丢失输入草稿、滚动和焦点，每次打开都重建子状态；顶层 anchor 原本就保持挂载。统一采用隐藏挂载，所有位置规则一条。

## 后果

- 普通 frame 的声明不变：`type: frame`、`attrs`、可选 `source`、`children`、`sink`、拖拽；无 `head`/`open`/inline place 走原 `frame.rs` 路径，DOM 和类名相同。新字段都是可选的；运行时每节点多一次选项判断，而折叠/浮层把外层 `panel` 包装去掉（一个节点、一次 body 挂载）而不是两个节点。
- Wire 词表少一个节点（`panel` 删除，新增 `Open`/`Place`/`ToggleOpen`）；旧 panel 帧不再解码。现有示例和文档迁到 `frame` + `head`/`open`。
- 字段壳现在是普通 frame 配 head、无 `open`：标签在边框上，body 是控件和（可选的）框下提示小字。
- frame 的 `head` 子树与 children 一样参与 loom 字段遍历、模板展开和槽环收集（在 body 之前遍历）。
- ADR 0030 是退役 panel 模型的历史记录；ADR 0065 的有名通道规则依然成立，它正是同一节点可同时有 `source` 和 `open` 的依据。
