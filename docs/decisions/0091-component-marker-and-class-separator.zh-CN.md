# 0091 — 组件标记与外部类分隔符

Status: **Accepted**（2026-12-24，已实现）；**经 ADR 0093 修订**——`__` 之前那一区由 `_` 分为组件词与公共 trait（`--<wire>-- 组件词 _ trait __ 外部类`），此处实测的 class 串是 0091 当时的状态。验证：`cargo test --workspace` 全绿；Chromium 探针：
frame `class="--frame-- frame f1 flex col __ fclass"`，picker
`class="--picker-- picker flex col __ pclass"`，text
`class="--text-- text t1 markdown col __ tclass"`，input 根 span `class="--input-- rough-host"`，
带壳 input `class="input is-shadow flex input-box __ boxclass"`，input 洞
`class="input-inner __ holeclass"`，picker 行洞
`class="--text-- text alpha markdown col __ flex as-stretch holeclass"`。

## 背景

各组件根元素的 class 串是就地拼的：基础类，然后 `attrs.class`（消费方类），有时后面又追加组件类（`col`、`markdown`、`tail`、响应式的 `open`/`drop-over`/`is-fade-in-and-out`）。无法看出组件自己的类在哪里结束、消费方类从哪里开始——消费方类夹在组件类中间，而且 class 属性里没有任何东西说明元素属于哪个组件。有些根完全忽略 `attrs.class`（`picker` 的 slider/ladder/switch、`image`、drawer 的 `frame`），还有些消费方类落在内部元素而不是根上（`input` 的可编辑控件或带壳字段盒；行模板的洞类落在行根上）。

## 决定

1. **`--<wire 名>--` 是组件标记，永远是组件根元素的第一个 class token。** 名字是 Accrete wire kind 的小写（`--frame--`、`--tiles--`、`--tree--`、`--entry--`、`--loom--`、`--text--`、`--button--`、`--link--`、`--image--`、`--input--`、`--upload--`、`--picker--`、`--svg--`、`--path--`、`--addon--`）。picker 的各种 kind（color、datetime、slider、ladder、switch、pill）仍是 `--picker--`，因为 wire 节点是 `picker`；`loom` 即使旧基础类是 `case` 也保留 wire 名。标记只命名组件，不负责任何分隔。只有 Accrete 组件根携带它——内部辅助元素和内部控件不带。
2. **`__` 是组件生成类与外部类之间的分隔符 token。** 它不带名字。任何接受外部类的元素上的顺序是：
   `[--marker--] <内部类> __ <外部类>`。
   标记只出现在组件根上；接受外部类的内部元素（洞的控件、带壳 input 的 `.input-box`）是 `内部类 __ 外部类`，没有标记。即使当前外部类为空也要输出分隔符，这样扩展点的位置可见且稳定。
3. **外部类的来源**：`attrs.class`、`addon` 的自由 `attrs.class`、行模板洞节点的 `attrs.class`（落到行根的外部侧）、`input` 模板洞节点的 `attrs.class`（落到可编辑控件/stepper 的外部侧）。内部类是全部组件类，包括响应式的（`open`、`drop-armed`、`drop-over`、`is-fade-in-and-out`）和 `text` 的 `markdown`/`tail`；它们全部排在 `__` 之前。
4. **class 串通过共享 helper 构造**（`ui_core/src/class.rs`：`component_class`、`root_class`、`inner_class`、`external_classes`、`common_internal`）。`gen_dispatch!` 宏在组件构造出视图后无法再改它的 DOM class，所以标记在各根构造点由这些 helper 产生，而不是由分发宏注入。
5. **补齐缺口，让每个组件根都符合约定**：`picker` slider/ladder/switch 现在在根上消费 `attrs.class`；`image` 在根上消费 `ImageAttr.class`；drawer 的 `frame` 消费 `frame.attrs.class`；`addon` 把 attrs 包里的 `class` 合并在 `--addon-- __` 之后，而不是覆盖属性；`input` 把 `--input--` 留在 `rough-host` 根上，可编辑控件 / `.input-box` 各自带 `__` 和落在那里的类。

## 为什么不

- **只把标记放在组件类末尾**（`classes --frame-- user`）：标记被埋在一堆布局类中间，不能直接当“这是什么组件”的钩子；标记放开头、`__` 当边界，两个事实都在属性开头一目了然。
- **复用 `--` 当分隔符**：`--` 已经是标记自己的定界符（`--frame--`），也是 CSS 自定义属性语法；裸 `--` token 会被读成标记语言的一部分。`__` 是区分明显的 token，且作为 class 选择器不需要复杂转义。
- **让分发宏给每个组件套一个带标记的包装元素**：会给每个组件多加一层 DOM，破坏布局（flex 父级选择直接子元素）和 DOM 身份；标记应该落在真实根上。
- **把所有外部类都挪到组件根**：对 `input` 来说，消费方类历来是给可编辑控件/盒子做样式的，挪走会改变样式语义。改为让内部元素也使用同一个 `__` 边界但不要标记。

## 后果

- 根 class 串的 token 顺序改变并多了标记/分隔符（`--frame-- … __ …`）；原有基础类不变，现有 CSS 选择器继续匹配。消费方可以用标记选组件，或者从 DOM 的 `class` 在 `__` 处分割读边界。
- 每个组件根现在都接受自己的 `attrs.class`；之前忽略的 kind（`picker` slider/ladder/switch、`image`、drawer）获得消费方类支持。
- `class.rs` 成为约定的唯一定义地；新组件使用 `component_class("<wire 名>", internal, &external_classes(&node))`。
- 整串比较 class 的测试要按新顺序改；标记/分隔符逻辑在 `class.rs` 有单元测试，浏览器探针结果见上。
