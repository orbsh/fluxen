# 0117 — slot / dest 地图：每个节点一种通道形状

- 状态：已接受（已落地；通道 map 已改用 acc ADR-0021 的类型化保序 `Map<T>`）
- 日期：2026-12-30

## 背景

通道绑定散在 `source`、`sink`、`options`、`placeholder`、`data`、`updates` 里，还有两个藏起来的 Source（`TilesAttr.view`、`Frame.open` 的 `Bound(Source)`）。它们本质上是同一类读绑定或同一类写目标，但过去 `source`/`sink` 不是 map，每个节点缺什么就在顶层加一个字段。静态配置（`kind`、`multiline`、`emit`、`accept` 等）也混在顶层通道旁边。本文统一节点通道形状。

## 决策

1. **两张 map，外层键用组件自己的通道/事件名。** 节点带可选 `slot` 和 `dest` map，空时省略；实现先用 acc 保序的动态 `Value::Map`（`SlotMap`/`DestMap` wrapper），等 acc 长出有序 `Map<T>` 后再迁到类型化 map。acc 里 `list<T>` 已经有了（`Spec::List` / `Vec<T>` typed cell）；缺的是 `AccWire` 里的通用有序 map。外层键是语义名（`value`、`options`、`placeholder`、`updates`、`view`、`open`，或事件名 `pick`、`load`、`remove`），不是全局 slot 名。内部绑定写目标：**`name`** 是 slot 名（读）或目的路由（写）；`id` 继续是发出事件的节点身份，`tag` 继续是 loom 字段打包键，两者都不拿来当目标名。
2. **读绑定统一一种形状。** `SlotBind`（代码里的 `Source`）带 `name`、`scope`、`path`、`default`；没有 `name` 就是字面量 `default`。现有读通道全部搬进 `slot`：`source` → `slot.value`；picker/tag 的 `options` → `slot.options`；input/upload 的 `placeholder` → `slot.placeholder`；chart/addon 的 `data` → `slot.value`、`updates` → `slot.updates`；`TilesAttr.view` → `slot.view`；`Frame.open` 的 `Bound(Source)` → `slot.open`（`Fixed`/`Toggle` 进 `attrs.open`）。`attrs` 和枚举里不再留 `Source`。
3. **写绑定统一一种形状。** `DestBind`（代码里的 `Sink`）带 `name`、`scope`、`merge`；发出事件的节点仍带自己的 `id`。旧 `sink` 字段变 `dest.value`；有多个事件的组件每个事件一个 `dest` 键（picker 的动态平面是 `dest.query`、`dest.load`、`dest.pick`；树的动作是 `dest.move`、`dest.delete`、`dest.check`）。`op` 不放值数据里：事件名是 `dest` 的键，负载只是纯参数。
4. **静态配置收进 `attrs`。** `kind`、`multiline`、`newline`、`emit`（input/picker）、`accept`、`multiple`（upload）、`open` 的 Fixed/Toggle（frame）搬进组件自己的 `attrs` 类型。`attrs` 是静态声明（值可以带数据，但不放读写绑定）。既不是通道也不是配置的节点特例留顶层：`id`、`tag`（loom 字段键）、`children`、`Frame.head`、`Tiles`/`Picker.roles`、`Stamp.name`/`data`、`Payload.value`，以及 Addon 的模块契约（`url`、模块 `options` bag；它的 DOM 占位 `tag` 改名 `element`，让 `tag` 只有一个意思）。
5. **动作面向 slot，事件面向 dest 键。** 下行列表动作仍指向全局 slot 名，和节点 `slot` map 里的 `name` 对齐。上行事件用节点的 `dest` 键当事件名，参数作为 data；不再外层动作里再套一个 `op`。通配监听（aura、reflux）是接收侧针对显式 `dest` 键的路由糖；`@island` 自动生成保持一事件一个类型化方法，不需要通配。
6. **破坏式迁移，不留别名。** 线格式变了（字段位置、Source/Sink 目标键改 `name`、单字段换 map），所以抬 `content::PROTOCOL_VERSION`，重建解码器 wasm 和 schema/SDK，示例、llms、ADR 0115/0116 一起改到终态。旧字段名删除不保留为别名；accrete 的节点结构收敛为共享的 `slot`/`dest` map 字段加上面那些特例。
7. **未完成任务在基础之上展开。** 有形的 loom `removable` 的 × 点击变成一个 `dest` 事件（具体键在定点击协议时确定）；picker 动态选项用 `slot.options` + `dest.query`/`load`/`pick` + path/token 填充（ADR 0116）；picker 树形菜单和 chips 用同一套 map 和节点通道。

## 影响

- 每个节点的线格式变成 `id?`、`tag?`、`attrs?`、`children?`、`slot?`、`dest?` 加上记录在案的结构/数据特例——顶层名字更少，通道角色从 map 键就能读出来。
- 渲染器和宿主按 map 键读通道，不再按节点类型记字段；通道校验统一（节点声明了不存在的通道键照旧在加载时拒绝）。
- 代价是一次大迁移：19 个节点类型、渲染器调用点、stage 校验、示例、llms、reflux SDK 和 reSKILL 发射端一起动；测试和浏览器 e2e 验证终态。
