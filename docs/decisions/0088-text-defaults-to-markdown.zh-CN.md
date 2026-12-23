# 0088 — `text` 默认渲染 markdown，纯文本需要声明

状态：**Accepted**（2026-12-23，已实现）。Chromium 实测：默认 attrs 的 `text` 节点把
`**bold** and *em* and \`code\`` 渲染成 `<p><strong>bold</strong> and <em>em</em> and
<code>code</code></p>`；同样的 source 加 `attrs.format: plain` 保持字面文本。walkthrough 渲染出
2 个 `<strong>`、4 个 `<em>`、15 个 `<code>` 和三项目 `<ul>`。

## 问题

以前 markdown 是显式选项（`format: md`），于是为读者写的文本——包括流式 LLM 输出和 walkthrough
的段落——只要生产方忘了打开，就显示原始 `**`、`*` 和反引号。UI 文本节点的自然默认应该是渲染富文本；
纯文本才是需要声明的特例。

## 决定

1. **默认是 GitHub 风格 markdown。** `ui_core::widgets::text_` 对每个 `text` 节点运行已有的
   `markdown` crate，除非 `attrs.format` 是 `plain`。显式 `md`/`markdown` 仍作为冗余别名接受。
2. **纯文本声明 `format: plain`。** 它跳过 markdown 解析，类表里也没有 `markdown`，所以文本节点
   保持单个文本节点，并匹配纯文本的 `::after` 尾标选择器。
3. **现有示例不逐一声明。** 它们继承新默认、直接渲染 markdown；只有生成布局里结构上属于标签/控件的
   节点（walkthrough 的表格单元格、小标签、清除按钮）加 `format: plain`，避免段落边距进入行内控件。
4. **walkthrough 用默认值检验渲染。** 它的段落带 `**粗体**`、`*斜体*`、`` `code` `` 和项目符号列表，
   七个段落分别使用不同的流式尾标预设（`block`、`gear`、`runner` 交替）。

## 后果

- 生产方写 markdown 文本不用写 `format`；纯文本显式退出。
- 带 markdown 内容的文本节点现在会产生段落/块级子节点，布局敏感的行内标签需要 `format: plain`。
- 流式尾标的 `::after` 在默认 markdown 下挂在最后一个块上，`format: plain` 下挂在文本节点自身。
