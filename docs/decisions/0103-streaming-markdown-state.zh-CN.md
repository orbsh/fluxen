# 0103 — 带流式状态的 markdown 与键控块渲染

状态：**Accepted**（2026-12-24）。

## 背景

`text` 默认渲染 GitHub 风格 markdown（ADR 0088）。旧实现（`markdown` crate）每次源变化都对整个字符串调用 `to_html_with_options(&text, &Options::gfm())`，然后把文本节点的整个 `inner_html` 换掉。流式生产者已经按 token 发 `patch`（ADR 0005），尾标也已经用只增不减判定增长（ADR 0086），但每个 token 仍重新解析整篇文档并替换每个 markdown 块的 DOM；总工作量和 DOM 抖动都是 O(文档) / token。

## 决定

1. **每个文本节点用 `brookmd-core` 0.27.1 做流式解析器。** 它接收追加块并返回 `Patch`：`newly_committed` 块（稳定递增 ID、最终 HTML）和 `active` 块（仍在增长，HTML 可能变化）。关闭 default features 以免编译 wasm-bindgen glue；核心只依赖 `serde`/`serde_json`，HTML 由它自己按安全白名单输出。启用 GFM 字面量自动链接和脚注；表格、任务列表、删除线等 GFM 面默认可用。

2. **每个文本节点一个 `MarkdownDoc`，前缀增长时增量喂。** `ui_core::widgets::markdown` 的包装层保存解析器、上一次完整源、已提交块表和活动块表。新值是旧值的严格前缀扩展时只把追加后缀交给 `append`；值相同是 no-op；替换或变短则重建解析器并把完整值重新喂进去（编辑/reset 不会留下旧解析状态）。已提交 HTML 按块 ID 保留复用；`MarkdownDelta.updates` 只发出变化的块。

3. **顶层块按键控渲染，不再整体 innerHTML。** 每个块是 `.text.markdown` 内的 `.text-block` 元素，用解析器的稳定 ID 作 key。每个块有自己的 `RwSignal<Arc<str>>`；增量只更新变化的块信号，所以已提交块保留 DOM 节点和 HTML，只有活动尾块原地重画。整体 reset/清空会更新 key 列表并丢掉旧信号。非 markdown（`format: plain`）仍是单文本节点和原来的 `::after` 尾标。

4. **尾标 CSS 跟随块包装。** markdown 尾标选择器改为指向最后一个 `.text-block` 的最后一个子元素（`... > .text-block:last-child > :last-child::after`），流式图形仍贴在最终渲染内容之后。`trait.css` 的通用 markdown 元素规则是后代选择器，穿过 `.text-block` 继续生效。

5. **不改线上格式、schema 或协议。** 解析器是 `text` 的渲染器细节；生产者仍发普通 `set`/`patch` 值，节点词汇不变。

### 否决的方案

- **保留整篇 `to_html_with_options`，只 memo 字符串。** 仍是每 token O(文档) 解析和整块 innerHTML 替换；要解决的是渲染器，不是传输。
- **用 `mdstream` 并手写 HTML 渲染器。** `mdstream` 的流式状态和 pulldown-cmark 收敛都很好，但它返回类型化节点、没有 HTML 渲染器；在这里重写表格/脚注/链接/HTML 消毒等于多维护一套渲染器。`brookmd-core` 直接输出带稳定 ID 的块 HTML，匹配这个节点既有的 HTML 契约。
- **在一个容器上拼块 HTML 后 patch innerHTML。** 可以不要 wrapper，但每 token 仍重写每个块的 DOM，拿不到已落位块的保留。
- **每次更新都 finalize 解析器。** `StreamParser::finalize` 会结算活动块并让解析器不可再追加；后续 token 只能整篇重解析。流式保持打开；依赖 finalize 的脚注定义段等以后线上有流结束信号时再处理（目前没有）。

## 后果

- 流式 markdown 的首帧/增长工作量与追加 token 加活动块成正比，而不是整篇文档；已提交块只解析一次并保留 DOM。
- `text` 改用 `brookmd-core`，移除 `markdown` crate 的 workspace 依赖。
- `format: plain` 不变；非前缀的源替换等价于重新渲染；默认安全白名单让原始 HTML 保持惰性。
- 用单测（`widgets::markdown`：增长/稳定 ID、GFM 表格/自动链接/任务/删除线、非前缀重置、重复 no-op）和 Chromium 探针验证：在 token patch 间保留第一个已提交块节点引用，确认 DOM 节点不变而只有活动尾块变化。
