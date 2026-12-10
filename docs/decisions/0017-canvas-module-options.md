# ADR 0017: Canvas 的模块选项——一个动态袋，语义归模块

状态：已接受（2026-10-23 用户裁决后实施）
日期：2026-10-23
仓库：fluxen

## 背景

用户 2026-10-23：「Canvas 再加一个 3d-force-graph 的变体，示例参考 k10r。边和节点
的基础尺寸之类的做成可配置选项。……这种属于变体的不要放在 accrete 中，在 canvas
的选项中添加一个 Value 动态类型把额外的选项打包传给它引用的 js，js 那边自己处理
就可以了」。

两件事被同时定下来：

1. 需要一个力导向关系图的渲染器（k10r 的 `docs/kg-demo-3d.html` 是实测过的参考实现）。
2. 这类渲染器自己的配置项（节点/边的基础尺寸、力参数、配色……）**不进 DSL**。

ADR 0007 的 Canvas 只有 `id / url / attrs / source / sink`：`attrs` 是尺寸与 CSS 钩子，
`source` 是**数据区**（流式载荷）。渲染器的静态配置没有落点。三条候选：

- **每个渲染器一个 Accrete 变体**（`Graph { nodeSize, linkWidth, … }`）——否决。DSL 的
  封闭词汇表会被外部库的词表逐个污染：换一个图库就改一次 wire，核心还得理解它不认识
  的键。用户裁决的原话就是这个意思（"这种属于变体的不要放在 accrete 中"）。
- **capability/registry 抽象**——ADR 0007 已否决过（为想象中的插件市场预付成本），
  不复活。
- **塞进数据区**（`source.default.options`）——否决。数据区是流：配置会跟着
  每一帧载荷重推，槽写入也会把配置一起改掉；配置与数据是两条生命周期不同的腿。

## 决策

### 1. `options` 是 Accrete 里唯一的动态袋

```rust
Canvas {
    id: Option<String>,
    url: String,
    attrs: Option<SizeAttr>,
    options: Option<Value>,        // wire tag `options`，缺省不出现
    source: Option<Source>,
    sink: Option<Sink>,
}
```

核心对它零解释：不认键、不校验、不导出 schema。缺省/`Null` 时宿主传 `{}`，模块
自己套默认值。形状上的判据只有一条——**它是挂载期配置，不是数据**。

### 2. 宿主契约扩成四参：`mount(el, data, host, options)`

- `options` 以 **JS 对象**过界：wire 上的 `Value` 由宿主序列化成 JSON 文本，在
  mount 那一跳 `JSON.parse` 成对象。
- **不套 CBOR 信封**。数据面（`data`）用 CBOR 是因为它是流、模块必须防御式解码；
  配置是一次性静态值，模块不该为它再背一份解码器。ADR 0007 的"边界传数据不传
  对象"约束的是跨模块句柄与运行时对象（`host` 那种回调），一个纯 JSON 对象不是
  句柄——它没有身份、没有方法、不能反向调用宿主。
- 契约的其余三参不动；`update/resize/unmount` 都拿不到 options（它们不需要）。

### 3. 语义与 `url` 同级：挂载期静态

options 与 url 一样是**挂载期**配置：改它们不热生效，要重新挂载（换行 / 换节点）。
这不是新增限制，而是照抄 url 的既有规则——ADR 0007 写的就是"url 变更 = 重新挂载
（不做热替换）"。把配置做进 update 腿会引出"模块如何热重配"这套新机制，收益不抵。

### 4. 三维关系图：Addon 模块

本节原先用一个 canvas 模块（`assets/modules/forcegraph/`，3d-force-graph）演示 `options` 袋。那张图后来被 ADR 0018（场景层）与 ADR 0029（图留在 wasm）提升为原生组件 `crates/forcegraph` 加 `forcegraph` 变体；ADR 0061 又把渲染器包成 wasm Addon 模块，节点重新走 `url + options`，原生变体已删除。

`options` 作为"渲染器自己的配置不进 DSL"的机制仍然成立；现行三维图形态见 ADR 0061。

## 后果

- wire 只多一个可选键，**向后兼容**：旧帧没有 options 就是空配置，任何模块照旧工作。
- 加一个新渲染器 = 新模块 + 新 `url`/`options`，DSL 形状不变；核心永远不知道图。
- 代价一：options **没有模式校验**。键名打错只有模块的 `console.warn` 与"这项用了
  默认值"的结果，不是错误帧。这是把语义归模块的必然后果——模式若要在核心侧校验，
  就等于核心开始认识每个渲染器的词表。
- 代价二：`patch` 能写 `/options/...`，但需要重新挂载才生效（§3）。写进去了不生效
  是容易误判的形态，所以这一条必须留在文档里；它不是缺陷，而是与 url 同一规则。
- `stage`/KDL 侧零改动：新字段经 serde 推导自动可用（`canvas { url "…" options { … } }`）。
- 边界澄清：本条只管"渲染器是外部模块"的形态；渲染 DOM 的原生节点（如 ADR 0063 的 `tree`）不进这条规则，它们是变体、不是模块。