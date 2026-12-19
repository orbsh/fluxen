# ADR 0059: Addon 是透明的模块宿主，payload 是数据信封

状态：已接受（payload/上行表示已被 ADR 0081 修改：边界传普通 JS 值，不传编码字节）
日期：2026-12-09
仓库：fluxen

## 背景

ADR 0007 把外部模块的宿主命名为 `Canvas`，但宿主实际创建的是 `<div>`；模块自己决定在里面创建 `<canvas>`、GL、编辑器或任何其它 DOM。名字把角色说窄了，也让“占位元素是什么”变成一个框架猜测。用户 2026-12-09 的裁决：改名为 `Addon`，占位 DOM 由 `tag` 指定，属性用动态字典原样传递；id 由 fluxen 生成；上行和下行在 Accrete 侧声明。

模块的数据此前按“槽里放一个节点，宿主取 `source.default`”的约定传递。这对任意数据仍然多一层 Accrete 包装，也无法让 `Addon` 只看到一个纯 JSON 值。用户否决另开 value slot：那会要求所有订阅端同时处理 `Value` 和 `Accrete` 两套平面。

## 决策

### 1. `Canvas` 改名为 `Addon`

wire tag 是 `addon`，不再接受 `canvas`。字段：

```rust
Addon {
    url: String,
    tag: Option<String>,                 // 占位元素，缺省 "div"
    attrs: Option<Map<String, Value>>,   // 原样设置的 DOM 属性
    options: Option<Value>,              // 模块挂载期私有配置
    data: Option<Source>,                // Accrete 侧声明的下行
    sink: Option<Sink>,                  // Accrete 侧声明的上行
}
```

- `tag` 只决定宿主创建的元素；`canvas`、`div`、`span` 等都走同一条 `createElement` 路径。
- `attrs` 是动态字典。`class` / `style` / `aria-*` 都是普通属性，宿主不解释 size/class 词表；`id` 由 fluxen 提供并覆盖，生产者写的 `id` 不生效。
- `options` 仍是 ADR 0017 的 mount-time 动态袋，和 `attrs` 分开：前者给模块，后者给 DOM。

### 2. `payload` 是数据信封

新增一个 data-only 的 Accrete 变体：

```rust
Payload { value: Value }
```

wire：

```yaml
type: payload
value: { ... }
```

- `payload` 只用于数据槽，不放可见页面子树。
- `gen_dispatch` 遇到 `payload` 直接返回空视图；它不调用组件，不产生 DOM，也不进入布局。
- `Addon` 从 `data` 槽读取 `payload.value`；`data.path` 对 `payload.value` 做 JSON Pointer 提取；内联数据仍可直接用 `data.default`。
- slot 里装的仍然是 Accrete 节点，但 Addon 内部拿到的是纯 `Value`。不新增 `vals` 表，也不让订阅端分叉处理两类表。

### 3. 两个方向都在 Accrete 侧声明

下行：生产者 `set` 一次完整的 `data` 初始化；后续走普通 list 槽 `updates`，每次 `append` 一行 delta，宿主按游标只把新行交给模块的 `apply`（ADR 0060）。`data` 槽不再在挂载后被全量重推。

上行：模块调用 `host.send(event, value)`（普通 JS 值，ADR 0081）；宿主转成 `Value` 后通过 `Addon.sink` 调用 `ctx.emit(sink, id, payload)`。模块不命名 slot，也不命名 dest；`sink.scope` 决定 local / remote / both。

`sink` 缺省时模块的上行被丢弃并 warn，不回退到“事件名就是 dest”。绑定必须在 Addon 节点里声明。

## 不做什么

- 不增加 `vals` 表 / 第二张远程 `data` 表；`payload` 已经用同一套 slot 和订阅解决纯数据。
- 不接受 `canvas` 作为 `addon` 的别名；示例、测试和文档一次性迁移。
- 不让 `Addon` 解释 `attrs` 或 `payload` 的语义；模块内部协议不属于 Accrete。

## 后果

- `type: canvas` 的帧需要改为 `type: addon`；`source` 改为 `data`；旧 `attrs.width/height` 改成 `attrs.style`（因为属性现在原样落到 DOM）。
- 模块契约：`mount(el, data, host, options)`、`apply(cid, delta)`（有 `updates` 时必须实现）、`resize`、`unmount`；`update` 仅为旧模块兼容保留，宿主不再用它做挂载后的全量重推。
- `payload` 的渲染忽略由 `gen_dispatch` 的 `skip` 属性保证；不需要单独的 `payload_` 组件。