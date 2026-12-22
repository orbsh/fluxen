# 0083 — stamp 自带行 schema

状态：**已接受**（2026-12-22）。

## 问题

`stamp` 动作把一份已注册的 op 模板实例化到一份参数 map 或一批参数 map 上。它的行是一个同构
struct array，但线上按 `acc::Records` 编码：每个 stamp 写一次字段名，然后每一行每个 cell 写一个
通用 variant 值。于是每个字符串 cell 都重复 variant 头字节（长字符串还要转义头加长度），列也没有
任何类型契约——第一行放字符串、后一行放整数，编解码器不会反对。

参数 map 有 schema，但 schema 属于 `stamp` 动作里的数据，不属于 `tmpl` 定义。两个动作互相独立：
模板可能早就在某个连接或某一帧里注册过，而 stamp 这一批的形状跟随本次绘制的值。把类型挂到
`tmpl.params` 上会把两个独立声明绑在一起，还要求编码器查询按连接保存的模板状态。

op 模板表还在注册时校验：洞必须等于 `params`，并且用空字符串替换每个洞后再解析成一条动作来探
body。字符串探针限制了洞能站的位置（数字 `position` 不能是洞），而渲染器的替换本身是整值替换、
接受任意 JSON 值。供给方与需求方都在同一个所有者手里、错误的值就是生产方故意的行为时，注册期
检查只是在重复生产方已经拥有的保证，顺带拒掉了合法形状。

## 决定

1. **schema 住在 `stamp`，不住在 `tmpl`。** `StampOp` 增加可选 schema；op 模板表仍然只是
   name → body 的定义。stamp 的线上编码始终在头里携带一份 schema，并把行解码成一个类型化
   collection。
2. **`stamp` 的行是 `acc::TypedRecords`。** 线上顺序是
   `name` 后跟 `[schema 值][0x01 array 容器 kind][payload_len][行文档]`。schema 顶层是
   `Spec::Struct`；cell 不带逐格类型 tag，stamp 的行不再有 `Records` 编码。
3. **显式 schema，或从第一行推断。** `StampOp` 可以携带显式 `Spec::Struct`；JSON 动作里它是
   JSON 动作里的 `schema` 字段是 `Spec::to_value` 描述符；描述符语法见 `docs/stamp-schema.md`（完整参考在 acc 的 `docs/schema-descriptor.md`）。缺席时，编码器从第一行推断 schema：字段按首行键序，
   `str → Str`、`bool → Bool`、`int` 能装进 `i64` 时 `I64` 否则 `U64`、`float → F64`，
   `null`、数组、对象或超范围整数 → `Variant`。推断出的 schema 要求每一行带同样的字段名；
   显式 schema 要求行满足该 schema（必填字段存在、optional 字段可缺席、闭合 struct 拒收未知
   字段），随后类型化编码器在每个 cell 上执行声明的类型。显式 schema 覆盖推断。形状不齐或
   值类型不符是编码错误，绝不静默退回 `Records`。空参数行（`{}`）由 schema 里一个 optional
   `null` 字段承载，让类型化 collection 能保住行数；解码出的行仍是 `{}`。
4. **op 模板注册不校验。** `OpTemplates::register` 按原样存 body；`params` 只保留作名字供
   内省。展开仍然整值替换任意 JSON 类型；解析不了的定义或缺失的洞在实例化时按既有警告丢弃
   路径失败。节点级模板表不在本记录范围内。
5. **Python 透传可选描述符。** `reflux.wire.stamp(name, data, schema=None)` 在给出时加上
   `"schema"`，既有的 one-or-many 数据形状不变；不传则用 Rust 编码器的推断。
   `reflux/ingest.py` 接受 `stamp` 动作上的 `schema`；`reflux._acc` 不需要新的 schema 面，
   转换归 Rust 绑定。解码返回的动作列表不重复 `schema` 字段：行就是值，schema 是线帧的编码头。
6. **wire 版本 11。** 每个批的 stamp 字节都变了；v10 解码器读不了，v11 解码器也不为 stamp 行读
   `Records`。fluxen 协议版本 10 → 11（ADR 0084；`acc::VERSION` 保持 10）；缓存 `.acc` 块、devtools golden 和下游绑定一起动。

## 被否方案

- **`tmpl.params` 带类型。** 把 stamp 批的形状绑到独立的注册动作上，让 `encode_frame` 查询按连接
  状态，而且仍然要在注册期检查。schema 跟随数据。
- **继续用 `Records`，方便时再推断。** 逐格 tag 每行重复，也没有类型契约；退回 `Records` 会把
  生产方的形状错误藏到渲染器展开时才暴露。stamp 只有一种线上编码。
- **op 模板的注册期校验。** 字符串探针既拒掉合法的非字符串洞，又重复检查一条闭合的供给/需求
  路径。错误的数据是生产方故意的行为；让渲染器在展开时失败即可。
- **在 Python 端推断或给 Python DSL 加类型化 params。** 推断规则有两份实现就会漂移。Rust 编码器
  是唯一实现；Python 要么不传 `schema`，要么把描述符透传。
- **通过 `SchemaVocab` 引用 schema。** 每个 stamp 内联 schema 要付固定头，但词表会带来带外作用域
  和第二份契约，省下的只是一个在多次 stamp 间重复的 schema 才值得的量。真测到 schema 头占主导
  时再回来看。

## 后果

- `代价`：schema 头每个 stamp 付一次；单行 stamp 可能比 `Records` 还大，多行批行数越多越省。
  类型安全和统一解码与批大小无关。
- `VERSION` 10 → 11：acc golden、fluxen devtools 的 `acc_decoder.wasm` 与其 golden 帧、reflux 的
  `_acc.so` 与版本断言、prism/okm 和其他 acc 消费方在下一次发布跟进；旧 `.reflux-cache` 块过期，
  重启重物化。
- `crates/content/src/lib.rs`：`StampOp { name, data, schema }`；`wire.rs` 用 `TypedRecords` 编码
  和首行推断取代 `stamp_records`/`stamp_rows`；`crates/ui_core/src/op_tmpl.rs` 删掉注册检查。
- 测试：stamp 往返覆盖推断与显式 schema、后行类型不符和参差行拒收、op 模板注册接受非字符串洞
  只在展开时失败、Python `wire.stamp` 带与不带 schema 描述符往返。
