# 0088 — `text` renders markdown by default; plain text is declared

Status: **Accepted** (2026-12-23, implemented). Verified in Chromium: a `text` node with default
attrs renders `**bold** and *em* and \`code\`` as `<p><strong>bold</strong> and <em>em</em> and
<code>code</code></p>`; the same source with `attrs.format: plain` stays literal text. Walkthrough
renders 2 `<strong>`, 4 `<em>`, 15 `<code>` and a 3-item `<ul>`.

## The problem

Markdown was opt-in (`format: md`), so text written for people — including streamed LLM output and
the walkthrough paragraphs — showed raw `**`, `*` and backticks unless every producer remembered the
opt-in. The natural default for a UI text node is to render rich text; plain text is the special
case that should say so.

## The decision

1. **Default is GitHub-flavoured markdown.** `ui_core::widgets::text_` runs the existing
   `markdown` crate on every `text` node unless `attrs.format` is `plain`. Explicit `md`/`markdown`
   remains accepted as a redundant alias.
2. **Plain declares `format: plain`.** It skips markdown parsing and keeps the class list without
   `markdown`, so the text node stays a single text node and the plain `::after` tail selector
   applies.
3. **Existing examples stay unformatted.** They inherit the new default and render markdown;
   `format: plain` is added only where a node is structurally a label/control in generated layout
   (walkthrough's form cells, small labels and the clear button) so paragraph margins do not enter
   inline controls.
4. **Walkthrough exercises the default.** Its paragraphs carry `**bold**`, `*italic*`, `\`code\``
   and a bullet list, and each paragraph uses a different streaming tail preset (`block`, `gear`,
   `runner`, alternating across the seven paragraphs).

## Consequences

- Producers write markdown text with no `format` declaration; plain text explicitly opts out.
- A text node with markdown content now produces paragraph/block children, so layout-sensitive
  inline labels need `format: plain`.
- The streaming tail's `::after` attaches to the last markdown block by default and to the text node
  itself in `format: plain`.
