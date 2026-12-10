# ADR 0060: Addon updates are a normal list slot of deltas

状态：已接受
日期：2026-12-09
仓库：fluxen

## 背景

ADR 0059 把 Addon 的数据入口收成 `data` 槽，但宿主的实现仍在该槽每次变化时把完整 payload 重新编码，调用模块的 `update(cid, 全量)`
（`components/addon.rs`）。这在数据增长时是 O(当前总量) 的重复传输：初始化一次完整状态，之后每追加一行都要把已经送过的所有行再送一遍。
用户裁决（2026-12-09）：运行时更新只能是增量，禁止“全量 + 新数据”重传；初始化 + 更新，细粒度操作。

打字机文本仍可用 `patch`：它每次只送新增字符，线上是增量，且载荷很小。这个例外不扩展到 Addon 的结构化数据。

## 决策

### 1. `data` 只做初始化

`Addon.data` 的槽只在挂载前提供一份完整 payload；宿主用它在 `mount(el, data, host, options)` 中建立模块状态。
挂载后不再监听该槽做全量 `update`。

### 2. `updates` 是普通 list 槽

```rust
Addon {
    data: Option<Source>,       // 初始化，完整 payload
    updates: Option<Source>,    // 增量，普通 list 槽
    sink: Option<Sink>,         // 上行 dest
}
```

| `updates` 没有保留名，也不新开一张表；它就是普通 `Source`，槽名由布局/生产者随便起，例如 `chart_updates`。
选择 list 槽而不是 data 槽，是因为 `append` 保留每次更新；data 槽的 `set` 是后写覆盖，连续 delta 会丢掉中间项。

**槽的类型不参数化**：`data` 固定读 data 槽，`updates` 固定读 list 槽，二者由字段本身决定。普通组件也是这样——`text` 读 data 槽，`tiles` 读 list 槽，线上 `Source` 没有 `kind` 字段。槽在哪张表由写操作和读它的组件共同决定，组件再声明一次只会产生两份真值来源；需要“只保留最新一条”的模块就用 data 槽，需要保序逐条消费的模块就用 list 槽。

每次更新是一行，行身份仍按普通 list 槽规则取 `data.id`：

```yaml
- action: append
  slot: chart_updates
  data:
    type: frame
    id: trend-09-18
    source:
      default:
        data:
          - {day: 09-18, avg: 4.12, dept: R&D}
```

行的 `payload` 是该模块理解的 delta；核心不解释它，也不做合并。Addon 宿主按游标只把尚未消费的新行传给模块，不重放旧行。

### 3. 模块多一个 `apply`

```js
mount(el, data, host, options) -> ctx   // 完整初始状态一次
apply(ctx, delta)                       // 每次 updates 行，只收变化
resize(ctx, w, h)
unmount(ctx)
```

- `apply` 是可选导出：模块不支持增量就不声明 `updates`；声明了 `updates` 却没有 `apply`，宿主 warn 并丢弃更新，绝不回退到全量 `update`。
- `update` 保留在模块契约里用于兼容旧模块，但宿主不再用它对 `data` 槽做全量重推；新模块应实现 `apply`。
- 宿主不做 diff，也不把旧状态重新编码；delta 的形状由模块定义（g2chart 当前接受 `{data: [row, ...]}` 并追加）。

### 4. 不做的

- 不新增第二张 `data` 表，也不引入 `vals` 表。
- 不把 `updates` 做成特殊操作名或保留槽名；它仍是普通槽 + `append`。
- 不让宿主猜测 delta 的语义；模块的 `apply` 是唯一解释点。
- 不对 typewriter 文本强制迁移：token 级 `patch` 已是增量，保留现状。

## 后果

- 初始数据走 `data`，后续走 `updates`；生产者不再为每次追加重发历史行。
- `updates` 是 list 槽，行必须有 `id`；删除/重建整个更新流应显式换槽或清理，不靠覆盖。
- g2chart 增加 `apply`，只对 `{data: [...]}` 追加行并重绘；不用 `update` 接收全量历史。
- 旧模块若只实现 `update`，在没有 `updates` 时行为不变；声明 `updates` 前必须补 `apply`。