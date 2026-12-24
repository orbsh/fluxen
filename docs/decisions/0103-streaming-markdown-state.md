# 0103 — Streaming markdown state with keyed blocks

Status: **Accepted** (2026-12-24).

## Context

`text` renders GitHub-flavoured markdown by default (ADR 0088). The previous implementation
(`markdown` crate) called `to_html_with_options(&text, &Options::gfm())` on the entire string
whenever the source changed and replaced the whole `inner_html` of the text node. Streaming
producers already send token-sized `patch` updates (ADR 0005), and the tail indicator already
detects append-only growth (ADR 0086), but each token re-parsed the full growing document and
replaced every markdown block's DOM; total work and DOM churn were O(document) per token.

## Decision

1. **Use `brookmd-core` 0.27.1 as the per-text-node streaming parser.** It accepts append chunks
   and returns a `Patch` of `newly_committed` blocks (stable monotonic IDs, final HTML) and
   `active` blocks (still growing, HTML may change). Default-features are off so the wasm-bindgen
   glue is not compiled; the core only depends on `serde`/`serde_json` and renders HTML itself
   with a safe allowlist. GFM literal autolinks and footnotes are enabled; tables, task lists,
   strikethrough and the rest of its GFM surface are always available.

2. **One `MarkdownDoc` per text node, incremental on prefix growth.** The wrapper in
   `ui_core::widgets::markdown` keeps the parser, the last full source, the committed block list
   and the active block list. If the new value is a strict prefix-extension of the last value it
   feeds only the appended suffix to `append`; if the value is identical it is a no-op; any
   replacement or shrink starts a fresh parser and re-feeds the full value (so edits/resets never
   keep stale parser state). Committed HTML is retained and reused by block ID; only updated
   active HTML is emitted in `MarkdownDelta.updates`.

3. **Render top-level blocks keyed, not one innerHTML.** Each block is a `.text-block` element
   inside `.text.markdown`, keyed by the parser's stable ID. Each block has its own
   `RwSignal<Arc<str>>`; a delta updates only changed block signals, so committed blocks keep
   their DOM nodes and HTML while the active tail re-renders in place. A full reset/clear updates
   the key list and drops stale signals. Non-markdown (`format: plain`) keeps the single text node
   and the existing `::after` tail on the wrapper.

4. **Tail CSS follows the block wrapper.** The markdown tail selectors now target the last
   `.text-block`'s last child (`... > .text-block:last-child > :last-child::after`), so the
   streaming glyph still attaches after the final rendered markdown content. Generic markdown
   element rules in `trait.css` are descendant rules and continue to apply through `.text-block`.

5. **No wire, schema or protocol change.** The parser is a renderer detail of `text`; producers
   still send ordinary `set`/`patch` values and the node vocabulary is unchanged.

### Rejected alternatives

- **Keep full-document `to_html_with_options` and only memoize the string.** Still O(document)
  parse and full innerHTML replacement per token; the measured problem is the renderer, not the
  transport.
- **Use `mdstream` with a hand-written HTML renderer.** `mdstream` has good streaming state and
  pulldown-cmark convergence, but it returns typed nodes with no HTML renderer; reimplementing
  tables/footnotes/links/HTML sanitisation here would add a second renderer to maintain.
  `brookmd-core` emits block HTML directly with stable IDs, matching this node's existing HTML
  contract.
- **Patch `inner_html` on one container with block HTML concatenated.** Avoids wrappers but still
  rewrites every block's DOM per token and loses the placed committed HTML.
- **Finalise the parser on every update.** `StreamParser::finalize` settles the active block and
  makes the parser immutable; subsequent tokens would force a full reparse. Streaming stays open;
  footnote definitions that depend on finalisation can be revisited when a stream-end signal is
  added to the wire (none exists today).

## Consequences

- Streaming markdown work is proportional to the appended token plus the active block, not the
  full document; committed blocks are parsed once and keep their DOM.
- `text` now imports `brookmd-core` instead of `markdown`; the markdown crate is removed from the
  workspace dependencies.
- `format: plain` nodes are unchanged; non-prefix source replacement behaves like a fresh render;
  the renderer's safe allowlist keeps raw HTML inert by default.
- Verified with unit tests (`widgets::markdown`: growth/stable IDs, GFM tables/autolinks/tasks/
  strikethrough, non-prefix reset, duplicate no-op) and a Chromium probe that keeps a reference to
  the first committed block across token patches and checks it is the same DOM node while only
  the active tail changes.
