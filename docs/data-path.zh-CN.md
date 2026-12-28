# 数据路径表达式（`Source.path`）

状态：已作为 ADR 0106 实现（2026-12-28）。覆盖读侧（`Source.path`）与写侧（`Sink`）的设计笔记；决定记录在 ADR 里。

## 问题

`Source.path` 现在是 JSON Pointer（RFC 6901：`/a/b`、`/0`、`~0`/`~1`），和 `patch` 动作以及 `Accrete::get_at` / `replace_at` / `append_at` 共用同一种词法。两种不同的东西挤进了同一种语法：

- 进节点 wire shape 的结构路径——`patch` 改的东西；节点树自己的路径词表，和 tree 行路径（`a/b`）同类；
- 槽所携带值的读取路径（`vals` 里的 JSON 值，或 data 槽里的节点）——"形状归生产端，与 wire shape 无关"（ADR 0008）。

读路径没有根（必须以 `/` 开头），"整个值"写成空串，而且只能选，不能构造或重排读到的内容。

## 按领域切分

- 结构路径保留 `/`：`patch` 仍是 RFC 6901（`/children/0/source/default`），tree 行路径仍是 `a/b`。
- 数据路径改为表达式：变量根加点分段。

## 语法

    path  := var ( '.' seg )*
    var   := '$' | '$' ident
    seg   := ident | "'" chars "'" | digits
    ident := [A-Za-z_][A-Za-z0-9_]*

- `$` 是上下文变量——该通道的输入（读侧是槽里的值）。`$` 单独出现就是整个值（取代空指针 `""`）。
- `$name` 是变量——与 stamp 同一套整值 `"$name"` 词表（ADR 0037）；`$name.a` 是在该变量上取路径；`$$` 仍是字面量转义。
- `.ident` 取成员；`.'带引号的键'` 取任意键（`$.a.'b-123'.c`）；数字段就是数组下标（`$.items.0.id`）——不要 `[0]` 形态。前导零或正负号一律拒绝（沿用 RFC 6901 的下标规则）。
- 字符串叶子是表达式的 JSON 字面量就是构造模板：`{a: {b: "$.x"}}`（沿用 ADR 0037 的整值规则——字符串恰好是整个表达式时才算表达式）。`{a: {b: "$"}}` 是"把值按路径包起来"的情形（旧 `path: /a/b` 带一个值）。字面量里的其他东西都是数据。
- 引号：表达式就是一个整值符合路径语法的 JSON 字符串。在线路上（JSON）要带引号（`"$.b.c.d"`）；YAML 里不带引号的标量本身就是字符串，所以 `path: $.b.c.d` 和 `{a: $.b.c.d}` 都不用额外加引号。以 `$` 开头的字面量字符串用 `$$…` 转义（ADR 0037）。
- 因此 `path` 字段接受 JSON 值：字符串（选择路径）或对象/数组字面量（模板），不再只接受字符串。

## 什么时候需要模板

单值读取方（`text`、`image` 等）只要一个值，路径就够。模板是给**结构**读取方用的，当槽带的形状和它要的形状不同时——`loom.source` 从对象槽填字段正是这种场合，例如 `{a: "$.b", b: "$.a"}` 交换两个键。`loom.source` 在按 tag 分发之前对槽值求值 `Source.path`（选择路径或模板，ADR 0106 §4）；`scope`/`default` 在那里仍不生效。

## 读侧 `$` 是什么

- `vals`（`scope: local` / `both`）：`$` 是槽里存的 JSON 值；在它上面求值 `Source.path`（单控件走 `hooks::extract`，loom 的对象槽走 `loom.source`）。`$.data.chan` 取代 `/data/chan`。
- data 槽节点（`scope: remote`）：`$` 是节点的 wire shape；payload 回退（ADR 0012：槽的值住在 `source.default`）仍是第二步（ADR 0106 §4）。

## 错误

未命中（缺键、下标越界、在标量上继续走）像今天的 pointer miss 一样得到"没有值"（通道随后用自己的 default）；格式错误的表达式是解析错误（warn，没有值）。

## 考虑过但不做

- 算术、条件、函数调用：计算语言考虑过，暂不做——值是服务端控制的，选择和构造已覆盖读的需求。
- 浏览器里 eval JS：以后可能，现在用不上。表达式字符串搭在本来就要跨边界的 frame 里，传输开销可忽略；代价在求值面，不在体积。
- 把 `path` 改名 `expr`：否决——它仍是路径表达式；有计算了 `expr` 才名实相符。

## 已改的落点

- `crates/accrete`：`crates/accrete/src/path.rs`——路径表达式解析与求值（外加模板求值）；`Accrete::get_at` / `get_at_value` 用新语法；`replace_at` / `append_at` / `with_pointer` 为 `patch` 保留 RFC 6901。
- `crates/ui_core`：`hooks::extract` / `value_of`（读侧）；`loom.rs` 在按 tag 分发前应用 `source_path`；`ctx.rs` 的 `emit` 本地半边走 `merge_local`，`write_local_at` / `write_into` / 本地指针行走已删除。
- 示例：`00.main.yaml` `path: $.sketch`；`14.local_routing.yaml` `$.data.chan`；`15.tabs.yaml` `$.data.page`；`00.main.yaml` / `17.controls.yaml` sink `merge: true`。
- reflux `reflux/sdk/types.py` 里 `Source.path` / `Sink` 的描述（由 schema 经 `sync_schema` + `gen_sdk` 生成）；ADR 0008 / 0031 / 0038 / 0039 / 0063 修订。
- 测试：`crates/accrete/tests/pointer_grammar.rs`（只剩 `patch` 的指针语法）与 `tests/patch.rs` / `bind_routing.rs` / `tree.rs` 改新语法；`crates/ui_core` 的 path / merge 测试。

## 写侧（Sink）

`Sink.path` 从来不是 `Source.path` 的镜像：它随共享类型进来（ADR 0039），`emit` 一直忽略它，直到 ADR 0038 的选项槽给了它唯一的本地用途（`write_local_at`）；ADR 0039 §5 记录它在远端 sink 上被忽略。ADR 0106 之前它实际做的事：

- 只在 `scope: local` / `both` 的写上：把发射者的载荷按指针合并进 `vals` 槽；
- 起开关作用的是它**在不在**，不是值：有 path = 值合并；无 path = `Outflow {dest, id?, data}` 事件包装（消息通道，用 `$.data…` 读回）；
- 示例和下游唯一写过的值是 `/`（根合并：设置表单的 `{sketch, paper, …}` 成员并进 `__CONFIG__`，同级成员保留）。非根路径只出现在 `ctx.rs` 单测里。载荷的层次本来就由 loom 生成——tag 就是键，嵌套 loom / `flatten` 就是层次——写不需要 path 来搭结构。

**决定：删掉 `Sink.path`。** 它原来开着的那个行为改成显式开关 `Sink.merge: true`（只管本地半边）：载荷对象的成员在根处合并进 `vals[dest]`，同级成员保留；不带它时本地 sink 仍写 `Outflow` 包装。只有远端 scope 的 sink 写 `merge` 没有意义，加载时拒绝。写侧不引入路径表达式：想改键名就改 loom 的 tag；想要层次就用 loom 嵌套。`merge` 挂在发射节点的 `Sink` 上——`loom`、`frame`、`tree`、`addon`——不在字段上：`input`/`picker` 根本没有 sink（ADR 0032 §2），发送的是包住它的 loom。

落点：`accrete::Sink`（去 `path`、加 `merge`）、`ui_core::Ctx::emit`（只保留根合并；删掉本地写的指针行走）、示例 `00.main.yaml` / `17.controls.yaml`（`path: /` → `merge: true`）、reSKILL `settings` 的 `Sink(dest=CONFIG, scope="both", path="/")` → `merge=True`、reflux `sdk` 的 `Sink` 描述、ADR 0008 / 0031 / 0038 / 0039 措辞、`ctx.rs` 测试（指针写测试随 `write_into` 删除，保留根合并测试）。
