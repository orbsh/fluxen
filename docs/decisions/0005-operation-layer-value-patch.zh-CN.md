# ADR 0005: 操作层重构——Value 与 Patch 两种数据形态

状态：已接受
日期：2026-09-29
仓库：fluxen

**参见：** `docs/why-not-json-render.md` —— `Patch` 携带的地址形状（先面、后指针），对照 json-render 的单一文档。

## 背景

下行 `Content` 现有四个动作（create/tmpl/set/join），更新机制依赖 join +
`Method`（Replace/Concat/Delete）的**位置合并**：`merge.rs` 用 `zip_longest`
按索引逐层配对 children，`source.default` 按策略合并。复盘发现三个问题：

1. **粒度太粗**。要改深层一个值，帧必须携带从根到目标的完整前缀结构
   （zip 需要逐层占位）；token 流每帧重发整段前缀，O(树) 带宽。
2. **位置寻址脆弱**。children 靠索引配对，布局一旦增删兄弟节点，旧帧
   全部错位——结构性缺陷，不是实现问题。
3. **合并覆盖不全**。`merge` 只处理 `source.default` 与 children，**attrs 完全
   不参与合并**：改一个 class 只能整棵重发。

同时 `data` 表的两条寻址通道已被验证良好：Set 的事件名（具名槽整体替换）、
join 的行 id（同 id 合并进同一行）。粗的只有"树内部定位"这一段。

fluxora 生产端已存档，本协议无外部消费方，允许一次性切断，不设兼容层。

## 决策

数据分两种形态，动作按形态重划为五个：

```rust
#[serde(tag = "action")]
enum Content<T> {
    Create(T),                      // 整体替换 layout 根
    Set(Influx<T>),                 // 整体替换具名槽（清空=替换为空值）
    Append(AppendOp<T>),            // 向列表槽放一行：position 决定落点（省缺 0 = 末尾）
    Remove { slot, id },            // 从列表槽删行
    Patch(PatchOp),                 // 按路径定点更新
    Empty,
}

struct AppendOp<T> {
    slot: String,                   // 列表槽名
    position: i64,                  // 落点；0 = 末尾，省缺即此值，为 0 时不写进帧
    data: T,                        // 行；身份在 data.id（空串 = 位置行）
}

struct PatchOp {
    slot: String,                   // 槽名；"" = layout 根
    id: Option<String>,             // 列表行的锚点
    path: String,                   // JSON Pointer (RFC 6901)，相对锚点
    op: PatchKind,                  // Replace | Append
    value: serde_json::Value,
}
```

- `PatchKind::Replace` 替换指针命中的值；`Append` 追加（字符串拼接 / 数组
  push）——承接 Concat 的 token 流职能，但作用在显式路径上，不再递归全树。
- 指针语法按 RFC 6901 收紧：数组下标只接受 `0` 或 `[1-9][0-9]*`（`03`、`+3` 是解析
  错误，不是另一个下标），`~` 后只能跟 `0`/`1`（`~2` 是解析错误）。空指针 `""` 读时
  指整个节点（`get_at("")` 返回整值），写时拒绝——整节点写是 `set`，不经指针。同一
  条语法覆盖两个方向（`ui_core::hooks::extract` 读侧也把 `""` 当恒等）。
- 表由 `(slot, id)` 判定：`id` 存在 → 列表行锚点；`slot == ""` → layout
  根；其余 → 具名数据槽。
- `Method` 字段与 `merge.rs` 的位置合并随 join 的合并职能一并删除。
- 路径未命中：`tracing::warn` 后丢弃该条目（帧可能先于其 create 到达，
  丢弃是合法降级，日志保证可观测）。
- Append 的 id 唯一性防御：列表槽内已存在同 id 行时拒收该帧并
  `tracing::warn`（原 join 的"同 id 合并"职能已转 patch，重复追加会产生
  两行同 id，keyed 渲染身份冲突；拒收把错误挡在边界而非留给渲染层）。
- **Append 的落点由 `position` 给出**：`0` = 末尾；正数从**尾**往内数
  （`+1` = 最后一个之前，`+len` = 头部）；负数从**头**往内数（`-1` = 头部）。
  索引一律从**本操作自己的锚定端**往内数——append 锚在尾，正数因此往头走；
  这个方向是刻意的（与"从头部锚定的插入"正负相反：同一件事不该在两种锚定端
  下共用一套符号）。域外（`+len+1` 及以上、`-len-1` 及以下）**拒收该条目并
  warn**，不夹取——夹取会把行放到调用方没要求的位置。注意它与 `Vec::insert(i)`
  差一位：那里的 `i` 是数组下标，这里的数是从锚定端数过来的第几个位置。
  解析规则是 `content::append_index`，与线上字段同处一个 crate：一处定义，
  渲染器与各语言 SDK 共用，不各写一遍。省缺即 0，且 0 不写进帧——没有信息的
  值不占带宽。
- 字段级寻址在 Value 域实现：`apply_patch` 对锚定子树做 `Accrete ↔
  serde_json::Value` 往返——指针直接作用在 Value 上，补丁写回后重新
  反序列化，失败（如 `attrs/class` 塞进非数组）则整条补丁回滚 + warn，
  节点保持原值（补丁的原子性由类型系统兜底，不手写逐字段 setter）。
  指针词汇与线上帧字段名天然一致（同一 serde 形状），无第二套路径语法。

### move：把已在列表里的行挪到另一个位置（2026-11-24 补记，ADR 0039 同一轮）

`Content` 多了一个动作 `Move(MoveOp { slot, id, position })`：行已经在列表里，只改它的位置。此前要重排只有"删光再插回"，中间态一旦渲染，行节点就真没了（焦点、动画、滚动位置一起丢）。

- **`position` 与 `append` 同一套记法，但数的是拎出来之后的列表**：`0` = 末尾，正数从尾往内数，负数从头往内数；解析是 `content::move_index(len, position)`，`len` 是当前行数，域是 `len - 1` 个位置，比 `append` 少一格。
- **为什么以"拎出来之后"为准**：两种数法在散文里都自洽（删之前数、删之后数），同一条帧在两种读法下落在两个不同的位置，实现和人读的必然是两条。读的人看的是这一行走掉以后的那张列表，所以按它数。
- **域**：行必须在列表里，不在就 warn 拒收——与 `append` 拒同 id 是同一条边界；`position` 越界由渲染器拒收，不夹取。
- **`position` 总是写进帧**（`0` 也写）：`append` 的 `0` 就是它的默认（末尾），而 `move` 的末尾只是若干落点之一，省掉它读起来像"没有意见"，这个动作没有别的意见可给，所以缺席即解码错误。
- **落点等于原位时不写信号**：写一遍槽会让 keyed 列表白重画一次。
- **行节点被复用，焦点由渲染器接住**：列表是 keyed 的（`data.id`），行身份没变，节点就不重建；但 DOM 的移动仍是"取下、插回"，那一下焦点会丢，所以移动前后记下焦点元素与光标、下一帧放回（`ctx.rs` 的 `Typing`/`resume`），且只在没人抢走焦点时放回。判据：十行列表把最后一行挪到最前，帧里只有一条 `move`，那一行的输入框仍是同一个节点、内容与光标都在。
- **连带**：`content::Content` 的动作集从七变八，`stage -- schema` 一并导出 `move`；下游 reflux 落了 `wire.move(slot, id, position)` 与 `Slot.move(id, position)`，`reflux/docs/ideas/reactive-signals.md` §七那条「wire 没有 move」的天花板随之撤掉。

## 理由

- **帧大小与树大小解耦**：patch 帧恒为 路径+值，与目标所处深度、兄弟数量
  无关；token 流回到 O(1) 每帧。
- **寻址走已验证的两条通道**：具名槽与行 id 不动，只把"树内部"从位置
  配对换成显式指针；JSON Pointer 是标准格式，AI 可直接生成，无需私有条语法。
- **attrs 更新从不可能变为一条 patch**：`path: "/attrs/class"` + replace。
- **动作即语义**：append/remove 只对列表存在，patch 只对定点存在，每个
  action variant 单独可审计，符合封闭 enum 门卫的既有立场。

## Why Not

- **保留 join+Method（位置合并）**：它把"追加行"和"树内合并"两件事捆在
  一个动作里，捆住的部分恰好是三个问题的根源。fluxora 已存档，兼容没有
  收益，只有沉没成本。
- **CRDT / diff 式自动合并**：每个槽有单一权威生产者（gateway 顺序分发），
  不存在并发写场景；引入向量时钟是为不存在的约束付税。
- **完整 RFC 6902 JSON Patch（add/remove/move/copy/test）**：词表必须封闭
  且 AI 可校验，Replace/Append 两个 op 覆盖全部已知场景（定点改值、token
  流），其余 op 是为"别人会用"而非"我们会用"预留。
- **全局路径寻址（不用 id 锚点）**：列表行已有 id 通道，绝对指针穿过列表
  索引会随流式追加漂移（第 N 行随时在变）；id 锚定使行内路径与行序无关。
- **另设一个"按位置插入"的动作**：位置插入是"这一行放到哪儿"，不是一种独立的
  更新语义。给它单开动作会让词表出现两条几乎同义的追加路径（谁该用哪条永远要
  解释），并且会鼓励生产者按位置寻址列表——而那正是本 ADR 要根除的脆弱性。
  需要中间插入时用 `append` 的 `position`；需要整段重排时 `set` 整体替换列表；
  行内改字段用 `patch` + `id` 锚点。`move` 不是这条否决的反例：它不产生行，只改已有行的位置。
- **位置越界时夹取到边界**：夹取会把行悄悄放到调用方没要求的位置，是静默降级；
  拒收 + warn 让错误停在边界上。

## 缓解

- 生产者对指针有效性负责：布局重构必须同步重构帧生成器；建议优先用
  id 锚点 + 行内短路径，避免长绝对指针。
- 未命中不静默：warn 日志带 slot/id/path，可在 mirror 侧观察。
- 迁移是本仓库内闭环（examples + stage + ui），无外部协调成本。

## 后续

`Content::Tmpl` 与 minijinja 的删除、"json 组件"（固定骨架 + 微型插值）
的引入是独立决策，另立 ADR（0006），本 ADR 不预设立场。