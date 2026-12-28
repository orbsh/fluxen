# 数据路径表达式（`Source.path`）

状态：设计笔记（2026-12-28）。未实现，还没有 ADR。范围：读侧（`Source.path`）；写侧（`Sink`）另行分析，完成后补到文末。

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

## 读侧 `$` 是什么

- `vals`（`scope: local` / `both`）：`$` 是槽里存的 JSON 值；在它上面求值 `Source.path`（今天走 `hooks::extract`）。`$.data.chan` 取代 `/data/chan`。
- data 槽节点（`scope: remote`）：`$` 是节点的 wire shape；现有的 payload 回退（ADR 0012：槽的值住在 `source.default`）仍是第二步。待定：两个输入是否保留（先 wire shape、后 payload 回退），还是合成一个。

## 错误

未命中（缺键、下标越界、在标量上继续走）像今天的 pointer miss 一样得到"没有值"（通道随后用自己的 default）；格式错误的表达式是解析错误（warn，没有值）。

## 考虑过但不做

- 算术、条件、函数调用：计算语言考虑过，暂不做——值是服务端控制的，选择和构造已覆盖读的需求。
- 浏览器里 eval JS：以后可能，现在用不上。表达式字符串搭在本来就要跨边界的 frame 里，传输开销可忽略；代价在求值面，不在体积。
- 把 `path` 改名 `expr`：否决——它仍是路径表达式；有计算了 `expr` 才名实相符。

## 要改的落点

- `crates/accrete`：路径表达式的解析与求值（新模块）；`Accrete::get_at` 改用新语法；`replace_at` / `append_at` / `with_pointer` 为 `patch` 保留 RFC 6901。
- `crates/ui_core`：`hooks::extract` / `value_of`（读侧）。`Ctx::write_local_at` / `write_into` 属于写侧（暂缓）。
- 示例：`00.main.yaml` 的 `path: /sketch` → `$.sketch`；`14.local_routing.yaml` 的 `/data/chan` → `$.data.chan`；`15.tabs.yaml` 的 `/data/page` → `$.data.page`。
- reflux 的 `reflux/sdk/types.py` 里 `Source.path` 的描述（由 schema 生成）；ADR 0008 / 0031 / 0039 / 0066 中把 `Source.path` 称作 JSON Pointer 的措辞。
- 测试：`crates/accrete/tests/pointer_grammar.rs`（`get_at` 部分迁到新语法；pointer 语法留给 `patch`）、`bind_routing.rs`、`crates/ui_core` 的 path 测试。

## 写侧（Sink）

待分析。`Sink.path` 自 ADR 0039 起存在（共享形状），只在 ADR 0038 的本地合并写（`write_local_at`）里生效；ADR 0039 §5 记录它在远端 sink 上被忽略。分析完后把决定补到本节。
