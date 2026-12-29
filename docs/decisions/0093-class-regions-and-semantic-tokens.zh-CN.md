# 0093 — class 属性的三段区域：组件词、trait、外部类

Status: **Accepted**（2026-12-24，已实现）。验证：`cargo test --workspace` 全绿；单元测试
`class::tests::marker_own_state_separator_traits_external`、`tiles::tests::the_four_directions_become_classes`、
`a_tiles_with_no_dir_is_a_vertical_list`；`tokens.rs` 检查两张表；Chromium 探针字符串见 §实测。

## 背景

ADR 0091 把组件标记 `--<wire 名>--` 放在每个组件根的最前，并用 `__` 隔开组件类与消费方类（`attrs.class`）。`__` 之前那一区没有分层，里面同时住着两套归属不同的词：

- **trait**——`.flex` / `.grid` / `.box`、轴向与布局词 `.col` / `.rev` / `.wrap` / `.gap-*`、修饰 trait `.round` / `.bold`、状态与效果 `.is-*`、`.hide`。`trait.css` 定义它们，任何页面 HTML 都可以直接写；这是 `trait.css`「CSS without a framework」的由来。
- **组件词**——`tiles` 的 `cols` / `window` / `rot` / `dir-*`、`tree` 的 `tree-row` / `tree-twisty`、`picker` 的 `is-pill` / `interval`、`input` 的 `rough-host` / `input-box` / `is-checkbox`、`text` 的 `markdown` / `tail-*`、`frame` 的 `open` / `popup` / `layer`。只有某一个组件的 DOM 带它们，也只有这个组件的样式表会给它们画样式。

`trait.css` 同时是两张表：trait 词表加上组件规则（今天有 73 行选择器提到组件类）。组件的专属样式没有别处可放，就堆在这里。而一个多模式组件光看 `--tiles--` 读不出来：决定行为的状态（一维还是二维、items 往哪个方向流、是哪个 picker 子组件）在 class 列表里没有可读的位置。

## 决定

1. **按归属拆表。** `assets/trait.css` 只放 trait——其中任何选择器不出现组件词、不出现 marker。`assets/component.css`（新增）放只属于单个组件的规则：该组件的结构和皮肤（tiles 的轨道接线与表头/单元格、picker 的外壳——颜色面板滑块条、日期组件按钮、pill——、输入框与 stepper、text 的 markdown 排版与尾标图形、手绘皮肤的 rough 宿主）。它的选择器锚在组件自己的类上（`tiles`、语义 token），不要求 `trait.css` 参与。`assets/overlay.css` 保持原角色（逐节镜像的皮肤覆盖层）。所有样式表清单（`index.html`、`scripts/ui_dist.py`、Dockerfile、README）加入 `component.css`，在 `trait.css` 之后、`overlay.css` 之前链接。
2. **三段区域、两个边界 token**，作用在每个组件元素上：

       [--<wire 名>--] <组件词> _ <trait> __ <外部类>

   `_` 左边是组件自己的词（基础名词、节点 id、语义 token）；`_` 与 `__` 之间是 trait 词，拼写与页面自己会写的一模一样；`__` 之后是外部类（ADR 0091）。marker 只在组件根上。`_` 和 `__` 总是发出，区域为空也发，形状固定：按第一个 `_`、第一个 `__` 切分。
   分隔符选 `_`，因为类名必须是 CSS ident（`._` 合法、不需要转义；`:` `|` `/` 不是类名字符）；`--` 不行（它是 marker 自己的定界符，也是自定义属性语法）；`__` 已经是外部分界，个数就能把两者分开。
3. **为什么需要这条边界。** 两个普通词可以长得很像——`cols`（组件词）对着 `col`（trait）——所以单看 token 形状说不出来自哪套词表，区域能说。区域之内，语义 token 不得与某个 trait 词完全同形（不许有状态叫 `flex`），但近形词不需要回避规则。
4. **语义 token 是组件的状态词。** 一个模式必须能从 DOM 上读出来时才有 token：维度、二维时的方向、picker 的子组件、`window` / `rot`。token 要么是有 `component.css` 规则的钩子（模式需要 trait 表达不了的声明——`d2` 的 subgrid 轨道接线、`pill` 的外壳与滑块），要么是无任何 CSS 的纯占位（trait 已经说全了——一维列表就是 `flex` 加方向 trait）。trait 已经给出的行为就发 trait，绝不再发一个语义 token 复述：`tiles` 一维时方向由 flex trait 表达（`col`、`rev`、`col rev`）；二维时方向改变的是 grid 的轴，没有 trait 说得了这个，于是 `dir-row` / `dir-col` / `dir-row-reverse` / `dir-col-reverse` 是有 `component.css` 规则的语义 token。组件词区内的顺序：名词在前，语义 token 在后（marker、名词、状态——调试时从左往右读）。
5. **`class.rs` 的改动。** `component_class(component, own, traits, external)`、`root_class(component, own, traits)`、`inner_class(own, traits, external)`。每个调用点把自己发出的词分成组件词和 trait——一个数组不再混着传，混了编译不过。节点 id（兼作 CSS 钩子）算组件词。
6. **落地后的词表**：`tiles`——`d1` / `d2`、`dir-*`（仅 `d2`）、`window`、`rot`，行/幻灯片上的状态 `active` / `off` 放在内部元素上；`picker`——`menu`（无 kind）、`pill`、`slider`、`interval`、`switch`、`color`、`datetime`、`folded`、`multiple`；`text`——`markdown`、`tail-dot` / `tail-bar` / `tail-sparkle` / `tail-ring` / `tail-block` / `tail-dots`、`live`、`beat-a` / `beat-b`；`glyph`——`preset-tool` / `preset-workflow` / `preset-search` / `preset-thinking` / `preset-streaming` / `preset-document` / `preset-code` / `preset-database` / `preset-voice` / `preset-browser` / `preset-image` / `preset-inference` / `preset-memory` / `preset-done` / `preset-retry` / `preset-retry_warn` / `preset-rate_limit` / `preset-upload` / `preset-download` / `preset-cloud_sync` / `preset-save` / `preset-verify` / `preset-send` / `preset-export` / `preset-reconnect` / `preset-live` / `preset-record_mic` / `preset-record_video` / `preset-notify` / `preset-locate` / `preset-delete` / `preset-connect` / `preset-boost` / `preset-pairing` / `preset-pay` / `preset-bill` / `preset-analytics` / `preset-metrics` / `preset-write` / `preset-sort` / `preset-translate` / `preset-archive` / `preset-approve` / `preset-delivery` / `preset-deploy` / `preset-security` / `preset-biometric` / `preset-alert` / `preset-merge` / `preset-container` / `preset-key` / `preset-polish` / `preset-swipe` / `preset-maintenance`；`input`——`boxed`、`checkbox`、`multiline`、`rough-host`、`input-box`、`stepper`；`frame`——`open`、`popup`、`layer`、`panel`；`loom` 的基础名保留 `case`；`upload`、`entry`、`svg`、`path`、`addon`、`image` 都带基础名词。`is-pill`、`is-checkbox`、`is-slider`、`is-live` 改为 `pill`、`checkbox`、`slider`、`live`：`is-*` 是公共 trait 状态的命名空间，单组件状态归组件词区。`drop` / `drop-armed` / `drop-over` / `drag-source` 与 `is-fade-in-and-out` 留在 trait 区（通用交互状态，规则在 `trait.css`）。

## 为什么不

- **组件规则锚在 marker 上**（`.--tiles-- { … }`）：会把 `trait.css` 变成组件库的附属，而不是脱离框架的 trait 表；没有 fluxen 的页面用不上这些规则，组件样式也还是住在 `trait.css` 里。
- **给语义 token 包下划线**（`_d2_`，先前的草稿）：每个 token 都要一对下划线去表达一个区域分隔符一次就说完的事，而且近形 token（`_cols_` 对着 `col`）仍然要靠名字去读。
- **用原生 CSS 混入**（`@mixin` / `@apply`）来省掉 trait 类的发出：CSS 没有这个特性（嵌套与 `:is()` / `@scope` 只组合选择器，自定义属性只传值）；上预处理器等于给今天以纯文件发布的两张表加一条构建链。脱离框架的组合发生在 DOM 上：渲染器把 trait 类和组件词一起发出来，`component.css` 只写 trait 覆盖不到的声明。
- **保留 `cols`**：区域已经把它和 `col` 分开，但 `d1` / `d2` 还把「维度」这件它真正命名的事说清楚了。

## 后果

- 每个组件根的 class 串变成 `--<wire 名>-- <组件词> _ <trait> __ <外部类>`；`class.rs` 单元测试与 ADR 0091 的实测例子改写成三段形态。
- 组件规则离开 `trait.css` 进入 `component.css`；`tests/tokens.rs` 对两张表做同样的字面量检查。
- 写到类名的文档（`llms.txt` / `llms.zh-CN.md`、README、`docs/why-not-tailwind`）同步：公共词表是 trait 区，组件词属于组件。

## 实测（Chromium 探针，stage :3102，trunk release dist）

    --frame-- frame root _ flex col __ box gap-md
    --text-- text t1 markdown tail-dot _ col __
    --tiles-- tiles d1 _ flex col wrap __ gap
    --tiles-- tiles d2 dir-col _ grid wrap __
    --picker-- picker menu _ flex col __
    --picker-- picker pill _ flex col __
    --picker-- picker slider _ flex __
    --picker-- picker interval _ __
    --picker-- picker switch rough-host _ __
    --picker-- picker datetime _ flex col __
    --input-- input rough-host checkbox _ / multiline / boxed / 裸 rough-host

对 `d2` 的 `tiles` 取 `getComputedStyle`：`display: grid`、`grid-template-columns: 120px`（来自
`fields[].width` 的 6rem 轨道）；其行 `display: grid`、`grid-template-columns: subgrid`；`d1` 的
`tiles` 为 `display: flex`、`flex-direction: column`。移入 `component.css` 的组件规则确实生效（含 grid
接线），没有留在 trait.css 里成为死规则。
