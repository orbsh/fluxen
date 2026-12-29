# 0086 — A streaming tail on `text`: a declaration on the node, a cycle-restarting indicator

Status: **Accepted** (2026-12-23, implemented); **amended by ADR 0109**: `tail` is now the closed
six-preset enum `dot | bar | sparkle | ring | block | dots`, and the `::after` glyph is replaced by
an injected `.text-tail` span. Original status: **Accepted** (2026-12-23, implemented). Verified: `cargo test --workspace --offline` green;
Chromium probe on a markdown `text` node with `tail: block`: appending a word adds `live` and
`beat-a`/`beat-b`, the `::after` glyph runs the alternating `tail-blink-a`/`tail-blink-b` from its
first frame, a second delta 0.3 s later switches the beat class and restarts the cycle, 1.25 s of
quiet removes `live` and opacity reaches 0, and a later delta shows it again; zero console errors.

## The problem

A streamed `text` slot is typed in word-sized PATCHes. The reader needs to see that the paragraph is
still arriving — an LLM-style typing indicator — without the indicator flashing out and restarting
between every word, and without the producer sending a second "cursor on/off" field on every frame.

## The decision

1. **One optional field on `TextAttr`: `tail`.** Values are presets (unknown values fall back to the
   block caret): `block` (a filled square that blinks), `gear` (a gear that turns) and `ring` (a
   ring that breathes). Three glyphs, three effects; the vocabulary is shared with the head
   indicators of folded probe cards. No new node, no writer-side state.

2. **The renderer derives liveness from any change.** `ui_core::widgets::text_` keeps the previous
   string and treats `now != prev` as activity. Every change sets `live`, restarts a 1 s idle
   timer, and alternates `beat-a` / `beat-b` (two identical keyframe names, so every update restarts
   the indicator at the first frame of its normal cycle); a timeout from an older change is ignored
   by a generation counter. Initial content is quiet; 1 s of quiet removes `live` and stops the
   motion. Replacing or shrinking text still counts as one update (a head preview may switch from
   one latest line or tool label to another). `attrs.live: true` requests the `live beat-a|beat-b`
   state without a tail class, so a sibling glyph can follow the same liveness. There is no
   per-frame toggle on the wire.

3. **Fade is separate from the motion.** The glyph is `::after` on the text node itself for plain text
   (`format: plain`) and on the last markdown block for the default markdown mode, so it follows the
   last character in both cases with no extra DOM node. The glyph animation (`tail-blink-a/b`,
   `tail-spin-a/b`, `tail-breathe-a/b`) starts from the first frame on each update and repeats at its
   period while live; `live` also transitions glyph opacity (180 ms). After 1 s of quiet the outer
   glyph fades out. A host can position or keep the glyph itself (reSKILL's probe heads move it to
   the start and override opacity to stay visible while the animation stops).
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
