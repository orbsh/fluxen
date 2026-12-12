# ADR 0020: tiles 的行模板——selector 选壳，children 是静态行，mode 说谁赢

状态：Accepted（2026-10-28），**2026-12-12 修订**：模板字段从 `children` 迁到 `items`，`children` 改为静态行，新增 `attrs.mode`（`replace` | `append`）。节点名是 `tiles`（ADR 0031 §4）；`rack`／`pages`／`table`／`fold` 都不存在了。
日期：2026-10-28（修订 2026-12-12）
仓库：fluxen

## 背景

`tiles` 的行模板是全仓唯一的「一份版式给所有行复用」的机制，但它没有写过文档——只存在于 `crates/ui_core/src/components/tiles.rs` 和示例 yaml 里。ADR 0019（grab／dock）把它当成关键前提（模板不能承载每行的数据），于是先把它单独记下来，免得下一个人靠猜：它到底是「一种模板类型」，还是「可以带骨架的壳」，还是「行插进槽里」。

按代码现状，答案是第二条：**壳，且只有壳**。

## 决策（机制，按代码现状逐段）

1. **形状**：两个字段，两种职责。`tiles.items: Option<Vec<Accrete>>` 是**行模板**——一串普通节点，不是特殊类型。`tiles.children: Option<Vec<Accrete>>` 是**静态行**——一个节点就是一个 item，原样绘制。两者都和 `template` 那个根变体（`Accrete::template { name, data }`，ADR 0006 的纯槽位替换）没有关系，两个「模板」不要混。

2. **装载模板**（`impl From<Vec<Accrete>> for Layout`）：遍历 `items`，带 `attrs.selector` 的进索引（键就是那个 selector）；不带 selector 的当**默认**，多个默认**后者覆盖前者**（前面那个被丢掉，不报错）。空或字段缺席 = 没有模板。

3. **选行**（`Layout::select`）：行节点用**自己**的 `attrs.selector`（`Classify::get_selector` → `attrs.selector`）去命中索引；没命中用默认；默认也没有 → **不套模板**，直接把行节点交给 `render_accrete`。

4. **替换**：命中的模板先**克隆**（`select` 返回 clone，逐行一份，行与行之间不共享可变状态），再 `template.set_children(vec![row])`，最后渲染模板。于是模板**除 `children` 之外**的一切都留着——类型、`attrs`（class／selector）、以及该类型自己的非 children 字段——而 `children` 被整段换成**恰好一个**行节点。

5. **深度在行里，不在模板里**：行节点可以是任意深的子树；要在一行里放几件事（文字、图标、嵌套表格），它们得在**行节点内部**。模板层不承载版式内部结构。

6. **行身份是行自己的**：keyed diff 用行节点的 `id`，无 id 退到按位置出生、跟着 item 身份的 `#{idx}`——与模板无关。模板上写 `id` 不会成为行身份。

7. **坑：叶子类型当模板会静默吞掉行**。`set_children` 由宏按结构体字段生成（`accrete_macro/src/ops.rs`）：只有带 `children` 字段的类型才真的写 `self.children = Some(...)`；`text`／`input`／`button`／`image`／`path` 这类没有该字段，方法在它们是**空实现**。所以把叶子类型当模板，渲染结果是「壳出来了、里面空白」，不报错、不 warn。模板必须是带 `children` 的容器。

8. **两张列表与 `mode`**：没有 `source` 时，`children` 就是列表——一次写好的表格照样有行。有 `source` 时由 `attrs.mode` 决定：`replace`（缺省，也是全部容器的旧行为）表示 slot 的 items 就是列表，`children` 不参与；`append` 表示静态行在前、slot 的项接在后面，顺序如此。

9. **合并在渲染期派生，绝不写进 slot**。`tiles` 把 `children` 和 slot 折进一个 memo，keys、`window`、`step` 都从这个 memo 上读，没有任何东西被预置进 slot。反过来做（用 `children` 给 slot 播种）要带一个「这段是我的」标记穿越之后每一次写入、每一次重绘和每一次重放——而它做不到：第二个写者（或页面自己整体替换列表）分不清预置行和真实行，每次重绘又会把静态行再追加一遍。渲染期同时读两个来源没有任何状态要重建，静态 item 的 key 也稳定，因为它出生自 item 自己的身份，而不是一次插入。

实例：`examples/yaml/01.chat_layout.yaml` 的 `tiles` 在 `items` 上有两个模板——带 `selector: ask` 的 `frame`（靠右、accent）和不带 selector 的默认 `frame`（靠左）；行节点用自己的 selector 决定落在哪个气泡里。

## 后果

- 「壳里能有固定内容」现在成立了，它就是**另一个字段**：`children` 是内容，`items` 是壳。两者同时显示是 `mode: append`，互相替换是缺省。不需要标记语法，因为字段本身已经说明了谁是哪个。
- 「模板写错成叶子类型」没有任何反馈，这是本条最该补一道门的地方：断言每个行模板的类型有 `children` 字段（宏生成的信息在编译期已知，运行时也可按 `borrow_children()` 是否为 `Some` 判）。
- 复用只在壳这一层：每行的内部结构随行送一遍。对信息流这种「每行内容本来就不同」的场景没有额外成本；对「一列结构完全相同的简单行」则比理想形状肥一点。
- 渲染期是一张列表，线上是两张。读 slot 的人只看到 source 的行；需要数据平面上有完整列表的生产者，应当自己把静态行写进 slot，而不是指望渲染器替它预置。

## 明确不做的替代方案

判据，不是历史记录（当时没有留下取舍过程）：

- **模板里留一个占位符，行填进占位符**：等于给「行插在哪」再发明一套寻址语法（哪个占位、能不能有多个槽、槽和 `source` 的槽怎么区分），而现状的规则只有一条——模板的 `children` 就是行。少一条语法，多一个约定。
- **一张列表兼两种角色**（静态内容与行共用 `children`）：在模板还住在 `children` 上时被否决，因为「哪些是固定、哪些是行」立刻失去判据——要么全当追加，要么得加标记。这次修订不是推翻那个判断，而是它的推论：两种角色变成两个字段，判据就是字段本身，`mode` 只说明两者同时存在时怎么办。
- **给行模板定义一个专门的类型**：accrete 的一个新变体只为 `tiles` 服务，而它能装的东西就是「任意容器」——等于把每一个容器类型复制一份。