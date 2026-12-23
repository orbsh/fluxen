# 0086 — A streaming tail on `text`: a declaration on the node, a phase-preserving indicator

Status: **Accepted** (2026-12-23, implemented). Verified: `cargo test --workspace --offline` green;
Chromium probe on a markdown `text` node with `tail: block`: appending a word adds `is-live`, the
`::after` glyph runs `tail-blink` at opacity 1, a second delta 0.3 s later leaves the same animation
running, 1.25 s after the last delta `is-live` is gone and opacity is 0, and a later delta brings it
back; zero console errors.

## The problem

A streamed `text` slot is typed in word-sized PATCHes. The reader needs to see that the paragraph is
still arriving — an LLM-style typing indicator — without the indicator flashing out and restarting
between every word, and without the producer sending a second "cursor on/off" field on every frame.

## The decision

1. **One optional field on `TextAttr`: `tail`.** Values are presets (unknown values fall back to the
   block caret): `block` (a filled caret), `gear` (a spinning gear) and `runner` (a running
   stick-figure sprite). No new node, no writer-side state.

2. **The renderer derives liveness from growth.** `ui_core::widgets::text_` keeps the previous string
   and treats `now.len() > prev.len() && now.starts_with(prev)` as a delta. Every delta sets
   `is-live` and restarts a 1 s idle timer; a timeout from an older delta is ignored by a generation
   counter. Initial content does not blink; replacing or shrinking text hides the tail. There is no
   per-frame toggle on the wire.

3. **Fade is separate from the motion.** The glyph is `::after` on the text node itself for plain text
   and on the last markdown block for `format: md`, so it follows the last character in both cases
   with no extra DOM node. The glyph's animation (`tail-blink`, `tail-spin`, `tail-run`) runs
   continuously and is declared without the live class; `is-live` only transitions glyph opacity
   (180 ms). A new delta within the 1 s window therefore continues the same blink phase instead of
   restarting it; after 1 s of quiet the outer glyph fades out while the animation clock keeps its
   phase. `prefers-reduced-motion: reduce` stops the motion while keeping the fade.

## The shape

```yaml
type: text
attrs: {format: md, tail: block}
source: {slot: summary}
```

## Consequences

- The walkthrough's typewriter paragraphs declare `tail: block` once; the Python producer still only
  sends text PATCHes.
- The glyph reserves inline space (`inline-block` width/height), so its appearance and fade do not
  reflow the last line.
- A variant only needs a CSS class; the timer, growth detection and fade are shared.
