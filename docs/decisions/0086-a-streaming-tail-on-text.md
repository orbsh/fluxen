# 0086 — A streaming tail on `text`: a declaration on the node, a cycle-restarting indicator

Status: **Accepted** (2026-12-23, implemented). Verified: `cargo test --workspace --offline` green;
Chromium probe on a markdown `text` node with `tail: block`: appending a word adds `is-live` and
`beat-a`/`beat-b`, the `::after` glyph runs the alternating `tail-blink-a`/`tail-blink-b` from its
first frame, a second delta 0.3 s later switches the beat class and restarts the cycle, 1.25 s of
quiet removes `is-live` and opacity reaches 0, and a later delta shows it again; zero console errors.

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
   `is-live`, restarts a 1 s idle timer, and alternates `beat-a` / `beat-b` (two identical keyframe
   names, so every growth restarts the indicator at the first frame of its normal cycle); a timeout
   from an older delta is ignored by a generation counter. Initial content does not blink; replacing
   or shrinking text hides the tail. There is no per-frame toggle on the wire.

3. **Fade is separate from the motion.** The glyph is `::after` on the text node itself for plain text
   (`format: plain`) and on the last markdown block for the default markdown mode, so it follows the
   last character in both cases with no extra DOM node. The glyph animation (`tail-blink-a/b`, `tail-spin-a/b`, `tail-run-a/b`)
   starts from the first frame on each delta and repeats at its period while live; `is-live` also
   transitions glyph opacity (180 ms). After 1 s of quiet the outer glyph fades out.
   `prefers-reduced-motion: reduce` stops the motion while keeping the fade.

## The shape

```yaml
type: text
attrs: {tail: block}
source: {slot: summary}
```

## Consequences

- The walkthrough's typewriter paragraphs declare `tail: block` once; the Python producer still only
  sends text PATCHes.
- The glyph reserves inline space (`inline-block` width/height), so its appearance and fade do not
  reflow the last line.
- A variant only needs a CSS class; the timer, growth detection and fade are shared.
