# 0106 — 数据路径是表达式；删 `Sink.path`，留 `Sink.merge`

状态：**Accepted**（2026-12-28，已实现）。wire/schema 变化；content 协议 19。

## 背景

`Source.path` 借用了 `patch` 动作和 `Accrete::get_at` 的 RFC 6901 JSON Pointer，于是两种不同的路径共用了一种词法：

- 进节点 wire shape 的结构路径——`patch` 改的东西，节点树自己的路径词表，和 tree 行路径（`a/b`）同类；
- 槽所携带值的读取路径——没有根（必须以 `/` 开头），"整个值"写成空串，只能选，且形状"与 wire shape 无关"（ADR 0008）。

`Sink.path` 从来不是它的镜像。它随共享类型进来（ADR 0039），在远端发送上被忽略（ADR 0039 §5），直到 ADR 0038 的选项槽才活过来：起开关作用的是 `path` **在不在**（单测之外只出现过 `/`），有 path 时本地写从 `Outflow` 事件包装变成按成员合并进 `vals` 槽。非根路径没有生产用途；而载荷的层次本来就由 loom 生成——tag 就是键，嵌套 loom / `flatten` 就是层次——写侧再加路径会让键名有两个来源（tag 和 path）。

## 决定

1. **按领域切分路径。** 结构路径保留 `/`：`patch` 仍是 RFC 6901（`/children/0/source/default`），tree 行路径仍是 `a/b`。数据路径用 `.`：写侧（`Sink`）不要路径，读侧（`Source.path`）改为表达式。
2. **语法。** `path := var ('.' segment)*`；`var` 是 `$`（上下文变量——该通道的输入）或 `$name`（变量，与 stamp 同一套整值 `"$name"` 词表，ADR 0037；`$$` 仍是字面量转义）。段：`.ident`（`[A-Za-z_][A-Za-z0-9_]*`）、`.'带引号的键'`（单引号，`\'` 和 `\\` 转义）取任意键、数字段就是数组下标（`$.items.0.id`）——不要 `[0]` 形态；前导零或正负号拒绝。`$` 单独出现就是整个值（取代空指针 `""`）。
3. **模板。** 字符串叶子是表达式的 JSON 字面量就是构造模板（`{a: {b: "$.x"}}`）。表达式是以 `$` 开头的整值字符串；`$$…` 转义字面量 `$…`；其余都是数据。因此 `Source.path` 变成 JSON 值：字符串（选择路径）或对象/数组字面量（模板）。模板用来适配结构读取的形状——loom 从一个键名与 tag 不同的结构读数据，例如 `{a: "$.b", b: "$.a"}`；单值读取方只要路径。
4. **读语义。** `$` 是该通道的值：`vals` 上是存的 JSON 值；data 槽节点上第一步是节点 wire shape、第二步回退到节点载荷（`source.default`）（ADR 0012），保持不变。未命中得到"没有值"（通道用自己的 default）；格式错误的表达式是解析错误（warn，没有值）。`loom.source` 认自己的 `Source.path`：在按 tag 分发之前先在槽值上求值表达式（以前只读 `slot`）。
5. **删掉 `Sink.path`；换成 `Sink.merge: bool`**（默认 false）。在 sink 的本地半边，`merge: true` 把载荷对象的成员并到 `vals[dest]` 的根处（同级成员保留；`null` 成员删掉该键，把它交还远端）；非对象载荷整体替换。不带 `merge` 的本地写仍存 `Outflow {dest, id?, data}` 包装（消息通道）。只有远端 scope 的 sink 写 `merge` 在加载时拒绝。写侧不引入表达式：改键名就改 loom 的 tag，要层次就嵌套 loom。`merge` 挂在发射节点的 `Sink` 上（`loom`、`frame`、`tree`、`addon`）；字段（`input`、`picker`）没有 sink（ADR 0032 §2）。
6. **Wire。** `Source.path` 类型改为 JSON 值，删 `Sink.path`、加 `Sink.merge`：content 协议 18 → 19，reflux SDK 重新生成。`Source.path` 上旧的指针串会解析失败（warn，走 default）；`Sink.path` 是未知键（deny_unknown_fields）。

## 结果

- 示例：`00.main.yaml` / `17.controls.yaml` 的 sink `path: /` → `merge: true`；source 路径 `/sketch` → `$.sketch`、`/data/chan` → `$.data.chan`、`/data/page` → `$.data.page`。reSKILL `settings` 的 `Sink(..., path="/")` → `merge=True`。
- `replace_at` / `append_at` / `with_pointer` 为 `patch` 保留 RFC 6901；本地写的指针机件（`write_local_at` / `write_into`）删除。
- 设计笔记与落点清单：`docs/data-path.md`。
